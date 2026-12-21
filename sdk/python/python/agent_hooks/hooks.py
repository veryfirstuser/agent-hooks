# Copyright (c) Microsoft. All rights reserved.

"""The hook runtime for ``agent-hooks/0.8`` and ``agent-hooks/draft``.

:class:`~agent_hooks.InterceptionEmitter` implements ``agent-hooks/0.1``. This module runs
the later versions on the Rust runtime, which owns every rule: validation, composition,
approval, identity and records. Python runs the user code and enforces its deadlines.

Requests, responses, verdicts and records are plain JSON-shaped dictionaries, as the
specification of the chosen version defines them::

    registry = HookRegistry("agent-hooks/0.8", capabilities=["model_calls", "tool_calls"])
    registry.add_kind("acme.guard", lambda binding: Guard(binding["config"]))
    emitter = HookEmitter.from_declaration(HostDeclaration.from_path("hooks.json"), registry)

    result = await emitter.emit(request)  # raises HookBlocked if the action must not proceed
    request = result.request              # with any transforms applied

Each piece of user code may be a plain function or return an awaitable, and receives its
own copy of its argument.
"""

from __future__ import annotations

import asyncio
import inspect
import json
import logging
import time
from collections.abc import Callable, Iterable, Mapping
from dataclasses import dataclass
from typing import Any

from agent_hooks import _core
from agent_hooks._marshal import dumps
from agent_hooks.declaration import (
    DeclarationError,
    DeclarationErrorClass,
    Finding,
    HostDeclaration,
)

__all__ = [
    "HOOK_SPEC_VERSIONS",
    "HookBlocked",
    "HookEmitter",
    "HookRegistry",
    "HookResult",
]

_log = logging.getLogger("agent_hooks")

#: The specification versions this module runs.
HOOK_SPEC_VERSIONS: tuple[str, ...] = tuple(_core.HOSTED_SPECS)

#: A function of one JSON-shaped argument. It returns its answer or an awaitable of it.
Seam = Callable[[Any], Any]


@dataclass(frozen=True, slots=True)
class HookResult:
    """What one emission decided."""

    #: Whether the guarded action may proceed.
    proceeds: bool
    #: The request to act on, with any transforms applied.
    request: Any
    verdict: dict[str, Any]
    record: dict[str, Any]


class HookBlocked(RuntimeError):
    """The guarded action must not proceed (§6)."""

    def __init__(self, result: HookResult) -> None:
        self.result = result
        reason = result.verdict.get("reason") or "no reason"
        super().__init__(f"blocked: {result.verdict.get('decision')} ({reason})")


class HookRegistry:
    """What a host supports and the user code its declaration may name (§7.7.5)."""

    def __init__(
        self,
        spec: str,
        *,
        capabilities: Iterable[str] = (),
        interception_points: Iterable[str] | None = None,
        tool_seam_host_error: str | None = None,
        exposure_bound: str | None = None,
    ) -> None:
        """``spec`` names one of :data:`HOOK_SPEC_VERSIONS`; there is no default. The
        other arguments describe the host's surface (§13.1)."""
        if spec not in HOOK_SPEC_VERSIONS:
            raise ValueError(f"spec must be one of {', '.join(HOOK_SPEC_VERSIONS)}")
        self.spec = spec
        self._surface: dict[str, Any] = {"capabilities": list(capabilities)}
        if interception_points is not None:
            self._surface["interception_points"] = list(interception_points)
        if tool_seam_host_error is not None:
            self._surface["tool_seam_host_error"] = tool_seam_host_error
        if exposure_bound is not None:
            self._surface["exposure_bound"] = exposure_bound
        self._kinds: dict[str, Callable[[dict[str, Any]], Seam]] = {}
        self._identity_providers: dict[str, Seam] = {}
        self._approval_resolvers: dict[str, Seam] = {}
        self._approval_redactors: dict[str, Seam] = {}
        self._notifier: Seam | None = None
        self._sink: Callable[[dict[str, Any]], None] | None = None
        self._conformance = False

    def add_kind(self, kind: str, factory: Callable[[dict[str, Any]], Seam]) -> None:
        """Registers ``factory`` for bindings of ``kind``. It receives the resolved
        binding (``id``, ``config`` and so on) and returns the interceptor: a function
        from a request to a response, ``{"verdict": {...}}``."""
        _add(self._kinds, kind, factory)

    def add_identity_provider(self, name: str, provider: Seam) -> None:
        """Registers a function from a request to its identity string (§10.1)."""
        _add(self._identity_providers, name, provider)

    def add_approval_resolver(self, name: str, resolver: Seam) -> None:
        """Registers a function from an approval request to a resolution (§9)."""
        _add(self._approval_resolvers, name, resolver)

    def add_approval_redactor(self, name: str, redactor: Seam) -> None:
        """Registers a function from a context to the one approvers see (§9)."""
        _add(self._approval_redactors, name, redactor)

    def set_control_failure_notifier(self, notifier: Seam) -> None:
        """Sets the function that tells the principal about a control that failed and was
        continued past. ``on_error: continue`` needs one (§6.3.1)."""
        self._notifier = _callable(notifier)

    def set_record_sink(self, sink: Callable[[dict[str, Any]], None]) -> None:
        """Sets a function that receives every record. It must not be a coroutine
        function. If it raises, the verdict stands."""
        if inspect.iscoroutinefunction(sink):
            raise TypeError("a record sink must be a plain function")
        self._sink = _callable(sink)

    def _to_json(self) -> str:
        return dumps(
            {
                **self._surface,
                "kinds": list(self._kinds),
                "identity_providers": list(self._identity_providers),
                "approval_resolvers": list(self._approval_resolvers),
                "approval_redactors": list(self._approval_redactors),
                "control_failure_notifier": self._notifier is not None,
                "conformance": self._conformance,
            }
        )


