// Copyright (c) Microsoft. All rights reserved.

package agenthooks

// cgo handles for the hook runtime; see native.go for the build.

/*
#include <stdlib.h>
#include "agent_hooks.h"
*/
import "C"

import (
	"encoding/json"
	"runtime"
)

// nativeHookEmitter owns an AhHookEmitter, freed when the garbage collector finds it.
type nativeHookEmitter struct{ handle *C.AhHookEmitter }

func loadNativeHookEmitter(spec, document, host string) (*nativeHookEmitter, error) {
	cs, fs := cstr(spec)
	defer fs()
	cd, fd := cstr(document)
	defer fd()
	ch, fh := cstr(host)
	defer fh()
	var handle *C.AhHookEmitter
	if _, err := unwrap(C.ah_hook_emitter_load(cs, cd, ch, &handle)); err != nil {
		return nil, err
	}
	e := &nativeHookEmitter{handle}
	runtime.SetFinalizer(e, func(e *nativeHookEmitter) { C.ah_hook_emitter_free(e.handle) })
	return e, nil
}

func (e *nativeHookEmitter) declaration() (string, error) {
	defer runtime.KeepAlive(e)
	return unwrap(C.ah_hook_emitter_declaration(e.handle))
}

func (e *nativeHookEmitter) records() (string, error) {
	defer runtime.KeepAlive(e)
	return unwrap(C.ah_hook_emitter_records(e.handle))
}

func (e *nativeHookEmitter) emit(request string) (*nativeHookEmission, error) {
	defer runtime.KeepAlive(e)
	cr, fr := cstr(request)
	defer fr()
	var handle *C.AhHookEmission
	if _, err := unwrap(C.ah_hook_emitter_emit(e.handle, cr, &handle)); err != nil {
		return nil, err
	}
	return &nativeHookEmission{handle}, nil
}

// nativeHookEmission owns an AhHookEmission until free.
type nativeHookEmission struct{ handle *C.AhHookEmission }

func (e *nativeHookEmission) step() (string, error) {
	return unwrap(C.ah_hook_emission_step(e.handle))
}

func (e *nativeHookEmission) answer(a hookAnswer) error {
	co, fo := cstr(a.outcome)
	defer fo()
	cv, fv := cstr(a.value)
	defer fv()
	_, err := unwrap(C.ah_hook_emission_answer(e.handle, C.uint64_t(a.id), co, cv))
	return err
}

func (e *nativeHookEmission) free() { C.ah_hook_emission_free(e.handle) }

// nativeHookVectorRun owns an AhHookVectorRun until free.
type nativeHookVectorRun struct{ handle *C.AhHookVectorRun }

func newNativeHookVectorRun(spec, vector string) (*nativeHookVectorRun, error) {
	cs, fs := cstr(spec)
	defer fs()
	cv, fv := cstr(vector)
	defer fv()
	var handle *C.AhHookVectorRun
	if _, err := unwrap(C.ah_ctk_hook_run_new(cs, cv, &handle)); err != nil {
		return nil, err
	}
	return &nativeHookVectorRun{handle}, nil
}

// call calls a method of the run and decodes its result into out.
func (r *nativeHookVectorRun) call(method string, arguments map[string]any, out any) error {
	text, err := json.Marshal(map[string]any{method: arguments})
	if err != nil {
		return err
	}
	cc, fc := cstr(string(text))
	defer fc()
	result, err := unwrap(C.ah_ctk_hook_run_call(r.handle, cc))
	if err != nil {
		return err
	}
	return json.Unmarshal([]byte(result), out)
}

func (r *nativeHookVectorRun) free() { C.ah_ctk_hook_run_free(r.handle) }
