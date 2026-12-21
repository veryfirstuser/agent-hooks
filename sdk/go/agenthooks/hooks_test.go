// Copyright (c) Microsoft. All rights reserved.

package agenthooks

// The hook runtime for 0.8, on what Go adds to the Rust runtime: running user code, its
// deadlines, and what becomes of its failures.

import (
	"context"
	"encoding/json"
	"errors"
	"fmt"
	"runtime"
	"strings"
	"sync"
	"testing"
	"time"
)

const (
	hookAllow  = `{"verdict":{"decision":"allow"}}`
	hookSecret = "user secret in a message"
)

func allowHook(context.Context, json.RawMessage) (json.RawMessage, error) {
	return json.RawMessage(hookAllow), nil
}

func inputRequest(content string) json.RawMessage {
	return json.RawMessage(`{"spec":"agent-hooks/0.8","interception_point":"input",` +
		`"timestamp":"2026-01-01T00:00:00Z","input":{"role":"user","content":` + content + `}}`)
}

type hookSetup struct {
	configuration string
	binding       string
	prepare       func(*HookRegistry)
}

func newHookEmitter(t *testing.T, setup hookSetup, interceptors ...HookFunc) (*HookEmitter, *[]string) {
	t.Helper()
	records := &[]string{}
	reg := &HookRegistry{
		Spec: SpecVersion08,
		Kinds: map[string]HookKindFactory{"test.kind": func(b HookBinding) (HookFunc, error) {
			var index int
			err := json.Unmarshal(b.Config, &struct{ Index *int }{&index})
			return interceptors[index], err
		}},
		RecordSink: func(r json.RawMessage) { *records = append(*records, string(r)) },
	}
	if setup.prepare != nil {
		setup.prepare(reg)
	}
	var bindings []string
	for i := range interceptors {
		bindings = append(bindings,
			fmt.Sprintf(`{"id":"b%d","kind":"test.kind","config":{"index":%d}%s}`, i, i, setup.binding))
	}
	if setup.configuration == "" {
		setup.configuration = "{}"
	}
	decl, err := ParseDeclaration([]byte(fmt.Sprintf(
		`{"spec":"agent-hooks/0.8","configuration":%s,"bindings":[%s]}`,
		setup.configuration, strings.Join(bindings, ","))))
	if err != nil {
		t.Fatal(err)
	}
	emitter, err := NewHookEmitter(decl, reg)
	if err != nil {
		t.Fatal(err)
	}
	return emitter, records
}

func hookReason(t *testing.T, result HookResult) string {
	t.Helper()
	var verdict struct{ Decision, Reason string }
	if err := json.Unmarshal(result.Verdict, &verdict); err != nil {
		t.Fatal(err)
	}
	return verdict.Decision + " " + verdict.Reason
}

