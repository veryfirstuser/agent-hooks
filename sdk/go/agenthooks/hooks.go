// Copyright (c) Microsoft. All rights reserved.

package agenthooks

// The hook runtime for agent-hooks/0.8 and agent-hooks/draft.
//
// InterceptionEmitter implements agent-hooks/0.1. HookEmitter runs the later versions on
// the Rust runtime, which owns every rule: validation, composition, approval, identity
// and records. Go runs the user code and enforces its deadlines.

import (
	"bytes"
	"context"
	"encoding/json"
	"errors"
	"fmt"
	"slices"
	"strings"
	"time"
	"unicode/utf8"
)

// SpecVersion08 is the wire string of specification 0.8. HookEmitter runs it;
// InterceptionEmitter does not.
const SpecVersion08 = "agent-hooks/0.8"

// HookSpecVersions lists the wire strings HookEmitter runs.
var HookSpecVersions = []string{SpecVersion08, SpecVersionDraft}

// HookFunc is user code: a function from one JSON value to another. It gets its own copy
// of its argument and should return when ctx is done. An error for which
// errors.Is(err, context.Canceled) holds counts as cancelled, which on_error: continue
// never covers.
//
// JSON text crosses unchanged, so numbers keep their exact value. Beware that
// json.Marshal replaces invalid UTF-8 in strings instead of failing.
type HookFunc func(ctx context.Context, argument json.RawMessage) (json.RawMessage, error)

// HookBinding is one resolved entry of a declaration's bindings.
type HookBinding struct {
	ID     string          `json:"id"`
	Kind   string          `json:"kind"`
	Config json.RawMessage `json:"config"`
}

// HookKindFactory makes the interceptor for one binding: a function from a request to a
// response, {"verdict": {...}}.
type HookKindFactory func(binding HookBinding) (HookFunc, error)

// HookSurface describes the host (section 13.1).
type HookSurface struct {
	Capabilities       []string `json:"capabilities"`
	InterceptionPoints []string `json:"interception_points,omitempty"`
	ToolSeamHostError  string   `json:"tool_seam_host_error,omitempty"`
	ExposureBound      string   `json:"exposure_bound,omitempty"`
}

// HookRegistry holds what a host supports and the user code its declaration may name
// (section 7.7.5). Fill it before loading; an emitter keeps what it was loaded with.
type HookRegistry struct {
	// Spec is one of HookSpecVersions; there is no default.
	Spec    string
	Surface HookSurface
	Kinds   map[string]HookKindFactory
	// IdentityProviders map a request to its identity, a JSON string (section 10.1).
	IdentityProviders map[string]HookFunc
	// ApprovalResolvers map an approval request to a resolution (section 9).
	ApprovalResolvers map[string]HookFunc
	// ApprovalRedactors map a context to the one approvers see (section 9).
	ApprovalRedactors map[string]HookFunc
	// ControlFailureNotifier tells the principal about a control that failed and was
	// continued past. on_error: continue needs it (section 6.3.1). Its result is ignored.
	ControlFailureNotifier HookFunc
	// RecordSink receives every record. A panic in it never changes a verdict.
	RecordSink func(record json.RawMessage)

	conformance bool
}

func (r *HookRegistry) hostJSON() (string, error) {
	surface := r.Surface
	if surface.Capabilities == nil {
		surface.Capabilities = []string{}
	}
	for _, functions := range []map[string]HookFunc{
		r.IdentityProviders, r.ApprovalResolvers, r.ApprovalRedactors,
	} {
		for _, f := range functions {
			if f == nil {
				return "", &HostRegistryError{Detail: "a registered function is nil"}
			}
		}
	}
	text, err := json.Marshal(struct {
		HookSurface
		Kinds             []string `json:"kinds"`
		IdentityProviders []string `json:"identity_providers"`
		ApprovalResolvers []string `json:"approval_resolvers"`
		ApprovalRedactors []string `json:"approval_redactors"`
		Notifier          bool     `json:"control_failure_notifier"`
		Conformance       bool     `json:"conformance"`
	}{
		surface,
		sortedKeys(r.Kinds),
		sortedKeys(r.IdentityProviders),
		sortedKeys(r.ApprovalResolvers),
		sortedKeys(r.ApprovalRedactors),
		r.ControlFailureNotifier != nil,
		r.conformance,
	})
	return string(text), err
}

// HookResult is what one emission decided.
type HookResult struct {
	// Proceeds says whether the guarded action may proceed.
	Proceeds bool `json:"proceeds"`
	// Request is the request to act on, with any transforms applied.
	Request json.RawMessage `json:"request"`
	Verdict json.RawMessage `json:"verdict"`
	Record  json.RawMessage `json:"record"`
}

