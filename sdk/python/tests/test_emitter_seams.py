# Copyright (c) Microsoft. All rights reserved.

"""Emitter seam tests, mirroring the Rust emitter's:
approval redaction (§9), record sink + retention bound (§10.3), and the
effective-target return from ``emit`` (§4.3).
"""

from __future__ import annotations

import asyncio
import json
from types import SimpleNamespace
from typing import Any

import pytest
from agent_hooks import (
    SPEC_VERSION_DRAFT,
    ApprovalOutcome,
    ApprovalRequest,
    ApprovalResolution,
    Decision,
    EmitOutcome,
    IdentityProvider,
    InterceptionEmitter,
    InterceptionRecord,
    Transform,
    Verdict,
)
from agent_hooks._marshal import dumps
from agent_hooks.context import AgentContext, AgentContextBuilder


class Scripted:
    def __init__(self, verdict: Verdict) -> None:
        self.verdict = verdict

    def intercept(self, context: AgentContext) -> Verdict:
        return self.verdict


class CapturingApprover:
    """Approves and captures exactly what egressed through the seam."""

    def __init__(self) -> None:
        self.identity: str | None = None
        self.presented: str | None = None

    def resolve(self, request: ApprovalRequest) -> ApprovalResolution:
        self.identity = request.context_identity
        self.presented = dumps(request.context)
        return ApprovalResolution(
            outcome=ApprovalOutcome.APPROVE,
            context_identity=request.context_identity,
            verdict=Verdict(decision=Decision.ALLOW),
        )


def _ctx() -> AgentContext:
    b = AgentContextBuilder(spec=SPEC_VERSION_DRAFT, agent_id="a", framework="x", session_id="s")
    return b.pre_tool_call(call_id="tc", name="t", args={"secret": "evil", "n": 1})


def test_redactor_binds_identity_to_presented_context() -> None:
    # §9: the request identity covers the REDACTED context, and
    # the redacted value never reaches the resolver; record identities
    # are unaffected.
    approver = CapturingApprover()
    em = InterceptionEmitter(spec=SPEC_VERSION_DRAFT, resolver=approver)
    em.register(Scripted(Verdict.escalate(reason="check")))

    def redact(ctx: AgentContext) -> AgentContext:
        out = json.loads(dumps(ctx))
        out["target"]["secret"] = "[redacted]"
        out["tool_call"]["args"]["secret"] = "[redacted]"
        return out

    em.set_approval_redactor(redact)
    record = asyncio.run(em.emit_unchecked(_ctx()))
    assert record.proceeds
    assert record.resolved_by == "approval"
    assert approver.presented is not None
    assert "evil" not in approver.presented
    # Identity was computed over what the approver saw, which differs
    # from the (unredacted) record identities.
    assert approver.identity is not None
    assert approver.identity != record.input_identity


def test_raising_redactor_fails_closed() -> None:
    approver = CapturingApprover()
    em = InterceptionEmitter(spec=SPEC_VERSION_DRAFT, resolver=approver)
    em.register(Scripted(Verdict.escalate(reason="check")))

    def bad(_ctx: AgentContext) -> AgentContext:
        raise RuntimeError("SECRET must not leak")

    em.set_approval_redactor(bad)
    record = asyncio.run(em.emit_unchecked(_ctx()))
    assert not record.proceeds
    assert record.verdict.reason == "host_error:approval_resolver_failed"
    assert "SECRET" not in (record.verdict.message or "")


def test_record_sink_and_ring_buffer() -> None:
    seen: list[str] = []
    em = InterceptionEmitter(spec=SPEC_VERSION_DRAFT)
    em.register(Scripted(Verdict(decision=Decision.ALLOW)))
    em.set_record_sink(lambda r: seen.append(r.session_id))
    em.set_max_records(2)
    for _ in range(5):
        asyncio.run(em.emit_unchecked(_ctx()))
    assert len(seen) == 5
    assert len(em.results) == 2
    assert em.records_dropped == 3
    assert len(em.take_records()) == 2
    assert em.results == []


def test_sink_exception_is_swallowed() -> None:
    em = InterceptionEmitter(spec=SPEC_VERSION_DRAFT)
    em.register(Scripted(Verdict(decision=Decision.ALLOW)))

    def bad_sink(_r: object) -> None:
        raise RuntimeError("sink down")

    em.set_record_sink(bad_sink)
    record = asyncio.run(em.emit_unchecked(_ctx()))
    assert record.proceeds


def test_emit_returns_effective_target() -> None:
    # §4.3: the returned target reflects the fold's transforms.
    em = InterceptionEmitter(spec=SPEC_VERSION_DRAFT)
    em.register(
        Scripted(
            Verdict(
                decision=Decision.TRANSFORM,
                transform=Transform("$target.secret", "clean"),
            )
        )
    )
    outcome = asyncio.run(em.emit(_ctx()))
    assert isinstance(outcome, EmitOutcome)
    assert outcome.target["secret"] == "clean"
    assert outcome.record.proceeds


