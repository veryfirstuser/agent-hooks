// Copyright (c) Microsoft. All rights reserved.

//! PyO3 bindings: `agent_hooks._core`.
//!
//! Thin wrapper over `agent_hooks::ffi_surface`. All functions take and
//! return Python `str` (UTF-8 JSON); errors raise `AgentHooksCoreError`
//! with `.code` set to the §11 `host_error:*` string (or, from the two
//! declaration functions, a §7.7.6 `declaration_error:*` string) and
//! `.detail` set to the core's detail text.

use agent_hooks::ffi_surface as core;
use agent_hooks::hosted;
use pyo3::create_exception;
use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use std::sync::Mutex;

create_exception!(_core, AgentHooksCoreError, PyValueError);

fn map_err(py: Python<'_>, e: core::FfiError) -> PyErr {
    let (code, detail) = e;
    let exc = AgentHooksCoreError::new_err(format!("{code}: {detail}"));
    // Attach .code so the Python wrapper can map to HostError enum without
    // parsing the message, and .detail so a declaration refusal's JSON
    // findings can be rebuilt without parsing it either.
    let _ = exc.value(py).setattr("code", code);
    let _ = exc.value(py).setattr("detail", detail);
    exc
}

#[pyfunction]
fn canonical_json(py: Python<'_>, value_json: &str) -> PyResult<String> {
    core::canonical_json(value_json).map_err(|e| map_err(py, e))
}

#[pyfunction]
fn context_identity(py: Python<'_>, ctx_json: &str) -> PyResult<String> {
    core::context_identity(ctx_json).map_err(|e| map_err(py, e))
}

#[pyfunction]
fn validate_verdict(py: Python<'_>, spec: &str, verdict_json: &str) -> PyResult<String> {
    core::validate_verdict(spec, verdict_json).map_err(|e| map_err(py, e))
}

#[pyfunction]
fn normalize_interceptor_response(
    py: Python<'_>,
    spec: &str,
    response_json: &str,
) -> PyResult<String> {
    core::normalize_interceptor_response(spec, response_json).map_err(|e| map_err(py, e))
}

/// §4/§6.3: envelope validation (fail closed, value-free detail).
#[pyfunction]
fn validate_envelope(py: Python<'_>, ctx_json: &str) -> PyResult<String> {
    core::validate_envelope(ctx_json).map_err(|e| map_err(py, e))
}

#[pyfunction]
fn apply_transform(
    py: Python<'_>,
    target_json: &str,
    path: &str,
    value_json: &str,
) -> PyResult<String> {
    core::apply_transform(target_json, path, value_json).map_err(|e| map_err(py, e))
}

#[pyfunction]
fn apply_transform_ctx(
    py: Python<'_>,
    ctx_json: &str,
    path: &str,
    value_json: &str,
) -> PyResult<String> {
    core::apply_transform_ctx(ctx_json, path, value_json).map_err(|e| map_err(py, e))
}

#[pyfunction]
fn validate_transform_ctx(
    py: Python<'_>,
    ctx_json: &str,
    path: &str,
    value_json: &str,
) -> PyResult<String> {
    core::validate_transform_ctx(ctx_json, path, value_json).map_err(|e| map_err(py, e))
}

#[pyfunction]
fn finalize(
    py: Python<'_>,
    ctx_json: &str,
    verdict_json: &str,
    mode: &str,
    options_json: &str,
) -> PyResult<String> {
    core::finalize(ctx_json, verdict_json, mode, options_json).map_err(|e| map_err(py, e))
}

#[pyfunction]
fn compose_aggregate(
    py: Python<'_>,
    spec: &str,
    composition_json: &str,
    verdicts_json: &str,
) -> PyResult<String> {
    core::compose_aggregate(spec, composition_json, verdicts_json).map_err(|e| map_err(py, e))
}

/// §6.3.1 `on_error: continue`: the substituted allow, its
/// `substituted_for` value and the principal notice for one failing
/// registration (`{binding, reason, index?, interception_point?}` in,
/// `{verdict, substituted_for, notice}` out). A reason outside the three
/// covered failures is refused with `host_error:context_invalid`.
#[pyfunction]
fn control_failure_substitute(py: Python<'_>, request_json: &str) -> PyResult<String> {
    core::control_failure_substitute(request_json).map_err(|e| map_err(py, e))
}