def _callable(function: Any) -> Any:
    if not callable(function):
        raise TypeError("expected a callable")
    return function


def _add(registered: dict[str, Any], name: str, function: Any) -> None:
    if name in registered:
        raise ValueError("this name is already registered")
    registered[name] = _callable(function)


def _check_shape(value: Any, depth: int = 1) -> None:
    """Raises for what ``json.dumps`` would change or recurse into without a bound: keys
    that are not strings, and nesting the runtime refuses."""
    if isinstance(value, dict):
        if not all(isinstance(key, str) for key in value):
            raise ValueError("an object key is not a string")
        children: Iterable[Any] = value.values()
    elif isinstance(value, (list, tuple)):
        children = value
    else:
        return
    if depth > _core.HOSTED_MAX_JSON_DEPTH:
        raise ValueError(f"nested more than {_core.HOSTED_MAX_JSON_DEPTH} levels")
    for child in children:
        _check_shape(child, depth + 1)


def _to_json(value: Any) -> str:
    """JSON text for ``value``. Raises if JSON cannot carry it exactly."""
    _check_shape(value)
    return dumps(value)


async def _invoke(function: Seam, argument: Any) -> Any:
    answer = function(argument)
    return await answer if inspect.isawaitable(answer) else answer


def _abandon(task: asyncio.Task[Any]) -> None:
    """Cancels ``task`` without waiting: user code may ignore the cancellation."""
    # Reading the exception keeps asyncio from logging it, message included.
    task.add_done_callback(lambda t: t.cancelled() or t.exception())
    task.cancel()


