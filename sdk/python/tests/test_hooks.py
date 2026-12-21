# Copyright (c) Microsoft. All rights reserved.

"""The hook runtime for 0.8 and the draft, on what Python adds to the Rust runtime:
running user code, its deadlines, and what becomes of its failures."""

from __future__ import annotations

import asyncio
import logging
import pathlib
import time
from typing import Any

import pytest
from agent_hooks import DeclarationError, HostDeclaration, _core
from agent_hooks.ctk import load_vectors
from agent_hooks.ctk.hooks import run_hook_vector
from agent_hooks.hooks import HOOK_SPEC_VERSIONS, HookBlocked, HookEmitter, HookRegistry

_CONFORMANCE = pathlib.Path(__file__).resolve().parents[3] / "conformance"
CAPABILITIES = {"host_declaration", "model_calls", "tool_calls", "int64_json", "bigint_json"}
#: The scripted agent releases no output before its hook ran, so it has no
#: incremental_output (§12.1). Any other skip is a regression.
EXPECTED_SKIPS = {"AH-CTK-110", "AH-CTK-111", "AH-CTK-112", "AH-CTK-113"}
SPEC = "agent-hooks/0.8"
ALLOW = {"verdict": {"decision": "allow"}}
SECRET = "user secret in a message"


def _run_vectors(spec: str, bundle: str, capabilities: set[str]) -> None:
    skipped = set()
    failures = []
    for vector in load_vectors(_CONFORMANCE / bundle / "vectors"):
        result = asyncio.run(run_hook_vector(spec, vector, capabilities))
        if result.status == "skip":
            skipped.add(result.id)
        elif result.status != "pass":
            failures.append(f"{result.id}: {result.failures}")
    assert not failures, "\n".join(failures)
    assert skipped == EXPECTED_SKIPS


def test_released_vectors_pass() -> None:
    _run_vectors(SPEC, "0.8", CAPABILITIES)


@pytest.mark.draft
def test_draft_vectors_pass() -> None:
    _run_vectors("agent-hooks/draft", "draft", CAPABILITIES | {"skill_loads"})


def _request(text: Any = "hello") -> dict[str, Any]:
    return {
        "spec": SPEC,
        "interception_point": "input",
        "timestamp": "2026-01-01T00:00:00Z",
        "input": {"role": "user", "content": text},
    }


def _emitter(
    *interceptors: Any,
    configuration: dict[str, Any] | None = None,
    binding: dict[str, Any] | None = None,
    prepare: Any = None,
) -> tuple[HookEmitter, list[dict[str, Any]]]:
    registry = HookRegistry(SPEC)
    registry.add_kind("test.kind", lambda b: interceptors[b["config"]["index"]])
    records: list[dict[str, Any]] = []
    registry.set_record_sink(records.append)
    if prepare is not None:
        prepare(registry)
    document = {
        "spec": SPEC,
        "configuration": configuration or {},
        "bindings": [
            {"id": f"b{i}", "kind": "test.kind", "config": {"index": i}, **(binding or {})}
            for i in range(len(interceptors))
        ],
    }
    return HookEmitter.from_declaration(HostDeclaration.from_value(document), registry), records


def _raise(_request: Any) -> Any:
    raise RuntimeError(SECRET)


async def _raise_later(_request: Any) -> Any:
    raise RuntimeError(SECRET)


async def _cancel_itself(_request: Any) -> Any:
    raise asyncio.CancelledError


async def _never(_request: Any) -> Any:
    await asyncio.Event().wait()


async def _ignores_cancellation(_request: Any) -> Any:
    deadline = time.monotonic() + 0.5
    while time.monotonic() < deadline:
        try:
            await asyncio.sleep(0.05)
        except asyncio.CancelledError:
            continue
    return ALLOW


def _blocks_the_loop(_request: Any) -> Any:
    time.sleep(0.1)
    return ALLOW


@pytest.mark.parametrize(
    ("interceptor", "reason"),
    [
        (_raise, "host_error:interceptor_failed"),
        (_raise_later, "host_error:interceptor_failed"),
        (_cancel_itself, "host_error:interceptor_failed"),
        (_never, "host_error:interceptor_timeout"),
        (_ignores_cancellation, "host_error:interceptor_timeout"),
        (_blocks_the_loop, "host_error:interceptor_timeout"),
        (lambda r: None, "host_error:verdict_invalid"),
        (lambda r: object(), "host_error:verdict_invalid"),
        (lambda r: {1: "x"}, "host_error:verdict_invalid"),
        (lambda r: {"verdict": {"decision": "allow", "x": float("nan")}}, None),
    ],
)
def test_every_interceptor_failure_denies_with_a_record(
    interceptor: Any, reason: str | None, caplog: pytest.LogCaptureFixture
) -> None:
    emitter, records = _emitter(interceptor, binding={"timeout_ms": 50})
    started = time.monotonic()
    with pytest.raises(HookBlocked) as blocked:
        asyncio.run(_bounded(emitter))
    assert time.monotonic() - started < 5
    result = blocked.value.result
    assert result.verdict["decision"] == "deny"
    assert result.verdict["reason"] == (reason or "host_error:verdict_invalid")
    assert records == [result.record]
    assert SECRET not in f"{blocked.value} {result} {caplog.text}"


async def _bounded(emitter: HookEmitter) -> Any:
    return await emitter.emit(_request())