/// §6.3.1 typed outcome of an interceptor that owns its own deadline:
/// `{"outcome": "verdict" | "timeout" | "cancelled" | "failed", ...}` in,
/// `{verdict, failure: null | {reason, detail, continuable}}` out.
#[pyfunction]
fn managed_outcome(py: Python<'_>, spec: &str, outcome_json: &str) -> PyResult<String> {
    core::managed_outcome(spec, outcome_json).map_err(|e| map_err(py, e))
}

// ---- host declaration (§7.7) ---------------------------------------------

/// §7.7.2: `{"current": "...", "supported": [...]}`.
#[pyfunction]
fn declaration_versions() -> String {
    core::declaration_versions()
}

/// Steps 2 to 10 of §7.7.6: validate a document and resolve it against
/// the host's surface and registered names. Raises `AgentHooksCoreError`
/// with a `declaration_error:*` code and JSON findings in `.detail`.
#[pyfunction]
fn declaration_resolve(py: Python<'_>, document_json: &str, host_json: &str) -> PyResult<String> {
    core::declaration_resolve(document_json, host_json).map_err(|e| map_err(py, e))
}

// ---- CTK engine (§13.2) ---------------------------------------------------

#[pyfunction]
fn ctk_scripted_intercept(py: Python<'_>, rules_json: &str, ctx_json: &str) -> PyResult<String> {
    core::ctk_scripted_intercept(rules_json, ctx_json).map_err(|e| map_err(py, e))
}

#[pyfunction]
fn ctk_scripted_resolve(
    py: Python<'_>,
    rules_json: &str,
    ctx_json: &str,
    identity: &str,
) -> PyResult<String> {
    core::ctk_scripted_resolve(rules_json, ctx_json, identity).map_err(|e| map_err(py, e))
}

#[pyfunction]
fn ctk_should_skip(
    py: Python<'_>,
    vector_json: &str,
    harness_caps_json: &str,
) -> PyResult<String> {
    core::ctk_should_skip(vector_json, harness_caps_json).map_err(|e| map_err(py, e))
}

#[pyfunction]
fn ctk_assert(
    py: Python<'_>,
    vector_json: &str,
    recorded_json: &str,
    run_record_json: &str,
) -> PyResult<String> {
    core::ctk_assert(vector_json, recorded_json, run_record_json).map_err(|e| map_err(py, e))
}

/// The hook runtime for `agent-hooks/0.8` and the draft (`agent_hooks.hooks`).
#[pyclass(frozen)]
struct HostedEmitter(hosted::Emitter);

#[pymethods]
impl HostedEmitter {
    #[new]
    fn new(py: Python<'_>, spec: &str, document_json: &str, host_json: &str) -> PyResult<Self> {
        hosted::Emitter::load(spec, document_json, host_json)
            .map(Self)
            .map_err(|e| map_err(py, e))
    }

    fn declaration(&self) -> &str {
        self.0.declaration_json()
    }

    fn emit(&self, request_json: String) -> HostedEmission {
        HostedEmission(Mutex::new(self.0.emit(request_json)))
    }

    fn records(&self) -> String {
        self.0.buffered_records_json()
    }

    fn dropped_records(&self) -> u64 {
        self.0.dropped_records()
    }
}

/// One emission: `step` returns calls for the host to run, which `answer` settles.
#[pyclass(frozen)]
struct HostedEmission(Mutex<hosted::Emission>);

#[pymethods]
impl HostedEmission {
    fn step(&self, py: Python<'_>) -> PyResult<String> {
        // Hashing a large request takes a while; let other Python threads run.
        py.detach(|| self.0.lock().unwrap().step())
            .map_err(|e| map_err(py, e))
    }

    fn answer(&self, py: Python<'_>, id: u64, outcome: &str, value: String) -> PyResult<()> {
        py.detach(|| self.0.lock().unwrap().answer(id, outcome, value))
            .map_err(|e| map_err(py, e))
    }
}

/// One conformance vector run against a [`HostedEmitter`] (§13.2).
#[pyclass(frozen)]
struct HostedVectorRun(Mutex<hosted::ctk::VectorRun>);