class HookEmitter:
    """Runs the hooks one host declaration binds. Sealed: nothing can be added to it."""

    def __init__(self) -> None:
        raise TypeError("use HookEmitter.from_declaration")

    @classmethod
    def from_declaration(cls, declaration: HostDeclaration, registry: HookRegistry) -> HookEmitter:
        """Loads ``declaration`` (§7.7). Raises :class:`~agent_hooks.DeclarationError` on
        a refusal; nothing has run or been recorded then."""
        try:
            core = _core.HostedEmitter(registry.spec, declaration.text, registry._to_json())
        except _core.AgentHooksCoreError as e:
            if e.code.startswith("declaration_error:"):
                raise DeclarationError._from_core(e) from None
            raise
        interceptors: dict[str, Seam] = {}
        resolved = json.loads(core.declaration())
        for index, binding in enumerate(resolved["bindings"]):
            detail = "the kind factory did not return a callable"
            interceptor: Any = None
            try:
                interceptor = registry._kinds[binding["kind"]](binding)
            except Exception as e:  # noqa: BLE001 - any factory failure refuses the document
                # The type only: a message may quote the configuration (§6.3).
                detail = f"the kind factory raised {type(e).__name__}"
            if not callable(interceptor):
                raise DeclarationError(
                    DeclarationErrorClass.BINDING_REJECTED,
                    Finding(pointer=f"/bindings/{index}", detail=detail),
                )
            interceptors[binding["id"]] = interceptor

        self = object.__new__(cls)
        self.spec = registry.spec
        self._native = core
        self._interceptors = interceptors
        configuration = json.loads(core.declaration())["configuration"]
        approval = configuration["approval"]
        self._seams = {
            "identity": registry._identity_providers.get(configuration["identity_provider"]),
            "approval": registry._approval_resolvers.get(approval["resolver"]),
            "redact": registry._approval_redactors.get(approval["redactor"]),
            "notify": registry._notifier,
        }
        self._sink = registry._sink
        return self

    spec: str
    _native: _core.HostedEmitter
    _interceptors: dict[str, Seam]
    _seams: dict[str, Seam | None]
    _sink: Callable[[dict[str, Any]], None] | None

    @property
    def declaration(self) -> dict[str, Any]:
        """The resolved declaration, with every default filled in (§7.7.7)."""
        resolved: dict[str, Any] = json.loads(self._native.declaration())
        return resolved

    @property
    def records(self) -> list[dict[str, Any]]:
        """The retained records, oldest first (``records.max_buffered``)."""
        records: list[dict[str, Any]] = json.loads(self._native.records())
        return records

    @property
    def dropped_records(self) -> int:
        """How many records were evicted because of ``records.max_buffered``."""
        return self._native.dropped_records()

    async def emit(self, request: Mapping[str, Any]) -> HookResult:
        """Runs the hooks for ``request``. Raises :class:`HookBlocked` if the guarded
        action must not proceed."""
        result = await self.emit_unchecked(request)
        if not result.proceeds:
            raise HookBlocked(result)
        return result

    async def emit_unchecked(self, request: Mapping[str, Any]) -> HookResult:
        """:meth:`emit`, but returns a block. The caller must check ``proceeds``.

        If the calling task is cancelled, the emission is recorded as a deny and the
        cancellation continues."""
        emission = self._native.emit(self._request_json(request))
        waiting: set[asyncio.Task[None]] = set()
        unanswered: set[int] = set()
        try:
            while True:
                step = json.loads(emission.step())
                if step["done"]:
                    break
                for call in step["calls"]:
                    unanswered.add(call["id"])
                    waiting.add(asyncio.ensure_future(self._run(emission, call, unanswered)))
                done, waiting = await asyncio.wait(waiting, return_when=asyncio.FIRST_COMPLETED)
                for task in done:
                    task.result()
        except BaseException:
            self._cancel(emission, unanswered)
            raise
        finally:
            for task in waiting:
                _abandon(task)
        return self._finish(step)

    def _request_json(self, request: Any) -> str:
        try:
            return _to_json(dict(request))
        except (TypeError, ValueError, RecursionError):
            # JSON cannot carry this request. Send only what identifies the point, so
            # that the runtime denies it as invalid and records that (§6.3).
            point = request.get("interception_point") if isinstance(request, Mapping) else None
            stub = {"spec": self.spec}
            if isinstance(point, str):
                stub["interception_point"] = point
            return dumps(stub)

    async def _run(
        self, emission: _core.HostedEmission, call: dict[str, Any], unanswered: set[int]
    ) -> None:
        """Runs the user code for one call and reports how it ended."""
        kind = call["kind"]
        if kind == "interceptor":
            function: Seam | None = self._interceptors[call["binding"]]
        else:
            function = self._seams[kind]
        assert function is not None, "the runtime calls only what is registered"
        if kind == "redact":
            argument = call["context"]
        elif kind == "notify":
            argument = {k: v for k, v in call.items() if k not in ("id", "kind", "index")}
        else:
            argument = call["request"]
        timeout_ms = call.get("timeout_ms")
        timeout = None if timeout_ms is None else timeout_ms / 1000

        started = time.monotonic()
        task = asyncio.ensure_future(_invoke(function, argument))
        try:
            await asyncio.wait({task}, timeout=timeout)
        except asyncio.CancelledError:
            _abandon(task)
            raise
        # Code that blocks the event loop cannot be interrupted, but it is still late.
        if not task.done() or (timeout is not None and time.monotonic() - started > timeout):
            _abandon(task)
            outcome, value = "timed_out", ""
        elif task.cancelled():
            outcome, value = "cancelled", ""
        elif task.exception() is not None:
            outcome, value = "failed", ""
        elif kind == "notify":
            outcome, value = "returned", "null"
        else:
            try:
                outcome, value = "returned", _to_json(task.result())
            except (TypeError, ValueError, RecursionError):
                outcome, value = "invalid", ""
        unanswered.discard(call["id"])
        emission.answer(call["id"], outcome, value)

    def _cancel(self, emission: _core.HostedEmission, unanswered: set[int]) -> None:
        """Ends an interrupted emission, so that it leaves its record."""
        try:
            while True:
                for call in unanswered:
                    emission.answer(call, "cancelled", "")
                step = json.loads(emission.step())
                if step["done"]:
                    break
                unanswered = {call["id"] for call in step["calls"]}
            self._finish(step)
        except _core.AgentHooksCoreError as e:
            _log.error("agent_hooks: could not record a cancelled emission: %s", e.code)

    def _finish(self, step: dict[str, Any]) -> HookResult:
        if self._sink is not None:
            try:
                self._sink(json.loads(dumps(step["record"])))
            except Exception as e:  # noqa: BLE001 - a sink never changes the verdict
                _log.error("agent_hooks: the record sink raised %s", type(e).__name__)
        return HookResult(
            proceeds=step["proceeds"],
            request=step["request"],
            verdict=step["verdict"],
            record=step["record"],
        )
