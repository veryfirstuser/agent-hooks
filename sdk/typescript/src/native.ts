// Copyright (c) Microsoft. All rights reserved.

/**
 * Loader for the napi-rs native module + typed re-export.
 *
 * `@napi-rs/cli build` emits `agent-hooks.<platform>.node` alongside a
 * generated `index.js` loader; this module re-exports it with types and
 * the `AgentHooksCoreError` unwrapping so callers get `.code`.
 */

// napi-rs emits a platform-detecting loader at ../binding.js (see
// package.json scripts.build:native --js binding.js).
// eslint-disable-next-line @typescript-eslint/no-var-requires
const binding = require("../binding.js") as {
  canonicalJson(valueJson: string): string;
  contextIdentity(ctxJson: string): string;
  validateVerdict(spec: string, verdictJson: string): string;
  normalizeInterceptorResponse(spec: string, responseJson: string): string;
  validateEnvelope(ctxJson: string): string;
  applyTransform(targetJson: string, path: string, valueJson: string): string;
  applyTransformCtx(ctxJson: string, path: string, valueJson: string): string;
  validateTransformCtx(ctxJson: string, path: string, valueJson: string): string;
  finalize(ctxJson: string, verdictJson: string, mode: string, optionsJson: string): string;
  composeAggregate(spec: string, compositionJson: string, verdictsJson: string): string;
  controlFailureSubstitute(requestJson: string): string;
  managedOutcome(spec: string, outcomeJson: string): string;
  ctkScriptedIntercept(rulesJson: string, ctxJson: string): string;
  ctkScriptedResolve(rulesJson: string, ctxJson: string, identity: string): string;
  ctkShouldSkip(vectorJson: string, capsJson: string): string;
  ctkAssert(vectorJson: string, recordedJson: string, runRecordJson: string): string;
  declarationVersions(): string;
  declarationValidate(documentJson: string): string;
  declarationResolve(documentJson: string, hostJson: string): string;
  declarationResolveSurface(documentJson: string, surfaceJson: string): string;
  hostedSpecs(): string[];
  hostedMaxJsonDepth(): number;
  HostedEmitter: {
    load(spec: string, documentJson: string, hostJson: string): HostedEmitter;
  };
  HostedVectorRun: { create(spec: string, vectorJson: string): HostedVectorRun };
};

/** The hook runtime for 0.8 and the draft (`hooks.ts`). Methods throw raw errors: call
 * them through {@link coreCall}. */
export interface HostedEmitter {
  declaration(): string;
  emit(requestJson: string): HostedEmission;
  records(): string;
  droppedRecords(): number;
}

/** One emission: `step` returns calls for the host to run, which `answer` settles. */
export interface HostedEmission {
  step(): string;
  answer(id: number, outcome: string, value: string): void;
}

/** One conformance vector run against a {@link HostedEmitter} (§13.2). */
export interface HostedVectorRun {
  skipReason(capabilities: string[]): string | null;
  document(): string;
  scriptCount(): number;
  intercept(script: number, requestJson: string): string;
  resolve(requestJson: string): string;
  redact(contextJson: string): string;
  next(resultJson: string | null): string | null;
  check(
    recordsJson: string,
    hostMessagesJson: string,
    loadError: string | null,
    pathsEquivalent: boolean,
  ): string;
}

/** Thrown by every native function on failure. `.code` is the §11
 *  `host_error:*` wire string, or a §7.7.6 `declaration_error:*`
 *  string from the declaration functions (the detail is then JSON
 *  findings, which `declaration.ts` retypes as `DeclarationError`). */
export class AgentHooksCoreError extends Error {
  constructor(
    public readonly code: string,
    public readonly detail: string,
  ) {
    super(`${code}: ${detail}`);
    this.name = "AgentHooksCoreError";
  }
}

function wrap<A extends unknown[], R>(fn: (...a: A) => R): (...a: A) => R {
  return (...a: A) => {
    try {
      return fn(...a);
    } catch (e) {
      const msg = String((e as Error).message ?? e);
      const sep = msg.indexOf("\u001f");
      if (sep > 0) throw new AgentHooksCoreError(msg.slice(0, sep), msg.slice(sep + 1));
      throw e;
    }
  };
}

/** Runs `call`, turning a native failure into an {@link AgentHooksCoreError}. */
export function coreCall<R>(call: () => R): R {
  return wrap(call)();
}

export const native = {
  canonicalJson: wrap(binding.canonicalJson),
  contextIdentity: wrap(binding.contextIdentity),
  validateVerdict: wrap(binding.validateVerdict),
  normalizeInterceptorResponse: wrap(binding.normalizeInterceptorResponse),
  validateEnvelope: wrap(binding.validateEnvelope),
  applyTransform: wrap(binding.applyTransform),
  applyTransformCtx: wrap(binding.applyTransformCtx),
  validateTransformCtx: wrap(binding.validateTransformCtx),
  finalize: wrap(binding.finalize),
  composeAggregate: wrap(binding.composeAggregate),
  controlFailureSubstitute: wrap(binding.controlFailureSubstitute),
  managedOutcome: wrap(binding.managedOutcome),
  ctkScriptedIntercept: wrap(binding.ctkScriptedIntercept),
  ctkScriptedResolve: wrap(binding.ctkScriptedResolve),
  ctkShouldSkip: wrap(binding.ctkShouldSkip),
  ctkAssert: wrap(binding.ctkAssert),
  declarationVersions: binding.declarationVersions,
  declarationValidate: wrap(binding.declarationValidate),
  declarationResolve: wrap(binding.declarationResolve),
  declarationResolveSurface: wrap(binding.declarationResolveSurface),
  hostedSpecs: binding.hostedSpecs,
  hostedMaxJsonDepth: binding.hostedMaxJsonDepth,
  HostedEmitter: binding.HostedEmitter,
  HostedVectorRun: binding.HostedVectorRun,
};
