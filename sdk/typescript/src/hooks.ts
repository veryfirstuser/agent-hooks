// Copyright (c) Microsoft. All rights reserved.

/**
 * The hook runtime for `agent-hooks/0.8` and `agent-hooks/draft`.
 *
 * `InterceptionEmitter` implements `agent-hooks/0.1`. This module runs the later versions
 * on the Rust runtime, which owns every rule: validation, composition, approval, identity
 * and records. TypeScript runs the user code and enforces its deadlines.
 *
 * Requests, responses, verdicts and records are plain JSON objects, as the specification
 * of the chosen version defines them.
 */

import {
  DeclarationError,
  DeclarationErrorClass,
  readDeclarationFile,
} from "./declaration";
import { AgentHooksCoreError, HostedEmission, HostedEmitter, coreCall, native } from "./native";

/** The specification versions this module runs. */
export const HOOK_SPEC_VERSIONS: readonly string[] = Object.freeze(native.hostedSpecs());

const MAX_JSON_DEPTH = native.hostedMaxJsonDepth();

/** A JSON object. */
export type JsonObject = Record<string, any>;

/** User code: a function of one JSON-shaped argument, which is its own copy. */
export type Seam = (argument: any) => unknown;

/** Makes the interceptor for one resolved binding (`id`, `config` and so on). */
export type KindFactory = (binding: JsonObject) => Seam;

/** What one emission decided. */
export interface HookResult {
  /** Whether the guarded action may proceed. */
  readonly proceeds: boolean;
  /** The request to act on, with any transforms applied. */
  readonly request: any;
  readonly verdict: JsonObject;
  readonly record: JsonObject;
}

/** The guarded action must not proceed (§6). */
export class HookBlocked extends Error {
  constructor(public readonly result: HookResult) {
    super(`blocked: ${result.verdict.decision} (${result.verdict.reason ?? "no reason"})`);
    this.name = "HookBlocked";
  }
}

/** The host's surface (§13.1). */
export interface HookSurface {
  capabilities?: readonly string[];
  interceptionPoints?: readonly string[];
  toolSeamHostError?: string;
  exposureBound?: string;
}

/** What a host supports and the user code its declaration may name (§7.7.5). */
export class HookRegistry {
  /** @internal */ readonly kinds = new Map<string, KindFactory>();
  /** @internal */ readonly identityProviders = new Map<string, Seam>();
  /** @internal */ readonly approvalResolvers = new Map<string, Seam>();
  /** @internal */ readonly approvalRedactors = new Map<string, Seam>();
  /** @internal */ notifier?: Seam;
  /** @internal */ sink?: (record: JsonObject) => void;
  /** @internal */ conformance = false;

  /** `spec` names one of {@link HOOK_SPEC_VERSIONS}; there is no default. */
  constructor(
    readonly spec: string,
    private readonly surface: HookSurface = {},
  ) {
    if (!HOOK_SPEC_VERSIONS.includes(spec)) {
      throw new RangeError(`spec must be one of ${HOOK_SPEC_VERSIONS.join(", ")}`);
    }
  }

  /** Registers `factory` for bindings of `kind`. The interceptor it makes takes a request
   * and returns a response, `{ verdict: {...} }`, or a promise of one. One that rejects
   * with an `AbortError` counts as cancelled, which `on_error: continue` never covers. */
  addKind(kind: string, factory: KindFactory): this {
    return this.add(this.kinds, kind, factory);
  }

  /** Registers a function from a request to its identity string (§10.1). */
  addIdentityProvider(name: string, provider: Seam): this {
    return this.add(this.identityProviders, name, provider);
  }

  /** Registers a function from an approval request to a resolution (§9). */
  addApprovalResolver(name: string, resolver: Seam): this {
    return this.add(this.approvalResolvers, name, resolver);
  }

  /** Registers a function from a context to the one approvers see (§9). */
  addApprovalRedactor(name: string, redactor: Seam): this {
    return this.add(this.approvalRedactors, name, redactor);
  }

  /** Sets the function that tells the principal about a control that failed and was
   * continued past. `on_error: continue` needs one (§6.3.1). */
  setControlFailureNotifier(notifier: Seam): this {
    this.notifier = requireFunction(notifier);
    return this;
  }

  /** Sets a function that receives every record. Its failure never changes a verdict, and
   * an emission does not wait for it. */
  setRecordSink(sink: (record: JsonObject) => void): this {
    this.sink = requireFunction(sink);
    return this;
  }

  private add<F>(registered: Map<string, F>, name: string, value: F): this {
    if (registered.has(name)) throw new RangeError("this name is already registered");
    registered.set(name, requireFunction(value));
    return this;
  }

