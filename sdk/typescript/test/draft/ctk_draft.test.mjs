// Copyright (c) Microsoft. All rights reserved.

// Advisory (the draft-tests job): the full draft suite on the hook runtime.

import { fileURLToPath } from "node:url";
import { dirname, resolve } from "node:path";
import { test } from "node:test";
import assert from "node:assert/strict";

import { SPEC_VERSION_DRAFT } from "../../dist/index.js";
import { loadVectors, runHookVector } from "../../dist/ctk/index.js";

const here = dirname(fileURLToPath(import.meta.url));
const vectors = loadVectors(resolve(here, "../../../../conformance/draft/vectors"));
const capabilities = ["host_declaration", "model_calls", "tool_calls", "skill_loads"];
// Large integers (090, 091, 095) and incremental output (110 to 113); see hooks.test.mjs.
const expectedSkips = ["090", "091", "095", "110", "111", "112", "113"].map((n) => `AH-CTK-${n}`);

test("the full draft suite is selected", () => {
  assert.ok(vectors.length > 0);
});

const skipped = [];
for (const v of vectors) {
  test(`draft ${v.id} ${v.title}`, async () => {
    const r = await runHookVector(SPEC_VERSION_DRAFT, v, capabilities);
    if (r.status === "skip") skipped.push(r.id);
    else assert.equal(r.status, "pass", r.failures.join("\n"));
  });
}

test("draft capability skip set matches the manifest", () => {
  assert.deepEqual(skipped.sort(), expectedSkips);
});
