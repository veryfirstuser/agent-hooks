// Copyright (c) Microsoft. All rights reserved.

package agenthooks

// Runs conformance vectors through HookEmitter (section 13.2). The scripted agent, the
// scripts and the assertions are in the Rust core, shared by every SDK. This file
// supplies what is under test: the Go emitter.

import (
	"context"
	"encoding/json"
	"errors"
	"fmt"
	"os"
	"path/filepath"
	"sync"
)

// CtkRunHookVector runs one vector under spec for a host with capabilities.
func CtkRunHookVector(
	ctx context.Context, spec, vectorJSON string, capabilities []string,
) (CtkVectorResult, error) {
	fail := func(err error) (CtkVectorResult, error) { return CtkVectorResult{}, err }
	run, err := newNativeHookVectorRun(spec, vectorJSON)
	if err != nil {
		return fail(err)
	}
	defer run.free()
	var skip *string
	if err := run.call("skip_reason", map[string]any{"capabilities": capabilities}, &skip); err != nil {
		return fail(err)
	}
	if skip != nil {
		var result CtkVectorResult
		err := json.Unmarshal([]byte(vectorJSON), &result)
		result.Status, result.Detail = "skip", *skip
		return result, err
	}
	var document string
	if err := run.call("document", map[string]any{}, &document); err != nil {
		return fail(err)
	}
	messages := &hostMessages{list: []string{}}
	registry := ctkHookRegistry(spec, run, capabilities, messages)

	// Section 7.7.7: every way to load the document must agree.
	folder, err := os.MkdirTemp("", "agent-hooks-ctk-")
	if err != nil {
		return fail(err)
	}
	defer os.RemoveAll(folder)
	path := filepath.Join(folder, "declaration.json")
	if err := os.WriteFile(path, []byte(document), 0o600); err != nil {
		return fail(err)
	}
	var emitter *HookEmitter
	var refusal *string
	var forms []string
	for _, declare := range []func() (HostDeclaration, error){
		func() (HostDeclaration, error) { return LoadDeclarationPath(path) },
		func() (HostDeclaration, error) { return DeclarationFromValue(json.RawMessage(document)) },
		func() (HostDeclaration, error) { return ParseDeclaration([]byte(document)) },
	} {
		loaded, form, err := loadForm(declare, registry)
		if err != nil {
			return fail(err)
		}
		emitter, refusal = loaded, nil
		if loaded == nil {
			refusal = &form
		}
		forms = append(forms, form)
	}

	records := []json.RawMessage{}
	if emitter != nil {
		var request *string
		if err := run.call("next", map[string]any{"result": nil}, &request); err != nil {
			return fail(err)
		}
		for request != nil {
			result, err := emitter.EmitUnchecked(ctx, json.RawMessage(*request))
			if err != nil {
				return fail(err)
			}
			records = append(records, result.Record)
			var verdict struct {
				Reason *string `json:"reason"`
			}
			if err := json.Unmarshal(result.Verdict, &verdict); err != nil {
				return fail(err)
			}
			reply, err := json.Marshal(map[string]any{
				"proceeds": result.Proceeds, "request": result.Request, "reason": verdict.Reason,
			})
			if err != nil {
				return fail(err)
			}
			request = nil
			if err := run.call("next", map[string]any{"result": string(reply)}, &request); err != nil {
				return fail(err)
			}
		}
	}
	recordsJSON, err := json.Marshal(records)
	if err != nil {
		return fail(err)
	}
	messagesJSON, err := json.Marshal(messages.list)
	if err != nil {
		return fail(err)
	}
	var checked string
	if err := run.call("check", map[string]any{
		"records":          string(recordsJSON),
		"host_messages":    string(messagesJSON),
		"load_error":       refusal,
		"paths_equivalent": forms[0] == forms[1] && forms[1] == forms[2],
	}, &checked); err != nil {
		return fail(err)
	}
	var result CtkVectorResult
	err = json.Unmarshal([]byte(checked), &result)
	return result, err
}