class _Unencodable(dict):  # type: ignore[type-arg]
    """User data whose encoding raises an error that quotes the payload."""

    def __init__(self, error: type[Exception]) -> None:
        super().__init__(k=1)
        self.error = error

    def items(self) -> Any:
        raise self.error("cannot encode SECRET-INPUT")


def _deny_text(em: InterceptionEmitter) -> tuple[str, str]:
    """The reason and the whole serialized record of one denied emission."""
    record = asyncio.run(em.emit_unchecked(_ctx()))
    assert not record.proceeds
    text = dumps(record.to_wire())
    assert "SECRET" not in text
    return str(record.verdict.reason), text


@pytest.mark.parametrize("error", [ValueError, RuntimeError])
def test_unencodable_evidence_records_only_the_error_type(error: type[Exception]) -> None:
    # §6.3: an exception type name is acceptable, its message is not.
    em = InterceptionEmitter(spec=SPEC_VERSION_DRAFT)
    raw = {"decision": "allow", "evidence": _Unencodable(error)}
    em.register(Scripted(raw))  # type: ignore[arg-type]
    reason, text = _deny_text(em)
    assert reason == "host_error:verdict_invalid"
    assert error.__name__ in text


@pytest.mark.parametrize("error", [ValueError, RuntimeError])
def test_unencodable_transform_value_records_only_the_error_type(error: type[Exception]) -> None:
    em = InterceptionEmitter(spec=SPEC_VERSION_DRAFT)
    transform = Transform(path="$target", value=_Unencodable(error))
    em.register(Scripted(Verdict(decision=Decision.TRANSFORM, transform=transform)))
    reason, text = _deny_text(em)
    assert reason == "host_error:verdict_invalid"
    assert error.__name__ in text


@pytest.mark.parametrize("error", [ValueError, RuntimeError])
def test_unencodable_resolver_verdict_records_only_the_error_type(error: type[Exception]) -> None:
    class Approver:
        def resolve(self, request: ApprovalRequest) -> ApprovalResolution:
            return ApprovalResolution(
                outcome=ApprovalOutcome.APPROVE,
                context_identity=request.context_identity,
                verdict=Verdict(
                    decision=Decision.TRANSFORM,
                    transform=Transform(path="$target", value=_Unencodable(error)),
                ),
            )

    em = InterceptionEmitter(spec=SPEC_VERSION_DRAFT, resolver=Approver())
    em.register(Scripted(Verdict.escalate(reason="check")))
    reason, text = _deny_text(em)
    assert reason == "host_error:verdict_invalid"
    assert error.__name__ in text


@pytest.mark.parametrize("error", [ValueError, RuntimeError])
@pytest.mark.parametrize("failing_call", [1, 2])
def test_raising_identity_provider_records_only_the_error_type(
    error: type[Exception], failing_call: int
) -> None:
    # Call 1 is the input identity; call 2 is the approval request's.
    calls = 0

    def provider(_ctx: AgentContext) -> str:
        nonlocal calls
        calls += 1
        if calls == failing_call:
            raise error("no key for SECRET-INPUT")
        return "id"

    em = InterceptionEmitter(
        spec=SPEC_VERSION_DRAFT,
        resolver=CapturingApprover(),
        identity_provider=IdentityProvider("keyed", provider),
    )
    em.register(Scripted(Verdict.escalate(reason="check")))
    reason, text = _deny_text(em)
    assert calls >= failing_call
    assert reason == "host_error:context_invalid"
    assert error.__name__ in text
    assert "RFC 8259" not in text  # the provider failed, not the context


def test_user_error_cannot_choose_the_reserved_reason() -> None:
    class Coded(Exception):
        code = "host_error:interceptor_timeout"

    def provider(_ctx: AgentContext) -> str:
        raise Coded("SECRET")

    em = InterceptionEmitter(
        spec=SPEC_VERSION_DRAFT, identity_provider=IdentityProvider("keyed", provider)
    )
    em.register(Scripted(Verdict(decision=Decision.ALLOW)))
    assert _deny_text(em)[0] == "host_error:context_invalid"


def test_non_json_context_is_still_named_as_such() -> None:
    ctx = _ctx()
    ctx["tool_call"]["args"]["n"] = float("nan")
    em = InterceptionEmitter(spec=SPEC_VERSION_DRAFT)
    em.register(Scripted(Verdict(decision=Decision.ALLOW)))
    record = asyncio.run(em.emit_unchecked(ctx))
    assert record.verdict.reason == "host_error:context_invalid"
    assert "RFC 8259" in (record.verdict.message or "")