func TestHookEveryInterceptorFailureDeniesWithARecord(t *testing.T) {
	returns := func(text string) HookFunc {
		return func(context.Context, json.RawMessage) (json.RawMessage, error) {
			return json.RawMessage(text), nil
		}
	}
	for name, c := range map[string]struct {
		interceptor HookFunc
		reason      string
	}{
		"error": {func(context.Context, json.RawMessage) (json.RawMessage, error) {
			return nil, errors.New(hookSecret)
		}, "interceptor_failed"},
		"panic": {func(context.Context, json.RawMessage) (json.RawMessage, error) {
			panic(hookSecret)
		}, "interceptor_failed"},
		"goexit": {func(context.Context, json.RawMessage) (json.RawMessage, error) {
			runtime.Goexit()
			return nil, nil
		}, "interceptor_failed"},
		"canceled": {func(context.Context, json.RawMessage) (json.RawMessage, error) {
			return nil, fmt.Errorf("%s: %w", hookSecret, context.Canceled)
		}, "interceptor_failed"},
		"honors its deadline": {func(ctx context.Context, _ json.RawMessage) (json.RawMessage, error) {
			<-ctx.Done()
			return nil, ctx.Err()
		}, "interceptor_timeout"},
		"never returns": {func(context.Context, json.RawMessage) (json.RawMessage, error) {
			select {}
		}, "interceptor_timeout"},
		"returns nothing":     {returns(""), "verdict_invalid"},
		"returns no JSON":     {returns("{"), "verdict_invalid"},
		"returns a NUL":       {returns(hookAllow + "\x00"), "verdict_invalid"},
		"returns broken text": {returns("\"\xff\""), "verdict_invalid"},
	} {
		t.Run(name, func(t *testing.T) {
			emitter, records := newHookEmitter(t, hookSetup{binding: `,"timeout_ms":100`}, c.interceptor)
			result, err := emitter.Emit(context.Background(), inputRequest(`"hello"`))
			var blocked *HookBlockedError
			if !errors.As(err, &blocked) || result.Proceeds {
				t.Fatalf("not blocked: %v", err)
			}
			if got, want := hookReason(t, result), "deny host_error:"+c.reason; got != want {
				t.Errorf("got %q, want %q", got, want)
			}
			if len(*records) != 1 || (*records)[0] != string(result.Record) {
				t.Errorf("records: %v", *records)
			}
			if strings.Contains(err.Error()+string(result.Record), hookSecret) {
				t.Errorf("the user's message leaked: %v %s", err, result.Record)
			}
		})
	}
}

func TestHookTransformAndExactValues(t *testing.T) {
	emitter, _ := newHookEmitter(t, hookSetup{configuration: `{"identity_provider":null}`},
		func(_ context.Context, request json.RawMessage) (json.RawMessage, error) {
			for i := range request {
				request[i] = ' ' // Its own copy: this changes nothing.
			}
			return json.RawMessage(
				`{"verdict":{"decision":"transform","transform":{"input":{"role":"user","content":9007199254740993}}}}`), nil
		})
	original := inputRequest(`"dirty"`)
	before := string(original)
	result, err := emitter.Emit(context.Background(), original)
	if err != nil {
		t.Fatal(err)
	}
	if string(original) != before {
		t.Error("the caller's request changed")
	}
	if !strings.Contains(string(result.Request), "9007199254740993") {
		t.Errorf("the integer was not kept: %s", result.Request)
	}
}

func TestHookARequestThatIsNotJSONDeniesWithARecord(t *testing.T) {
	for _, request := range []string{
		"", "{", "null", string(inputRequest(`"` + "\xff" + `"`)), string(inputRequest(`"x"`)) + "\x00",
	} {
		emitter, records := newHookEmitter(t, hookSetup{}, allowHook)
		result, err := emitter.EmitUnchecked(context.Background(), json.RawMessage(request))
		if err != nil {
			t.Fatal(err)
		}
		if result.Proceeds || hookReason(t, result) != "deny host_error:context_invalid" {
			t.Errorf("%q: %s", request, result.Verdict)
		}
		if len(*records) != 1 {
			t.Errorf("%q: %d records", request, len(*records))
		}
	}
}

func TestHookCancellingTheCallerRecordsADeny(t *testing.T) {
	ctx, cancel := context.WithCancel(context.Background())
	emitter, records := newHookEmitter(t,
		hookSetup{configuration: `{"composition":{"profile":"parallel/strictest"}}`},
		func(context.Context, json.RawMessage) (json.RawMessage, error) {
			cancel()
			select {}
		}, allowHook)
	result, err := emitter.Emit(ctx, inputRequest(`"hello"`))
	if !errors.Is(err, context.Canceled) {
		t.Fatalf("got %v", err)
	}
	if got := hookReason(t, result); got != "deny host_error:interceptor_failed" {
		t.Errorf("got %q", got)
	}
	if len(*records) != 1 {
		t.Errorf("%d records", len(*records))
	}
}

