// Copyright (c) Microsoft. All rights reserved.

package conformance

import (
	"context"
	"encoding/json"

	"github.com/responsibleai/agent-hooks/sdk/go/agenthooks"
)

// RunHookVector runs one vector through agenthooks.HookEmitter under spec, for a host with
// capabilities.
func RunHookVector(
	ctx context.Context, spec string, vector map[string]any, capabilities []string,
) (VectorResult, error) {
	text, err := json.Marshal(vector)
	if err != nil {
		return VectorResult{}, err
	}
	return agenthooks.CtkRunHookVector(ctx, spec, string(text), capabilities)
}
