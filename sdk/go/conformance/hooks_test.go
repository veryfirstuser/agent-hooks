// Copyright (c) Microsoft. All rights reserved.

package conformance

import (
	"context"
	"path/filepath"
	"slices"
	"strings"
	"testing"

	"github.com/responsibleai/agent-hooks/sdk/go/agenthooks"
)

var hookCapabilities = []string{
	"host_declaration", "model_calls", "tool_calls", "int64_json", "bigint_json",
}

// runHookVectors runs a bundle and checks that only incremental output (§12.1) is skipped:
// the scripted agent releases nothing before its hook ran.
func runHookVectors(t *testing.T, spec, bundle string, capabilities []string) {
	vectors, err := LoadVectors(filepath.Join("..", "..", "..", "conformance", bundle, "vectors"))
	if err != nil {
		t.Fatal(err)
	}
	var skipped []string
	for _, v := range vectors {
		r, err := RunHookVector(context.Background(), spec, v, capabilities)
		switch {
		case err != nil:
			t.Errorf("%v: %v", v["id"], err)
		case r.Status == "skip":
			skipped = append(skipped, r.ID)
		case r.Status != "pass":
			t.Errorf("%s:\n  - %s", r.ID, strings.Join(r.Failures, "\n  - "))
		}
	}
	want := []string{"AH-CTK-110", "AH-CTK-111", "AH-CTK-112", "AH-CTK-113"}
	if !slices.Equal(skipped, want) {
		t.Errorf("skipped %v, want %v", skipped, want)
	}
}

func TestReleasedHookVectorsPass(t *testing.T) {
	runHookVectors(t, agenthooks.SpecVersion08, "0.8", hookCapabilities)
}

// TestDraftSuiteHookVectorsPass is advisory (the draft-tests job).
func TestDraftSuiteHookVectorsPass(t *testing.T) {
	runHookVectors(t, agenthooks.SpecVersionDraft, "draft",
		append([]string{"skill_loads"}, hookCapabilities...))
}