func TestHookParallelInterceptorsRunAtTheSameTime(t *testing.T) {
	var both sync.WaitGroup
	both.Add(2)
	meet := func(context.Context, json.RawMessage) (json.RawMessage, error) {
		both.Done()
		both.Wait()
		return json.RawMessage(hookAllow), nil
	}
	emitter, _ := newHookEmitter(t, hookSetup{
		configuration: `{"composition":{"profile":"parallel/strictest"}}`,
		binding:       `,"timeout_ms":5000`,
	}, meet, meet)
	if _, err := emitter.Emit(context.Background(), inputRequest(`"hello"`)); err != nil {
		t.Fatal(err)
	}
}

func TestHookEmitterIsSafeForConcurrentUse(t *testing.T) {
	emitter, _ := newHookEmitter(t,
		hookSetup{prepare: func(r *HookRegistry) { r.RecordSink = nil }}, allowHook)
	var all sync.WaitGroup
	for i := 0; i < 32; i++ {
		all.Add(1)
		go func() {
			defer all.Done()
			if _, err := emitter.Emit(context.Background(), inputRequest(`"hello"`)); err != nil {
				t.Error(err)
			}
		}()
	}
	all.Wait()
	runtime.GC()
	records, dropped, err := emitter.Records()
	if err != nil || uint64(len(records))+dropped != 32 {
		t.Errorf("%d records, %d dropped, %v", len(records), dropped, err)
	}
}

func TestHookAFailingSinkChangesNothing(t *testing.T) {
	for _, sink := range []func(json.RawMessage){
		func(json.RawMessage) { panic(hookSecret) },
		func(record json.RawMessage) { clear(record) },
	} {
		emitter, _ := newHookEmitter(t,
			hookSetup{prepare: func(r *HookRegistry) { r.RecordSink = sink }}, allowHook)
		result, err := emitter.Emit(context.Background(), inputRequest(`"hello"`))
		if err != nil || !json.Valid(result.Record) {
			t.Errorf("%v %q", err, result.Record)
		}
	}
}

func TestHookAFailingFactoryRefusesTheDeclaration(t *testing.T) {
	decl, err := ParseDeclaration([]byte(`{"spec":"agent-hooks/0.8","bindings":[{"id":"b","kind":"test.kind"}]}`))
	if err != nil {
		t.Fatal(err)
	}
	for name, factory := range map[string]HookKindFactory{
		"error":   func(HookBinding) (HookFunc, error) { return nil, errors.New(hookSecret) },
		"panic":   func(HookBinding) (HookFunc, error) { panic(hookSecret) },
		"nothing": func(HookBinding) (HookFunc, error) { return nil, nil },
	} {
		_, err := NewHookEmitter(decl, &HookRegistry{
			Spec: SpecVersion08, Kinds: map[string]HookKindFactory{"test.kind": factory},
		})
		var refused *DeclarationError
		if !errors.As(err, &refused) || refused.Class != DeclarationBindingRejected ||
			refused.Findings[0].Pointer != "/bindings/0" {
			t.Errorf("%s: %v", name, err)
		} else if strings.Contains(err.Error(), hookSecret) {
			t.Errorf("%s: the user's message leaked: %v", name, err)
		}
	}
}

func TestHookRegistryMistakesAreRefused(t *testing.T) {
	var mistake *HostRegistryError
	for _, reg := range []*HookRegistry{
		{},
		{Spec: SpecVersion01},
		{Spec: SpecVersion08, ApprovalResolvers: map[string]HookFunc{"test.nil": nil}},
	} {
		if _, err := NewHookEmitter(HostDeclaration{text: "{}"}, reg); !errors.As(err, &mistake) {
			t.Errorf("%+v: %v", reg, err)
		}
	}
}

func TestHookDeadlineDoesNotOutliveTheEmission(t *testing.T) {
	ended := make(chan struct{})
	emitter, _ := newHookEmitter(t, hookSetup{binding: `,"timeout_ms":20`},
		func(ctx context.Context, _ json.RawMessage) (json.RawMessage, error) {
			<-ctx.Done()
			close(ended)
			return nil, ctx.Err()
		})
	_, _ = emitter.EmitUnchecked(context.Background(), inputRequest(`"hello"`))
	select {
	case <-ended:
	case <-time.After(5 * time.Second):
		t.Fatal("the interceptor was not told to stop")
	}
}
