//! Compile-time architecture layer isolation checks.
//!
//! Enforces the layer contracts defined in `docs/ARCHITECTURE_LAYERS.md`.
//! These tests read source code via `include_str!` and assert forbidden
//! patterns are absent — a lightweight static analysis gate.
//!
//! Each source check iterates line-by-line and skips `//` comment lines so
//! that self-documenting comments (e.g. "does not use risk_engine") cannot
//! produce false positives. Only real code paths are evaluated.

// -- Helpers ------------------------------------------------------------------

/// Returns `true` if `line` is a comment line (after trimming whitespace).
/// Covers `//` line comments and `//!` / `///` doc comments.
fn is_comment(line: &str) -> bool {
    line.trim().starts_with("//")
}

// -- Crate-level dependency checks --------------------------------------------

/// risk_engine crate must have zero dependency on server crate.
#[test]
fn risk_engine_independent_of_server() {
    let cargo = include_str!("../../risk_engine/Cargo.toml");
    assert!(
        !cargo.contains("server"),
        "risk_engine/Cargo.toml must not depend on server crate"
    );
}

// -- derived module isolation checks -----------------------------------------

/// derived module must not import or use hype_client (no external I/O).
#[test]
fn derived_no_hype_client() {
    let source = include_str!("derived.rs");
    for (i, line) in source.lines().enumerate() {
        if is_comment(line) {
            continue;
        }
        let line_num = i + 1;
        assert!(
            !line.contains("hype_client"),
            "line {line_num}: non-comment reference to hype_client in derived.rs: {line}"
        );
    }
}

/// derived module must not import or use the alerts module.
#[test]
fn derived_no_alerts() {
    let source = include_str!("derived.rs");
    for (i, line) in source.lines().enumerate() {
        if is_comment(line) {
            continue;
        }
        let line_num = i + 1;
        assert!(
            !line.contains("crate::alerts"),
            "line {line_num}: non-comment reference to crate::alerts in derived.rs: {line}"
        );
    }
}

/// derived module must not import or use risk_engine.
#[test]
fn derived_no_risk_engine() {
    let source = include_str!("derived.rs");
    for (i, line) in source.lines().enumerate() {
        if is_comment(line) {
            continue;
        }
        let line_num = i + 1;
        assert!(
            !line.contains("risk_engine"),
            "line {line_num}: non-comment reference to risk_engine in derived.rs: {line}"
        );
    }
}

// -- market_stream module isolation checks ------------------------------------

/// market_stream must not import or use risk_engine.
#[test]
fn market_stream_no_risk_engine() {
    let source = include_str!("market_stream.rs");
    for (i, line) in source.lines().enumerate() {
        if is_comment(line) {
            continue;
        }
        let line_num = i + 1;
        assert!(
            !line.contains("risk_engine"),
            "line {line_num}: non-comment reference to risk_engine in market_stream.rs: {line}"
        );
    }
}

/// market_stream must not import or use the alerts module.
#[test]
fn market_stream_no_alerts() {
    let source = include_str!("market_stream.rs");
    for (i, line) in source.lines().enumerate() {
        if is_comment(line) {
            continue;
        }
        let line_num = i + 1;
        assert!(
            !line.contains("crate::alerts"),
            "line {line_num}: non-comment reference to crate::alerts in market_stream.rs: {line}"
        );
    }
}

// -- Type safety checks -------------------------------------------------------

/// No float types (f32/f64) in derived module — all math must use Decimal.
#[test]
fn derived_no_float_types() {
    let source = include_str!("derived.rs");
    for (i, line) in source.lines().enumerate() {
        if is_comment(line) {
            continue;
        }
        let line_num = i + 1;
        assert!(
            !line.contains(": f32") && !line.contains(": f64"),
            "line {line_num}: float type annotation in derived.rs: {line}"
        );
        assert!(
            !line.contains("as f32") && !line.contains("as f64"),
            "line {line_num}: float cast in derived.rs: {line}"
        );
        assert!(
            !line.contains("<f32>") && !line.contains("<f64>"),
            "line {line_num}: float generic in derived.rs: {line}"
        );
    }
}