// HookBlockedError says that the guarded action must not proceed (section 6).
type HookBlockedError struct {
	Result HookResult
	// Cause is the context's error if the caller's context ended during the emission.
	Cause error
}

func (e *HookBlockedError) Error() string {
	var verdict struct{ Decision, Reason string }
	_ = json.Unmarshal(e.Result.Verdict, &verdict)
	if verdict.Reason == "" {
		verdict.Reason = "no reason"
	}
	return fmt.Sprintf("blocked: %s (%s)", verdict.Decision, verdict.Reason)
}

func (e *HookBlockedError) Unwrap() error { return e.Cause }

// HookEmitter runs the hooks one host declaration binds. It is sealed: nothing can be
// added to it. It is safe for concurrent use.
type HookEmitter struct {
	spec         string
	native       *nativeHookEmitter
	interceptors map[string]HookFunc
	seams        map[string]HookFunc
	sink         func(json.RawMessage)
}

// NewHookEmitter loads a declaration (section 7.7). A refusal is a *DeclarationError;
// nothing has run or been recorded then.
func NewHookEmitter(decl HostDeclaration, reg *HookRegistry) (*HookEmitter, error) {
	if !slices.Contains(HookSpecVersions, reg.Spec) {
		return nil, &HostRegistryError{
			Detail: "Spec must be one of " + strings.Join(HookSpecVersions, ", "),
		}
	}
	host, err := reg.hostJSON()
	if err != nil {
		return nil, err
	}
	native, err := loadNativeHookEmitter(reg.Spec, decl.text, host)
	if err != nil {
		return nil, declarationErrorFrom(err)
	}
	text, err := native.declaration()
	if err != nil {
		return nil, err
	}
	var resolved struct {
		Bindings      []HookBinding `json:"bindings"`
		Configuration struct {
			IdentityProvider string `json:"identity_provider"`
			Approval         struct{ Resolver, Redactor string }
		} `json:"configuration"`
	}
	if err := json.Unmarshal([]byte(text), &resolved); err != nil {
		return nil, err
	}
	e := &HookEmitter{
		spec:         reg.Spec,
		native:       native,
		interceptors: make(map[string]HookFunc, len(resolved.Bindings)),
		seams: map[string]HookFunc{
			"identity": reg.IdentityProviders[resolved.Configuration.IdentityProvider],
			"approval": reg.ApprovalResolvers[resolved.Configuration.Approval.Resolver],
			"redact":   reg.ApprovalRedactors[resolved.Configuration.Approval.Redactor],
			"notify":   reg.ControlFailureNotifier,
		},
		sink: reg.RecordSink,
	}
	for i, binding := range resolved.Bindings {
		interceptor, detail := makeInterceptor(reg.Kinds[binding.Kind], binding)
		if detail != "" {
			pointer := fmt.Sprintf("/bindings/%d", i)
			return nil, newDeclarationError(DeclarationBindingRejected, pointer, detail)
		}
		e.interceptors[binding.ID] = interceptor
	}
	return e, nil
}

// makeInterceptor runs a kind factory. A failure is described by type only: its message
// may quote the configuration (section 6.3).
func makeInterceptor(factory HookKindFactory, binding HookBinding) (f HookFunc, detail string) {
	defer func() {
		if r := recover(); r != nil {
			f, detail = nil, fmt.Sprintf("the kind factory panicked: %T", r)
		}
	}()
	f, err := factory(binding)
	switch {
	case err != nil:
		return nil, fmt.Sprintf("the kind factory failed: %T", err)
	case f == nil:
		return nil, "the kind factory returned no interceptor"
	}
	return f, ""
}

// Declaration returns the resolved declaration, with every default filled in
// (section 7.7.7).
func (e *HookEmitter) Declaration() (json.RawMessage, error) {
	text, err := e.native.declaration()
	return json.RawMessage(text), err
}

// Records returns the retained records, oldest first, and how many were evicted because
// of records.max_buffered.
func (e *HookEmitter) Records() (records []json.RawMessage, dropped uint64, err error) {
	text, err := e.native.records()
	if err != nil {
		return nil, 0, err
	}
	var out struct {
		Records []json.RawMessage `json:"records"`
		Dropped uint64            `json:"dropped"`
	}
	err = json.Unmarshal([]byte(text), &out)
	return out.Records, out.Dropped, err
}

// Emit runs the hooks for request. If the guarded action must not proceed, the error is a
// *HookBlockedError. The action may proceed only if the error is nil.
func (e *HookEmitter) Emit(ctx context.Context, request json.RawMessage) (HookResult, error) {
	result, err := e.EmitUnchecked(ctx, request)
	if err == nil && !result.Proceeds {
		err = &HookBlockedError{Result: result, Cause: ctx.Err()}
	}
	return result, err
}