  /** @internal */
  toJson(): string {
    return JSON.stringify({
      capabilities: this.surface.capabilities ?? [],
      interception_points: this.surface.interceptionPoints,
      tool_seam_host_error: this.surface.toolSeamHostError,
      exposure_bound: this.surface.exposureBound,
      kinds: [...this.kinds.keys()],
      identity_providers: [...this.identityProviders.keys()],
      approval_resolvers: [...this.approvalResolvers.keys()],
      approval_redactors: [...this.approvalRedactors.keys()],
      control_failure_notifier: this.notifier !== undefined,
      conformance: this.conformance,
    });
  }
}

function requireFunction<F>(value: F): F {
  if (typeof value !== "function") throw new TypeError("expected a function");
  return value;
}

/** Throws for a value `JSON.stringify` would change or drop. An object member that is
 * `undefined` counts as absent. */
function checkShape(value: unknown, depth = 1): void {
  if (value === null || typeof value === "string" || typeof value === "boolean") return;
  if (typeof value === "number" && Number.isFinite(value)) return;
  if (typeof value !== "object") throw new TypeError(`JSON cannot carry a ${typeof value}`);
  if (depth > MAX_JSON_DEPTH) throw new RangeError(`nested more than ${MAX_JSON_DEPTH} levels`);
  if (Array.isArray(value)) {
    // An index loop, because iteration helpers skip the holes that become null.
    for (let i = 0; i < value.length; i++) checkShape(value[i], depth + 1);
    return;
  }
  // A Map, a Date or a class instance would lose or change what it holds.
  const prototype = Object.getPrototypeOf(value);
  if (prototype !== null && Object.getPrototypeOf(prototype) !== null) {
    throw new TypeError("JSON can carry only plain objects");
  }
  if (typeof (value as JsonObject).toJSON === "function") {
    throw new TypeError("JSON can carry only plain objects");
  }
  for (const member of Object.values(value)) {
    if (member !== undefined) checkShape(member, depth + 1);
  }
}

/** JSON text for `value`. Throws if JSON cannot carry it exactly. */
function toJson(value: unknown): string {
  checkShape(value);
  return JSON.stringify(value);
}

type Outcome = "returned" | "failed" | "timed_out" | "cancelled" | "invalid";

/** Runs user code for at most `timeoutMs` and says how it ended, never what it threw. */
async function settle(
  code: () => unknown,
  timeoutMs: number | undefined,
): Promise<[Outcome, unknown]> {
  const started = performance.now();
  let timer: ReturnType<typeof setTimeout> | undefined;
  let result: [Outcome, unknown];
  try {
    const work = (async (): Promise<[Outcome, unknown]> => ["returned", await code()])();
    const deadline = new Promise<[Outcome, unknown]>((resolve) => {
      if (timeoutMs === undefined) return;
      timer = setTimeout(() => resolve(["timed_out", undefined]), timeoutMs);
    });
    result = await Promise.race([work, deadline]);
  } catch (e) {
    result = [e instanceof Error && e.name === "AbortError" ? "cancelled" : "failed", undefined];
  } finally {
    clearTimeout(timer);
  }
  // Code that blocks the event loop cannot be interrupted, but it is still late.
  const late = timeoutMs !== undefined && performance.now() - started > timeoutMs;
  return late ? ["timed_out", undefined] : result;
}

/** Runs the hooks one host declaration binds. Sealed: nothing can be added to it. */
export class HookEmitter {
  private constructor(
    /** The specification version this emitter runs. */
    readonly spec: string,
    private readonly core: HostedEmitter,
    private readonly interceptors: ReadonlyMap<string, Seam>,
    private readonly seams: Readonly<Record<string, Seam | undefined>>,
    private readonly sink: ((record: JsonObject) => void) | undefined,
  ) {}

  /** Loads the declaration in the file at `path` (§7.7). */
  static async fromDeclarationPath(path: string, registry: HookRegistry): Promise<HookEmitter> {
    return HookEmitter.fromDeclarationJson(await readDeclarationFile(path), registry);
  }

  /** Loads a declaration given as a value (§7.7). */
  static fromDeclarationValue(value: unknown, registry: HookRegistry): HookEmitter {
    let text: string;
    try {
      text = toJson(value);
    } catch (e) {
      throw DeclarationError.single(
        DeclarationErrorClass.Malformed,
        "",
        `cannot serialize: ${(e as Error)?.name}`,
      );
    }
    return HookEmitter.fromDeclarationJson(text, registry);
  }