def test_an_async_interceptor_transforms_the_request() -> None:
    async def redact(request: Any) -> Any:
        request["input"]["content"] = "changed in the copy only"
        await asyncio.sleep(0)
        clean = {"role": "user", "content": "clean"}
        return {"verdict": {"decision": "transform", "transform": {"input": clean}}}

    emitter, records = _emitter(redact)
    request = _request("dirty")
    result = asyncio.run(emitter.emit(request))
    assert result.request["input"]["content"] == "clean"
    assert request == _request("dirty")
    assert records[0]["input_identity"] != records[0]["enforced_identity"]


@pytest.mark.parametrize(
    "content", [object(), float("nan"), {1: "x"}, "\ud800"], ids=["type", "nan", "key", "surrogate"]
)
def test_a_request_json_cannot_carry_denies_with_a_record(content: Any) -> None:
    emitter, records = _emitter(lambda r: ALLOW)
    result = asyncio.run(emitter.emit_unchecked(_request(content)))
    assert not result.proceeds
    assert result.verdict["reason"] == "host_error:context_invalid"
    assert records == [result.record]


def test_nesting_is_limited_by_the_runtime_not_by_the_declaration_limit() -> None:
    def nested(levels: int) -> Any:
        value: Any = "x"
        for _ in range(levels):
            value = [value]
        return value

    limit = _core.HOSTED_MAX_JSON_DEPTH
    emitter, records = _emitter(lambda r: ALLOW)
    # The request, its input and metadata are three levels.
    for levels, proceeds in ((40, True), (limit - 3, True), (limit - 2, False), (100_000, False)):
        request = _request()
        request["input"]["metadata"] = {"deep": nested(levels)}
        assert asyncio.run(emitter.emit_unchecked(request)).proceeds is proceeds, levels
    assert len(records) == 4


def test_cancelling_the_caller_records_a_deny_and_continues_the_cancellation() -> None:
    async def scenario() -> None:
        started = asyncio.Event()
        stopped = asyncio.Event()

        async def slow(_request: Any) -> Any:
            started.set()
            try:
                await asyncio.Event().wait()
            finally:
                stopped.set()

        # The second interceptor has answered by the time the caller is cancelled.
        emitter, records = _emitter(
            slow,
            lambda r: ALLOW,
            configuration={"composition": {"profile": "parallel/strictest"}},
        )
        task = asyncio.create_task(emitter.emit(_request()))
        await started.wait()
        await asyncio.sleep(0.01)
        task.cancel()
        with pytest.raises(asyncio.CancelledError):
            await task
        await asyncio.wait_for(stopped.wait(), 1)
        assert [r["verdict"]["decision"] for r in records] == ["deny"]
        assert records[0]["verdict"]["reason"] == "host_error:interceptor_failed"

    asyncio.run(scenario())


def test_parallel_interceptors_run_at_the_same_time() -> None:
    async def scenario() -> None:
        barrier = [asyncio.Event(), asyncio.Event()]

        def meet(me: int) -> Any:
            async def run(_request: Any) -> Any:
                barrier[me].set()
                await barrier[1 - me].wait()
                return ALLOW

            return run

        emitter, _ = _emitter(
            meet(0),
            meet(1),
            configuration={"composition": {"profile": "parallel/strictest"}},
            binding={"timeout_ms": 1000},
        )
        assert (await emitter.emit(_request())).proceeds

    asyncio.run(scenario())


def test_a_failing_sink_changes_nothing(caplog: pytest.LogCaptureFixture) -> None:
    emitter, _ = _emitter(lambda r: ALLOW, prepare=lambda r: r.set_record_sink(_raise))
    with caplog.at_level(logging.ERROR, "agent_hooks"):
        assert asyncio.run(emitter.emit(_request())).proceeds
    assert "RuntimeError" in caplog.text
    assert SECRET not in caplog.text


def test_a_sink_cannot_change_the_result() -> None:
    emitter, _ = _emitter(lambda r: ALLOW, prepare=lambda r: r.set_record_sink(dict.clear))
    assert asyncio.run(emitter.emit(_request())).record["verdict"]["decision"] == "allow"


def test_a_failing_factory_refuses_the_declaration() -> None:
    for factory, detail in ((_raise, "RuntimeError"), (lambda b: None, "callable")):
        registry = HookRegistry(SPEC)
        registry.add_kind("test.kind", factory)
        document = {"spec": SPEC, "bindings": [{"id": "b", "kind": "test.kind"}]}
        with pytest.raises(DeclarationError) as refused:
            HookEmitter.from_declaration(HostDeclaration.from_value(document), registry)
        assert refused.value.code == "declaration_error:binding_rejected"
        assert refused.value.findings[0].pointer == "/bindings/0"
        assert detail in str(refused.value)
        assert SECRET not in str(refused.value)


def test_registration_mistakes_are_refused() -> None:
    assert HOOK_SPEC_VERSIONS == ("agent-hooks/0.8", "agent-hooks/draft")
    with pytest.raises(ValueError, match="spec must be one of"):
        HookRegistry("agent-hooks/0.1")
    registry = HookRegistry(SPEC)
    registry.add_kind("test.kind", lambda b: lambda r: ALLOW)
    with pytest.raises(ValueError, match="already registered"):
        registry.add_kind("test.kind", lambda b: lambda r: ALLOW)
    with pytest.raises(TypeError, match="callable"):
        registry.add_identity_provider("test.identity", None)  # type: ignore[arg-type]
    with pytest.raises(TypeError, match="plain function"):
        registry.set_record_sink(_raise_later)  # type: ignore[arg-type]