// hookCall is user code the runtime asks for.
type hookCall struct {
	ID        uint64          `json:"id"`
	Kind      string          `json:"kind"`
	Binding   string          `json:"binding"`
	TimeoutMs *uint64         `json:"timeout_ms"`
	Request   json.RawMessage `json:"request"`
	Context   json.RawMessage `json:"context"`

	Reason            json.RawMessage `json:"reason"`
	Message           json.RawMessage `json:"message"`
	InterceptionPoint json.RawMessage `json:"interception_point"`
}

// hookAnswer is how a call ended.
type hookAnswer struct {
	id      uint64
	outcome string
	value   string
}

// EmitUnchecked is Emit, but a block is a result and not an error. The caller must check
// Proceeds. An error means the runtime itself failed: the action must not proceed.
//
// If ctx ends during the emission, the open calls are abandoned and the emission is
// decided and recorded as a cancelled one.
func (e *HookEmitter) EmitUnchecked(ctx context.Context, request json.RawMessage) (HookResult, error) {
	emission, err := e.native.emit(e.requestText(request))
	if err != nil {
		return HookResult{}, err
	}
	defer emission.free()
	answers := make(chan hookAnswer)
	over := make(chan struct{})
	defer close(over)
	for {
		text, err := emission.step()
		if err != nil {
			return HookResult{}, err
		}
		var step struct {
			HookResult
			Done  bool       `json:"done"`
			Calls []hookCall `json:"calls"`
		}
		if err := json.Unmarshal([]byte(text), &step); err != nil {
			return HookResult{}, err
		}
		if step.Done {
			e.deliver(step.Record)
			return step.HookResult, nil
		}
		for _, call := range step.Calls {
			go func(call hookCall) {
				outcome, value := e.run(ctx, call)
				select {
				case answers <- hookAnswer{call.ID, outcome, value}:
				case <-over:
				}
			}(call)
		}
		answer := <-answers
		if err := emission.answer(answer); err != nil {
			return HookResult{}, err
		}
	}
}

// crossesUnchanged reports whether text can cross the C string boundary as it is.
func crossesUnchanged(text []byte) bool {
	return utf8.Valid(text) && bytes.IndexByte(text, 0) < 0
}

// requestText is the request to send. One that cannot cross is replaced by what identifies
// its point, which the runtime denies as invalid and records (section 6.3).
func (e *HookEmitter) requestText(request json.RawMessage) string {
	if crossesUnchanged(request) {
		return string(request)
	}
	var known struct {
		InterceptionPoint string `json:"interception_point,omitempty"`
		Spec              string `json:"spec"`
	}
	_ = json.Unmarshal(request, &known)
	known.Spec = e.spec
	text, _ := json.Marshal(known)
	return string(text)
}

// run runs the user code for one call and says how it ended, never what it failed with.
func (e *HookEmitter) run(ctx context.Context, call hookCall) (outcome, value string) {
	f, argument := e.seams[call.Kind], call.Request
	switch call.Kind {
	case "interceptor":
		f = e.interceptors[call.Binding]
	case "redact":
		argument = call.Context
	case "notify":
		binding, _ := json.Marshal(call.Binding)
		argument, _ = json.Marshal(map[string]json.RawMessage{
			"binding":            binding,
			"reason":             call.Reason,
			"message":            call.Message,
			"interception_point": call.InterceptionPoint,
		})
	}
	if ctx.Err() != nil {
		return "cancelled", ""
	}
	bounded, cancel := ctx, context.CancelFunc(func() {})
	if call.TimeoutMs != nil {
		bounded, cancel = context.WithTimeout(ctx, time.Duration(*call.TimeoutMs)*time.Millisecond)
	}
	defer cancel()

	type ending struct {
		value json.RawMessage
		err   error
	}
	ended := make(chan ending, 1)
	go func() {
		// Also what a panic or runtime.Goexit ends with.
		end := ending{err: errors.New("did not return")}
		defer func() {
			_ = recover()
			ended <- end
		}()
		value, err := f(bounded, argument)
		end = ending{value, err}
	}()
	var end ending
	select {
	case end = <-ended:
	case <-bounded.Done():
	}
	switch {
	case ctx.Err() != nil:
		return "cancelled", ""
	case bounded.Err() != nil:
		// Late, even if it did return.
		return "timed_out", ""
	case errors.Is(end.err, context.Canceled):
		return "cancelled", ""
	case end.err != nil:
		return "failed", ""
	case call.Kind == "notify":
		return "returned", "null"
	case !crossesUnchanged(end.value):
		return "invalid", ""
	}
	return "returned", string(end.value)
}

// deliver hands a record to the sink, whose failure changes nothing (section 10.3).
func (e *HookEmitter) deliver(record json.RawMessage) {
	if e.sink == nil {
		return
	}
	defer func() { _ = recover() }()
	e.sink(bytes.Clone(record))
}