  /** Loads a declaration given as JSON text (§7.7). Throws a {@link DeclarationError} on a
   * refusal; nothing has run or been recorded then. */
  static fromDeclarationJson(text: string, registry: HookRegistry): HookEmitter {
    let core: HostedEmitter;
    try {
      core = coreCall(() => native.HostedEmitter.load(registry.spec, text, registry.toJson()));
    } catch (e) {
      if (e instanceof AgentHooksCoreError && e.code.startsWith("declaration_error:")) {
        throw DeclarationError.fromCore(e.code, e.detail);
      }
      throw e;
    }
    const declaration: JsonObject = JSON.parse(core.declaration());
    const interceptors = new Map<string, Seam>();
    declaration.bindings.forEach((binding: JsonObject, index: number) => {
      const reject = (detail: string) =>
        DeclarationError.single(
          DeclarationErrorClass.BindingRejected,
          `/bindings/${index}`,
          detail,
        );
      const { id, kind } = binding;
      let interceptor: unknown;
      try {
        interceptor = registry.kinds.get(kind)!(binding);
      } catch (e) {
        // The type only: a message may quote the configuration (§6.3).
        const type = e instanceof Error ? e.constructor.name : typeof e;
        throw reject(`the kind factory threw ${type}`);
      }
      if (typeof interceptor !== "function") {
        throw reject("the kind factory did not return a function");
      }
      interceptors.set(id, interceptor as Seam);
    });
    const { identity_provider, approval } = declaration.configuration;
    const seams = {
      identity: registry.identityProviders.get(identity_provider),
      approval: registry.approvalResolvers.get(approval.resolver),
      redact: registry.approvalRedactors.get(approval.redactor),
      notify: registry.notifier,
    };
    return new HookEmitter(registry.spec, core, interceptors, seams, registry.sink);
  }

  /** The resolved declaration, with every default filled in (§7.7.7). */
  get declaration(): JsonObject {
    return JSON.parse(this.core.declaration());
  }

  /** The retained records, oldest first (`records.max_buffered`). */
  get records(): JsonObject[] {
    return JSON.parse(this.core.records());
  }

  /** How many records were evicted because of `records.max_buffered`. */
  get droppedRecords(): number {
    return this.core.droppedRecords();
  }

  /** Runs the hooks for `request`. Throws {@link HookBlocked} if the guarded action must
   * not proceed. */
  async emit(request: JsonObject): Promise<HookResult> {
    const result = await this.emitUnchecked(request);
    if (!result.proceeds) throw new HookBlocked(result);
    return result;
  }

  /** {@link emit}, but returns a block. The caller must check `proceeds`. */
  async emitUnchecked(request: JsonObject): Promise<HookResult> {
    const text = this.requestJson(request);
    const emission = this.core.emit(text);
    const waiting = new Map<number, Promise<() => void>>();
    for (;;) {
      const step: JsonObject = JSON.parse(coreCall(() => emission.step()));
      if (step.done) return this.finish(step);
      for (const call of step.calls) waiting.set(call.id, this.run(emission, call));
      // Answering here, not in `run`, means that a call which ends after the emission is
      // over reports to nobody.
      const answer = await Promise.race(
        [...waiting].map(async ([id, ended]) => {
          const report = await ended;
          return () => {
            waiting.delete(id);
            report();
          };
        }),
      );
      answer();
    }
  }

  private requestJson(request: JsonObject): string {
    try {
      return toJson(request);
    } catch {
      // JSON cannot carry this request. Send only what identifies the point, so that the
      // runtime denies it as invalid and records that (§6.3).
      let point: unknown;
      try {
        point = request.interception_point;
      } catch {
        /* a throwing getter: the point stays unknown */
      }
      return JSON.stringify({
        spec: this.spec,
        interception_point: typeof point === "string" ? point : undefined,
      });
    }
  }

  /** Runs the user code for one call. Resolves to the action that reports how it ended. */
  private async run(emission: HostedEmission, call: JsonObject): Promise<() => void> {
    const { id, kind, index: _index, ...notice } = call;
    const seam = kind === "interceptor" ? this.interceptors.get(call.binding) : this.seams[kind];
    const argument =
      kind === "notify" ? notice : kind === "redact" ? call.context : call.request;
    let [outcome, answer] = await settle(() => seam!(argument), call.timeout_ms);
    let value = "";
    if (outcome === "returned") {
      try {
        value = kind === "notify" ? "null" : toJson(answer);
      } catch {
        outcome = "invalid";
      }
    }
    return () => coreCall(() => emission.answer(id, outcome, value));
  }

  private finish(step: JsonObject): HookResult {
    const { proceeds, request, verdict, record } = step;
    if (this.sink) {
      // A sink never changes the verdict, whether it throws or rejects (§10.3).
      const sink: (record: JsonObject) => unknown = this.sink;
      void (async () => sink(structuredClone(record)))().catch(() => {});
    }
    return { proceeds, request, verdict, record };
  }
}