type hostMessages struct {
	mu   sync.Mutex
	list []string
}

// loadForm loads a declaration and returns its resolved form, or no emitter and the code
// of the refusal.
func loadForm(
	declare func() (HostDeclaration, error), registry *HookRegistry,
) (*HookEmitter, string, error) {
	declaration, err := declare()
	if err == nil {
		var emitter *HookEmitter
		if emitter, err = NewHookEmitter(declaration, registry); err == nil {
			form, err := emitter.Declaration()
			return emitter, string(form), err
		}
	}
	var refused *DeclarationError
	if errors.As(err, &refused) {
		return nil, refused.Code(), nil
	}
	return nil, "", err
}

func ctkHookRegistry(
	spec string, run *nativeHookVectorRun, capabilities []string, messages *hostMessages,
) *HookRegistry {
	scripted := func(binding HookBinding) (HookFunc, error) {
		var config struct {
			Script *int `json:"script"`
		}
		var count int
		if err := json.Unmarshal(binding.Config, &config); err != nil {
			return nil, err
		}
		if err := run.call("script_count", map[string]any{}, &count); err != nil {
			return nil, err
		}
		if config.Script == nil || *config.Script < 0 || *config.Script >= count {
			return nil, errors.New("config.script must name a script of the vector")
		}
		return ctkScript(run, "intercept", map[string]any{"script": *config.Script}), nil
	}
	return &HookRegistry{
		Spec:    spec,
		Surface: HookSurface{Capabilities: capabilities},
		Kinds:   map[string]HookKindFactory{"ctk.scripted": scripted, "ctk.managed": scripted},
		IdentityProviders: map[string]HookFunc{
			"ctk-fault": func(context.Context, json.RawMessage) (json.RawMessage, error) {
				panic("ctk scripted provider fault")
			},
		},
		ApprovalResolvers: map[string]HookFunc{"ctk-scripted": ctkScript(run, "resolve", nil)},
		ApprovalRedactors: map[string]HookFunc{
			"ctk-redact": func(_ context.Context, view json.RawMessage) (json.RawMessage, error) {
				var redacted string
				err := run.call("redact", map[string]any{"context": string(view)}, &redacted)
				return json.RawMessage(redacted), err
			},
		},
		ControlFailureNotifier: func(_ context.Context, notice json.RawMessage) (json.RawMessage, error) {
			var body struct {
				Message string `json:"message"`
			}
			err := json.Unmarshal(notice, &body)
			messages.mu.Lock()
			defer messages.mu.Unlock()
			messages.list = append(messages.list, body.Message)
			return nil, err
		},
		conformance: true,
	}
}

// ctkScript does what a script of the vector says: returns its answer, or fails the way it
// names.
func ctkScript(run *nativeHookVectorRun, method string, arguments map[string]any) HookFunc {
	return func(ctx context.Context, request json.RawMessage) (json.RawMessage, error) {
		call := map[string]any{"request": string(request)}
		for name, value := range arguments {
			call[name] = value
		}
		var scripted string
		if err := run.call(method, call, &scripted); err != nil {
			return nil, err
		}
		var action struct {
			Fault  string          `json:"fault"`
			Return json.RawMessage `json:"return"`
		}
		if err := json.Unmarshal([]byte(scripted), &action); err != nil {
			return nil, err
		}
		switch action.Fault {
		case "":
			return action.Return, nil
		case "raise":
			panic("ctk scripted fault")
		case "cancel":
			return nil, context.Canceled
		case "hang":
			select {} // Ignores ctx, as a hanging interceptor does.
		case "mutate":
			// The interceptor changes the request it was given, which must affect nothing.
			for i := range request {
				request[i] = ' '
			}
			return json.RawMessage(`{"verdict":{"decision":"allow","reason":"ctk:mutated"}}`), nil
		}
		return nil, fmt.Errorf("unknown scripted fault")
	}
}
