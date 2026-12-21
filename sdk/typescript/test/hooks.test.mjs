// Copyright (c) Microsoft. All rights reserved.

// The hook runtime for 0.8, on what TypeScript adds to the Rust runtime: running user
// code, its deadlines, and what becomes of its failures.

import assert from "node:assert/strict";
import { dirname, resolve } from "node:path";
import { test } from "node:test";
import { fileURLToPath } from "node:url";

import { DeclarationError } from "../dist/index.js";
import { loadVectors, runHookVector } from "../dist/ctk/index.js";
import { HOOK_SPEC_VERSIONS, HookBlocked, HookEmitter, HookRegistry } from "../dist/hooks.js";

const here = dirname(fileURLToPath(import.meta.url));
const SPEC = "agent-hooks/0.8";
const ALLOW = { verdict: { decision: "allow" } };
const SECRET = "user secret in a message";

// JavaScript numbers cannot carry the large integers of 090, 091 and 095, and the scripted
// agent has no incremental_output (§12.1). Any other skip is a regression.
const EXPECTED_SKIPS = [
  "AH-CTK-090",
  "AH-CTK-091",
  "AH-CTK-095",
  "AH-CTK-110",
  "AH-CTK-111",
  "AH-CTK-112",
  "AH-CTK-113",
];

test("the released 0.8 vectors pass", async (t) => {
  const skipped = [];
  for (const vector of loadVectors(resolve(here, "../../../conformance/0.8/vectors"))) {
    await t.test(`${vector.id} ${vector.title}`, async () => {
      const result = await runHookVector(SPEC, vector, [
        "host_declaration",
        "model_calls",
        "tool_calls",
      ]);
      if (result.status === "skip") skipped.push(result.id);
      else assert.equal(result.status, "pass", result.failures.join("\n"));
    });
  }
  assert.deepEqual(skipped.sort(), EXPECTED_SKIPS);
});

function request(content = "hello") {
  return {
    spec: SPEC,
    interception_point: "input",
    timestamp: "2026-01-01T00:00:00Z",
    input: { role: "user", content },
  };
}

function emitterFor(interceptors, { configuration = {}, binding = {}, prepare } = {}) {
  const records = [];
  const registry = new HookRegistry(SPEC)
    .addKind("test.kind", ({ config }) => interceptors[config.index])
    .setRecordSink((record) => records.push(record));
  prepare?.(registry);
  const emitter = HookEmitter.fromDeclarationValue(
    {
      spec: SPEC,
      configuration,
      bindings: interceptors.map((_, index) => ({
        id: `b${index}`,
        kind: "test.kind",
        config: { index },
        ...binding,
      })),
    },
    registry,
  );
  return { emitter, records };
}

const cyclic = {};
cyclic.self = cyclic;

for (const [name, interceptor, reason] of [
  ["throws", () => { throw new Error(SECRET); }, "interceptor_failed"],
  ["throws a non-error", () => { throw SECRET; }, "interceptor_failed"],
  ["rejects", async () => { throw new Error(SECRET); }, "interceptor_failed"],
  ["is aborted", async () => AbortSignal.abort().throwIfAborted(), "interceptor_failed"],
  ["never returns", () => new Promise(() => {}), "interceptor_timeout"],
  ["blocks the event loop", () => {
    const end = performance.now() + 100;
    while (performance.now() < end);
    return ALLOW;
  }, "interceptor_timeout"],
  ["returns nothing", () => undefined, "verdict_invalid"],
  ["returns a function", () => () => ALLOW, "verdict_invalid"],
  ["returns a cycle", () => cyclic, "verdict_invalid"],
  ["returns a Map", () => new Map([["verdict", ALLOW.verdict]]), "verdict_invalid"],
  ["returns NaN", () => ({ verdict: { decision: "allow", x: NaN } }), "verdict_invalid"],
]) {
  test(`an interceptor that ${name} denies with a record`, async () => {
    const { emitter, records } = emitterFor([interceptor], { binding: { timeout_ms: 50 } });
    await assert.rejects(emitter.emit(request()), (error) => {
      assert.ok(error instanceof HookBlocked);
      assert.equal(error.result.verdict.decision, "deny");
      assert.equal(error.result.verdict.reason, `host_error:${reason}`);
      assert.deepEqual(records, [error.result.record]);
      assert.ok(!`${error.message}${JSON.stringify(error.result)}`.includes(SECRET));
      return true;
    });
  });
}

