// Copyright (c) Microsoft. All rights reserved.

/**
 * Runs conformance vectors through `hooks.ts` (§13.2).
 *
 * The scripted agent, the scripts and the assertions are in the Rust core, shared by every
 * SDK. This module supplies what is under test: the TypeScript emitter.
 */

import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { isDeepStrictEqual } from "node:util";

import { DeclarationError } from "../declaration";
import { HookEmitter, HookRegistry, JsonObject, Seam } from "../hooks";
import { HostedVectorRun, coreCall, native } from "../native";
import type { VectorResult } from "./runner";

/** Does what a script says: returns its answer, or fails the way it names. */
async function act(scripted: string, argument: JsonObject): Promise<unknown> {
  const action: JsonObject = JSON.parse(scripted);
  switch (action.fault) {
    case undefined:
      return action.return;
    case "raise":
      throw new Error("ctk scripted fault");
    case "cancel":
      throw Object.assign(new Error("ctk scripted cancellation"), { name: "AbortError" });
    case "hang":
      return new Promise(() => {});
    case "mutate":
      // The interceptor changes the request it was given, which must affect nothing.
      for (const key of Object.keys(argument)) delete argument[key];
      argument.ctk = "mutated";
      return { verdict: { decision: "allow", reason: "ctk:mutated" } };
    default:
      throw new Error("unknown scripted fault");
  }
}

function registryFor(
  spec: string,
  run: HostedVectorRun,
  capabilities: readonly string[],
  messages: string[],
): HookRegistry {
  const scripted = (binding: JsonObject): Seam => {
    const script: unknown = binding.config?.script;
    if (!Number.isInteger(script) || (script as number) < 0 || (script as number) >= run.scriptCount()) {
      throw new RangeError("config.script must name a script of the vector");
    }
    return (request) =>
      act(coreCall(() => run.intercept(script as number, JSON.stringify(request))), request);
  };
  const registry = new HookRegistry(spec, { capabilities })
    .addKind("ctk.scripted", scripted)
    .addKind("ctk.managed", scripted)
    .addIdentityProvider("ctk-fault", () => {
      throw new Error("ctk scripted provider fault");
    })
    .addApprovalResolver("ctk-scripted", (request) =>
      act(coreCall(() => run.resolve(JSON.stringify(request))), request),
    )
    .addApprovalRedactor("ctk-redact", (context) =>
      JSON.parse(coreCall(() => run.redact(JSON.stringify(context)))),
    )
    .setControlFailureNotifier((notice) => {
      messages.push(notice.message);
    });
  registry.conformance = true;
  return registry;
}

/** The emitter, or the code of the refusal. */
async function load(from: () => HookEmitter | Promise<HookEmitter>): Promise<HookEmitter | string> {
  try {
    return await from();
  } catch (e) {
    if (e instanceof DeclarationError) return e.code;
    throw e;
  }
}

/** Runs `vector` under `spec` for a host with `capabilities`. */
export async function runHookVector(
  spec: string,
  vector: JsonObject,
  capabilities: readonly string[],
): Promise<VectorResult> {
  const run = coreCall(() => native.HostedVectorRun.create(spec, JSON.stringify(vector)));
  const detail = run.skipReason([...capabilities]);
  if (detail !== null) {
    const { id, title, part } = vector;
    return { id, title, part, status: "skip", detail, failures: [] };
  }
  const messages: string[] = [];
  const registry = registryFor(spec, run, capabilities, messages);
  const text = run.document();
  const folder = mkdtempSync(join(tmpdir(), "agent-hooks-ctk-"));
  let loaded: (HookEmitter | string)[];
  try {
    // §7.7.7: every way to load the document must agree.
    const path = join(folder, "declaration.json");
    writeFileSync(path, text);
    loaded = [
      await load(() => HookEmitter.fromDeclarationJson(text, registry)),
      await load(() => HookEmitter.fromDeclarationValue(JSON.parse(text), registry)),
      await load(() => HookEmitter.fromDeclarationPath(path, registry)),
    ];
  } finally {
    rmSync(folder, { recursive: true });
  }
  const forms = loaded.map((e) => (typeof e === "string" ? e : e.declaration));
  const emitter = loaded[0];
  const records: JsonObject[] = [];
  if (typeof emitter !== "string") {
    let request = coreCall(() => run.next(null));
    while (request !== null) {
      const result = await emitter.emitUnchecked(JSON.parse(request));
      records.push(result.record);
      const reply = JSON.stringify({
        proceeds: result.proceeds,
        request: result.request,
        reason: result.verdict.reason,
      });
      request = coreCall(() => run.next(reply));
    }
  }
  return JSON.parse(
    coreCall(() =>
      run.check(
        JSON.stringify(records),
        JSON.stringify(messages),
        typeof emitter === "string" ? emitter : null,
        forms.every((form) => isDeepStrictEqual(form, forms[0])),
      ),
    ),
  );
}