#[pymethods]
impl HostedVectorRun {
    #[new]
    fn new(py: Python<'_>, spec: &str, vector_json: &str) -> PyResult<Self> {
        hosted::ctk::VectorRun::new(spec, vector_json)
            .map(|run| Self(Mutex::new(run)))
            .map_err(|e| map_err(py, e))
    }

    fn skip_reason(&self, capabilities: Vec<String>) -> Option<String> {
        let capabilities: Vec<&str> = capabilities.iter().map(String::as_str).collect();
        self.0.lock().unwrap().skip_reason(&capabilities)
    }

    fn document(&self) -> String {
        self.0.lock().unwrap().document().to_owned()
    }

    fn script_count(&self) -> usize {
        self.0.lock().unwrap().script_count()
    }

    fn intercept(&self, py: Python<'_>, script: usize, request_json: &str) -> PyResult<String> {
        let mut run = self.0.lock().unwrap();
        run.intercept(script, request_json)
            .map_err(|e| map_err(py, e))
    }

    fn resolve(&self, py: Python<'_>, request_json: &str) -> PyResult<String> {
        let run = self.0.lock().unwrap();
        run.resolve(request_json).map_err(|e| map_err(py, e))
    }

    fn redact(&self, py: Python<'_>, context_json: &str) -> PyResult<String> {
        let run = self.0.lock().unwrap();
        run.redact(context_json).map_err(|e| map_err(py, e))
    }

    #[pyo3(signature = (result_json, /))]
    fn next(&self, py: Python<'_>, result_json: Option<&str>) -> PyResult<Option<String>> {
        let mut run = self.0.lock().unwrap();
        run.next(result_json).map_err(|e| map_err(py, e))
    }

    #[pyo3(signature = (records_json, host_messages_json, load_error, paths_equivalent, /))]
    fn check(
        &self,
        py: Python<'_>,
        records_json: &str,
        host_messages_json: &str,
        load_error: Option<&str>,
        paths_equivalent: bool,
    ) -> PyResult<String> {
        let run = self.0.lock().unwrap();
        run.check(records_json, host_messages_json, load_error, paths_equivalent)
            .map_err(|e| map_err(py, e))
    }
}

#[pymodule]
fn _core(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add("AgentHooksCoreError", m.py().get_type::<AgentHooksCoreError>())?;
    m.add("HOSTED_SPECS", hosted::SUPPORTED_SPECS.to_vec())?;
    m.add("HOSTED_MAX_JSON_DEPTH", hosted::MAX_JSON_DEPTH)?;
    m.add_class::<HostedEmitter>()?;
    m.add_class::<HostedEmission>()?;
    m.add_class::<HostedVectorRun>()?;
    m.add_function(wrap_pyfunction!(canonical_json, m)?)?;
    m.add_function(wrap_pyfunction!(context_identity, m)?)?;
    m.add_function(wrap_pyfunction!(validate_verdict, m)?)?;
    m.add_function(wrap_pyfunction!(normalize_interceptor_response, m)?)?;
    m.add_function(wrap_pyfunction!(validate_envelope, m)?)?;
    m.add_function(wrap_pyfunction!(apply_transform, m)?)?;
    m.add_function(wrap_pyfunction!(apply_transform_ctx, m)?)?;
    m.add_function(wrap_pyfunction!(validate_transform_ctx, m)?)?;
    m.add_function(wrap_pyfunction!(finalize, m)?)?;
    m.add_function(wrap_pyfunction!(compose_aggregate, m)?)?;
    m.add_function(wrap_pyfunction!(control_failure_substitute, m)?)?;
    m.add_function(wrap_pyfunction!(managed_outcome, m)?)?;
    m.add_function(wrap_pyfunction!(declaration_versions, m)?)?;
    m.add_function(wrap_pyfunction!(declaration_resolve, m)?)?;
    m.add_function(wrap_pyfunction!(ctk_scripted_intercept, m)?)?;
    m.add_function(wrap_pyfunction!(ctk_scripted_resolve, m)?)?;
    m.add_function(wrap_pyfunction!(ctk_should_skip, m)?)?;
    m.add_function(wrap_pyfunction!(ctk_assert, m)?)?;
    Ok(())
}
