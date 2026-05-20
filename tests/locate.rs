//! End-to-end fault-localization tests for `regex` properties.
//!
//! Each `#[test]` runs `crabcheck::quickcheck_with_locate!` on one property
//! from `etna-faultloc.rs`. Tests never panic — they print the LocateResult
//! and emit one `@@LOCATE@@ <json>` line per property so a harness can
//! collect machine-readable suspect summaries.

use regex::etna::{
    property_alternation_literal_from_alt_str, property_capture_locations_get_overflow,
    property_gc_ne_separator_negation, regex_source_from_seed, PropertyResult,
};

fn to_opt(r: PropertyResult) -> Option<bool> {
    match r {
        PropertyResult::Pass => Some(true),
        PropertyResult::Fail(_) => Some(false),
        PropertyResult::Discard => None,
    }
}

fn gc_ne_separator_negation_wrapper(tag: usize) -> Option<bool> {
    to_opt(property_gc_ne_separator_negation(tag as u8))
}

fn capture_locations_get_overflow_wrapper(shift: usize) -> Option<bool> {
    // Property discards shift < 32, and the `index * 2` overflow only
    // fires at the top of the usize range. The crabcheck log2-scaled
    // `usize` generator tops out around shift=14, so lift into 60..=63
    // where the overflow actually triggers on 64-bit systems.
    let shift = (60 + (shift % 4)) as u8;
    to_opt(property_capture_locations_get_overflow(shift))
}

fn alternation_literal_from_alt_wrapper(seed: usize) -> Option<bool> {
    // Mirror the etna-faultloc wrapper: derive a library-faithful regex source
    // from a `usize` seed so crabcheck's mutation/shrink machinery has
    // something concrete to work with.
    let pat = regex_source_from_seed(seed as u64);
    to_opt(property_alternation_literal_from_alt_str(&pat))
}

fn emit_locate_json(r: &crabcheck::profiling::LocateResult) {
    use crabcheck::quickcheck::ResultStatus;
    let status = match &r.run.status {
        ResultStatus::Failed { .. } => "Failed",
        ResultStatus::Finished => "Finished",
        ResultStatus::GaveUp => "GaveUp",
        ResultStatus::TimedOut => "TimedOut",
        ResultStatus::Aborted { .. } => "Aborted",
    };
    let top = if let Some(s) = r.top() {
        serde_json::json!({
            "rank": s.rank,
            "file": s.region.file,
            "function": s.region.function,
            "start_line": s.region.start_line,
            "end_line": s.region.end_line,
            "ochiai": s.region.suspiciousness.ochiai,
            "delta": s.region.delta,
            "panic_overlap": s.panic_overlap,
            "confidence": format!("{}", s.confidence),
            "confidence_rule": s.confidence_rule,
        })
    } else {
        serde_json::Value::Null
    };
    let top_5: Vec<_> = r
        .suspects
        .iter()
        .take(5)
        .map(|s| {
            serde_json::json!({
                "rank": s.rank,
                "file": s.region.file,
                "function": s.region.function,
                "start_line": s.region.start_line,
                "end_line": s.region.end_line,
                "confidence": format!("{}", s.confidence),
                "confidence_rule": s.confidence_rule,
                "panic_overlap": s.panic_overlap,
            })
        })
        .collect();
    let diags: Vec<_> = r.diagnostics.iter().map(|d| d.tag()).collect();
    let out = serde_json::json!({
        "status": status,
        "passed": r.run.passed,
        "discarded": r.run.discarded,
        "n_panics": r.n_panics,
        "n_suspects": r.suspects.len(),
        "top": top,
        "top_5": top_5,
        "diagnostics": diags,
    });
    println!("@@LOCATE@@ {}", out);
}

#[test]
fn locate_gc_ne_separator_negation() {
    let report = crabcheck::quickcheck_with_locate!(gc_ne_separator_negation_wrapper, "regex");
    eprintln!("{report}");
    emit_locate_json(&report);
}

#[test]
fn locate_capture_locations_get_overflow() {
    let report =
        crabcheck::quickcheck_with_locate!(capture_locations_get_overflow_wrapper, "regex");
    eprintln!("{report}");
    emit_locate_json(&report);
}

#[test]
fn locate_alternation_literal_from_alt() {
    let report = crabcheck::quickcheck_with_locate!(alternation_literal_from_alt_wrapper, "regex");
    eprintln!("{report}");
    emit_locate_json(&report);
}