test("an async interceptor transforms the request", async () => {
  const { emitter, records } = emitterFor([
    async (copy) => {
      copy.input.content = "changed in the copy only";
      const input = { role: "user", content: "clean" };
      return { verdict: { decision: "transform", transform: { input } } };
    },
  ]);
  const original = request("dirty");
  const result = await emitter.emit(original);
  assert.equal(result.request.input.content, "clean");
  assert.deepEqual(original, request("dirty"));
  assert.notEqual(records[0].input_identity, records[0].enforced_identity);
});

for (const [name, content] of [
  ["a function", () => {}],
  ["NaN", NaN],
  ["a bigint", 1n],
  ["a Date", new Date(0)],
  ["a hole in an array", [, 1]],
  ["a cycle", cyclic],
  ["an unpaired surrogate", "\ud800"],
]) {
  test(`a request with ${name} denies with a record`, async () => {
    const { emitter, records } = emitterFor([() => ALLOW]);
    const bad = request();
    bad.input.metadata = { content };
    const result = await emitter.emitUnchecked(bad);
    assert.equal(result.proceeds, false);
    assert.equal(result.verdict.reason, "host_error:context_invalid");
    assert.deepEqual(records, [result.record]);
  });
}

test("a request that is not an object denies", async () => {
  const { emitter } = emitterFor([() => ALLOW]);
  for (const bad of [undefined, null, "text", []]) {
    assert.equal((await emitter.emitUnchecked(bad)).proceeds, false);
  }
});

test("nesting is limited by the runtime, not by the declaration limit", async () => {
  const { emitter } = emitterFor([() => ALLOW]);
  // The request, its input and metadata are three levels of the 127.
  for (const [levels, proceeds] of [[40, true], [124, true], [125, false], [5000, false]]) {
    let deep = "x";
    for (let i = 0; i < levels; i++) deep = [deep];
    const nested = request();
    nested.input.metadata = { deep };
    assert.equal((await emitter.emitUnchecked(nested)).proceeds, proceeds, `${levels}`);
  }
});

test("parallel interceptors run at the same time", async () => {
  // Each interceptor returns only once the other has started.
  const arrive = [];
  const arrived = [0, 1].map((i) => new Promise((done) => { arrive[i] = done; }));
  const meet = (me) => async () => {
    arrive[me]();
    await arrived[1 - me];
    return ALLOW;
  };
  const { emitter } = emitterFor([meet(0), meet(1)], {
    configuration: { composition: { profile: "parallel/strictest" } },
    binding: { timeout_ms: 1000 },
  });
  assert.ok((await emitter.emit(request())).proceeds);
});

test("a sink that throws, rejects or changes the record changes nothing", async () => {
  for (const sink of [
    () => { throw new Error(SECRET); },
    async () => { throw new Error(SECRET); },
    (record) => { delete record.verdict; },
  ]) {
    const { emitter } = emitterFor([() => ALLOW], { prepare: (r) => r.setRecordSink(sink) });
    assert.equal((await emitter.emit(request())).record.verdict.decision, "allow");
    // An unhandled rejection would fail the test run here.
    await new Promise((done) => setImmediate(done));
  }
});

test("a failing factory refuses the declaration", () => {
  const load = (factory) =>
    HookEmitter.fromDeclarationValue(
      { spec: SPEC, bindings: [{ id: "b", kind: "test.kind" }] },
      new HookRegistry(SPEC).addKind("test.kind", factory),
    );
  for (const [factory, detail] of [
    [() => { throw new TypeError(SECRET); }, "TypeError"],
    [() => undefined, "function"],
  ]) {
    assert.throws(
      () => load(factory),
      (error) => {
        assert.ok(error instanceof DeclarationError);
        assert.equal(error.code, "declaration_error:binding_rejected");
        assert.equal(error.findings[0].pointer, "/bindings/0");
        assert.ok(error.message.includes(detail));
        assert.ok(!error.message.includes(SECRET));
        return true;
      },
    );
  }
});

test("a declaration with a number JavaScript would round is refused", () => {
  const text = `{"spec":"${SPEC}","bindings":[{"id":"b","kind":"test.kind","config":{"n":9007199254740993}}]}`;
  const registry = new HookRegistry(SPEC).addKind("test.kind", () => () => ALLOW);
  assert.throws(() => HookEmitter.fromDeclarationJson(text, registry), {
    code: "declaration_error:invalid_field",
  });
});

test("registration mistakes are refused", () => {
  assert.deepEqual(HOOK_SPEC_VERSIONS, [SPEC, "agent-hooks/draft"]);
  assert.throws(() => new HookRegistry("agent-hooks/0.1"), /spec must be one of/);
  const registry = new HookRegistry(SPEC).addKind("test.kind", () => () => ALLOW);
  assert.throws(() => registry.addKind("test.kind", () => () => ALLOW), /already registered/);
  assert.throws(() => registry.addIdentityProvider("test.identity", null), /function/);
});
