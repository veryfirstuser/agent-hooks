// Copyright (c) Microsoft. All rights reserved.

//! Every draft vector against the draft runtime. Advisory: the draft-tests job runs it, and
//! the `draft_` prefix keeps it out of the required set.

use agent_hooks::draft::Capability;
use agent_hooks_conformance::draft::{load_vectors, run_vector, Status};
use std::path::Path;

#[tokio::test(start_paused = true)]
async fn draft_vectors_pass_on_the_draft_runtime() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../conformance/draft/vectors");
    let vectors = load_vectors(&dir).unwrap();
    let mut skipped = Vec::new();
    let mut failures = Vec::new();
    for v in &vectors {
        match run_vector(v).await {
            Ok(Status::Passed) => {}
            // The harness buffers caller-bound output (§12.1), so it does not stream.
            Ok(Status::Skipped(missing)) if missing == [Capability::IncrementalOutput] => {
                skipped.push(v.id.as_str())
            }
            Ok(other) => failures.push(format!("{}: unexpected status {other:?}", v.id)),
            Err(error) => failures.push(format!("{} ({}): {error}", v.id, v.title)),
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
    // Exact ids: a vector must not start being skipped unnoticed.
    assert_eq!(
        skipped,
        ["AH-CTK-110", "AH-CTK-111", "AH-CTK-112", "AH-CTK-113"]
    );
}
