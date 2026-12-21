# Copyright (c) Microsoft. All rights reserved.

"""Code written for 0.1.0b3, which took no specification version, keeps running under 0.1
and is told to name one."""

from __future__ import annotations

import asyncio
import json
import pathlib
import warnings
from collections.abc import Callable
from typing import Any

import agent_hooks
import pytest
from agent_hooks import (
    ALLOW,
    SPEC_VERSION_0_1,
    AgentContextBuilder,
    DeclarationBuilder,
    DeclarationError,
    DeclarationErrorClass,
    HostDeclaration,
    HostRegistry,
    HostSurface,
    InterceptionEmitter,
    InterceptorResponse,
)

DOCUMENT = {"declaration": "agent-hooks-declaration/1.0", "bindings": []}


class Allow:
    def intercept(self, context: Any) -> Any:
        return ALLOW


def registry() -> HostRegistry:
    return HostRegistry(HostSurface())


def builder(**spec: str) -> AgentContextBuilder:
    return AgentContextBuilder(agent_id="a", framework="f", session_id="s", **spec)


def from_path(tmp_path: pathlib.Path) -> InterceptionEmitter:
    path = tmp_path / "host.json"
    path.write_text(json.dumps(DOCUMENT), encoding="utf-8")
    return InterceptionEmitter.from_declaration_path(path, registry())


@pytest.mark.parametrize(
    "use",
    [
        lambda _: builder().spec,
        lambda _: InterceptionEmitter().spec,
        lambda _: DeclarationBuilder().build().as_value()["spec"],
        lambda _: HostDeclaration.builder().build().as_value()["spec"],
        lambda _: InterceptorResponse.parse({"decision": "allow"}) and SPEC_VERSION_0_1,
        lambda _: agent_hooks.SPEC_VERSION,
        lambda _: InterceptionEmitter.from_declaration_value(DOCUMENT, registry()).spec,
        lambda _: InterceptionEmitter.from_declaration_json(json.dumps(DOCUMENT), registry()).spec,
        lambda tmp_path: from_path(tmp_path).spec,
    ],
)
def test_a_missing_version_means_0_1_and_warns_once(
    use: Callable[[pathlib.Path], str], tmp_path: pathlib.Path
) -> None:
    with warnings.catch_warnings(record=True) as caught:
        warnings.simplefilter("always")
        assert use(tmp_path) == SPEC_VERSION_0_1
    assert [w.category for w in caught] == [DeprecationWarning]
    # The warning names the caller's file, not the SDK's.
    assert caught[0].filename == __file__


def test_naming_the_version_does_not_warn() -> None:
    with warnings.catch_warnings():
        warnings.simplefilter("error")
        builder(spec=SPEC_VERSION_0_1)
        InterceptionEmitter(spec=SPEC_VERSION_0_1)
        InterceptorResponse.parse({"decision": "allow"}, SPEC_VERSION_0_1)
        InterceptionEmitter.from_declaration(
            DeclarationBuilder(SPEC_VERSION_0_1).build(), registry()
        )


def test_an_emitter_and_a_builder_without_a_version_work_together() -> None:
    with pytest.warns(DeprecationWarning):
        emitter = InterceptionEmitter().register(Allow())
        context = builder().input(content="hi", role="user")
    record = asyncio.run(emitter.emit_unchecked(context))
    assert record.proceeds


def test_a_document_without_a_version_resolves_as_if_it_named_0_1() -> None:
    text = '\n { "declaration": "agent-hooks-declaration/1.0", "id": "x", "bindings": [ ] }'
    with pytest.warns(DeprecationWarning, match="host declaration document"):
        assumed = InterceptionEmitter.from_declaration_json(text, registry()).declaration
    named = InterceptionEmitter.from_declaration_value(
        {**json.loads(text), "spec": SPEC_VERSION_0_1}, registry()
    ).declaration
    assert assumed and named
    assert assumed.canonical_json() == named.canonical_json()


@pytest.mark.parametrize(
    ("document", "error"),
    [
        ({**DOCUMENT, "spec": None}, DeclarationErrorClass.SPEC_UNSUPPORTED),
        ({**DOCUMENT, "spec": "agent-hooks/9.0"}, DeclarationErrorClass.SPEC_UNSUPPORTED),
        # 1.1 did not exist when documents could leave the version out.
        (
            {**DOCUMENT, "declaration": "agent-hooks-declaration/1.1"},
            DeclarationErrorClass.SPEC_UNSUPPORTED,
        ),
        ({"bindings": []}, DeclarationErrorClass.VERSION_UNSUPPORTED),
    ],
)
def test_other_documents_are_still_refused(
    document: dict[str, Any], error: DeclarationErrorClass
) -> None:
    with warnings.catch_warnings():
        warnings.simplefilter("error")
        with pytest.raises(DeclarationError) as refused:
            InterceptionEmitter.from_declaration_value(document, registry())
    assert refused.value.error_class is error


def test_an_error_after_the_version_is_still_a_refusal() -> None:
    with pytest.warns(DeprecationWarning), pytest.raises(DeclarationError) as refused:
        InterceptionEmitter.from_declaration_value(
            {"declaration": "agent-hooks-declaration/1.0"}, registry()
        )
    assert refused.value.error_class is DeclarationErrorClass.INVALID_FIELD


def test_an_unknown_module_attribute_is_an_error() -> None:
    with pytest.raises(AttributeError, match="SPEC_VERSIONS"):
        _ = agent_hooks.SPEC_VERSIONS