def test_core_message_is_kept() -> None:
    em = InterceptionEmitter(spec=SPEC_VERSION_DRAFT)
    em.register(Scripted({"decision": "maybe"}))  # type: ignore[arg-type]
    record = asyncio.run(em.emit_unchecked(_ctx()))
    assert record.verdict.reason == "host_error:verdict_invalid"
    assert "decision" in (record.verdict.message or "")


# --- a bad seam result ends in a recorded deny, never an exception ---


def _denied(em: InterceptionEmitter, ctx: AgentContext | None = None) -> InterceptionRecord:
    record = asyncio.run(em.emit_unchecked(ctx if ctx is not None else _ctx()))
    assert not record.proceeds
    assert em.results == [record]
    return record


@pytest.mark.parametrize("result", [None, "approve", {}, 5])
def test_resolver_result_of_the_wrong_type_is_a_resolver_failure(result: Any) -> None:
    class Bad:
        def resolve(self, request: ApprovalRequest) -> Any:
            return result

    em = InterceptionEmitter(spec=SPEC_VERSION_DRAFT, resolver=Bad())
    em.register(Scripted(Verdict.escalate(reason="check")))
    record = _denied(em)
    assert record.verdict.reason == "host_error:approval_resolver_failed"
    assert type(result).__name__ in (record.verdict.message or "")


@pytest.mark.parametrize(
    ("outcome", "verdict"),
    [
        ("maybe", Verdict(decision=Decision.ALLOW)),
        (ApprovalOutcome.APPROVE, None),
        (ApprovalOutcome.UNRESOLVED, Verdict(decision=Decision.ALLOW)),
    ],
)
def test_resolution_outcome_and_verdict_must_agree(outcome: Any, verdict: Any) -> None:
    # §9 validation order, step 2.
    class Bad:
        def resolve(self, request: ApprovalRequest) -> Any:
            return SimpleNamespace(
                context_identity=request.context_identity, outcome=outcome, verdict=verdict
            )

    em = InterceptionEmitter(spec=SPEC_VERSION_DRAFT, resolver=Bad())
    em.register(Scripted(Verdict.escalate(reason="check")))
    assert _denied(em).verdict.reason == "host_error:approval_resolver_failed"


@pytest.mark.parametrize("value", [None, 5, "\ud800"])
def test_identity_provider_returning_no_valid_string_denies(value: Any) -> None:
    em = InterceptionEmitter(
        spec=SPEC_VERSION_DRAFT, identity_provider=IdentityProvider("keyed", lambda _ctx: value)
    )
    em.register(Scripted(Verdict(decision=Decision.ALLOW)))
    record = _denied(em)
    assert record.verdict.reason == "host_error:context_invalid"
    assert record.input_identity is None


@pytest.mark.parametrize("second", [None, RuntimeError("SECRET")])
def test_identity_provider_failing_after_dispatch_denies_a_permit(second: Any) -> None:
    # §10.1: a declared provider must not silently unbind the emission.
    calls = 0

    def provider(_ctx: AgentContext) -> Any:
        nonlocal calls
        calls += 1
        if calls == 1:
            return "id"
        if isinstance(second, Exception):
            raise second
        return second

    em = InterceptionEmitter(
        spec=SPEC_VERSION_DRAFT, identity_provider=IdentityProvider("keyed", provider)
    )
    em.register(Scripted(Verdict(decision=Decision.ALLOW)))
    record = _denied(em)
    assert calls == 2
    assert record.verdict.reason == "host_error:context_invalid"
    assert record.input_identity == "id"
    assert record.enforced_identity is None
    assert record.decided_by is None
    assert "SECRET" not in dumps(record.to_wire())


def test_unexpected_dispatch_failure_is_a_recorded_deny(monkeypatch: pytest.MonkeyPatch) -> None:
    async def broken(*_args: Any) -> Any:
        raise RuntimeError("SECRET")

    em = InterceptionEmitter(spec=SPEC_VERSION_DRAFT)
    em.register(Scripted(Verdict(decision=Decision.ALLOW)))
    monkeypatch.setattr(InterceptionEmitter, "_dispatch", broken)
    record = _denied(em)
    assert record.verdict.reason == "host_error:interceptor_failed"
    assert "RuntimeError" in (record.verdict.message or "")
    assert "SECRET" not in dumps(record.to_wire())


def test_context_that_cannot_be_serialized_is_a_recorded_deny() -> None:
    ctx = _ctx()
    ctx["tool_call"]["args"]["n"] = {1, 2}
    em = InterceptionEmitter(spec=SPEC_VERSION_DRAFT)
    em.register(Scripted(Verdict(decision=Decision.ALLOW)))
    record = _denied(em, ctx)
    assert record.verdict.reason == "host_error:context_invalid"
    assert record.interception_point.value == "pre_tool_call"
    assert record.session_id == "s"
