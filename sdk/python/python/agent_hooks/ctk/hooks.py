# Copyright (c) Microsoft. All rights reserved.

"""Runs conformance vectors through :mod:`agent_hooks.hooks` (§13.2).

The scripted agent, the scripts and the assertions are in the Rust core, shared by every
SDK. This module supplies what is under test: the Python emitter.
"""

from __future__ import annotations

import asyncio
import json
import tempfile
from collections.abc import Callable, Iterable
from pathlib import Path
from typing import Any

from agent_hooks import _core
from agent_hooks._marshal import dumps
from agent_hooks.ctk.runner import VectorResult
from agent_hooks.declaration import DeclarationError, HostDeclaration
from agent_hooks.hooks import HookEmitter, HookRegistry

__all__ = ["run_hook_vector"]


async def _act(scripted: str, argument: Any) -> Any:
    """Does what a script says: returns its answer, or fails the way it names."""
    action = json.loads(scripted)
    fault = action.get("fault")
    if fault is None:
        return action["return"]
    if fault == "raise":
        raise RuntimeError("ctk scripted fault")
    if fault == "cancel":
        raise asyncio.CancelledError
    if fault == "hang":
        await asyncio.Event().wait()
    if fault == "mutate":
        # The interceptor changes the request it was given, which must affect nothing.
        argument.clear()
        argument["ctk"] = "mutated"
        return {"verdict": {"decision": "allow", "reason": "ctk:mutated"}}
    raise ValueError("unknown scripted fault")


def _registry(
    spec: str, run: _core.HostedVectorRun, capabilities: Iterable[str], messages: list[str]
) -> HookRegistry:
    registry = HookRegistry(spec, capabilities=capabilities)
    registry._conformance = True

    def scripted(binding: dict[str, Any]) -> Callable[[Any], Any]:
        script = binding["config"]["script"]
        if type(script) is not int or not 0 <= script < run.script_count():
            raise ValueError("config.script must name a script of the vector")
        return lambda request: _act(run.intercept(script, dumps(request)), request)

    def broken_provider(_request: Any) -> str:
        raise RuntimeError("ctk scripted provider fault")

    registry.add_kind("ctk.scripted", scripted)
    registry.add_kind("ctk.managed", scripted)
    registry.add_identity_provider("ctk-fault", broken_provider)
    registry.add_approval_resolver(
        "ctk-scripted", lambda request: _act(run.resolve(dumps(request)), request)
    )
    registry.add_approval_redactor(
        "ctk-redact", lambda context: json.loads(run.redact(dumps(context)))
    )
    registry.set_control_failure_notifier(lambda notice: messages.append(notice["message"]))
    return registry


def _load(declare: Callable[[], HostDeclaration], registry: HookRegistry) -> HookEmitter | str:
    """The emitter, or the code of the refusal."""
    try:
        return HookEmitter.from_declaration(declare(), registry)
    except DeclarationError as e:
        return e.code


async def run_hook_vector(
    spec: str, vector: dict[str, Any], capabilities: Iterable[str]
) -> VectorResult:
    """Runs ``vector`` under ``spec`` for a host with ``capabilities``."""
    capabilities = sorted(capabilities)
    run = _core.HostedVectorRun(spec, dumps(vector))
    skip = run.skip_reason(capabilities)
    if skip is not None:
        return VectorResult(
            id=vector["id"],
            title=vector["title"],
            part=vector.get("part", ""),
            status="skip",
            detail=skip,
        )
    messages: list[str] = []
    registry = _registry(spec, run, capabilities, messages)
    text = run.document()
    # §7.7.7: every way to load the document must agree.
    with tempfile.TemporaryDirectory() as folder:
        path = Path(folder) / "declaration.json"
        path.write_text(text, encoding="utf-8")
        loaded = [
            _load(lambda: HostDeclaration.from_json(text), registry),
            _load(lambda: HostDeclaration.from_value(json.loads(text)), registry),
            _load(lambda: HostDeclaration.from_path(path), registry),
        ]
    forms = [e if isinstance(e, str) else e.declaration for e in loaded]
    emitter = loaded[0]
    records = []
    if isinstance(emitter, HookEmitter):
        request = run.next(None)
        while request is not None:
            result = await emitter.emit_unchecked(json.loads(request))
            records.append(result.record)
            request = run.next(
                dumps(
                    {
                        "proceeds": result.proceeds,
                        "request": result.request,
                        "reason": result.verdict.get("reason"),
                    }
                )
            )
    checked = json.loads(
        run.check(
            dumps(records),
            dumps(messages),
            emitter if isinstance(emitter, str) else None,
            all(form == forms[0] for form in forms),
        )
    )
    return VectorResult(**checked)
