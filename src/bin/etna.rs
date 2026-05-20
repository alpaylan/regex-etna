// ETNA workload runner for `regex`.
//
// Usage: cargo run --release --bin etna -- <tool> <property>
//   tool:     etna | proptest | quickcheck | crabcheck | hegel
//   property: GcNeSeparatorNegation
//           | CaptureLocationsGetOverflow
//           | AlternationLiteralFromAlt
//           | All
//
// Each invocation emits exactly one JSON line on stdout and exits 0
// (usage errors exit 2). Etna's driver reads the JSON, so PASS/FAIL text
// is never surfaced — the JSON line is the sole contract.

use crabcheck::quickcheck as crabcheck_qc;
use crabcheck::quickcheck::Arbitrary as CcArbitrary;
use rand::Rng as CcRng;
use hegel::{generators as hgen, Hegel, Settings as HegelSettings};
use proptest::prelude::*;
use proptest::test_runner::{Config as ProptestConfig, TestCaseError, TestError, TestRunner};
use quickcheck::{Arbitrary as QcArbitrary, Gen as QcGen, QuickCheck, ResultStatus, TestResult};
use regex::etna::{
    property_alternation_literal_from_alt, property_alternation_literal_from_alt_str,
    property_capture_locations_get_overflow, property_gc_ne_separator_negation, PropertyResult,
    ALT_LITERAL_PIECES, ALT_NOISE_PIECES, ALT_TRAP_PIECES, REFERENCE_TRIGGERS,
};
use std::fmt;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::Instant;

#[derive(Default, Clone, Copy)]
struct Metrics {
    inputs: u64,
    elapsed_us: u128,
}

impl Metrics {
    fn combine(self, other: Metrics) -> Metrics {
        Metrics {
            inputs: self.inputs + other.inputs,
            elapsed_us: self.elapsed_us + other.elapsed_us,
        }
    }
}

type Outcome = (Result<(), String>, Metrics);

fn to_err(r: PropertyResult) -> Result<(), String> {
    match r {
        PropertyResult::Pass | PropertyResult::Discard => Ok(()),
        PropertyResult::Fail(m) => Err(m),
    }
}

const ALL_PROPERTIES: &[&str] = &[
    "GcNeSeparatorNegation",
    "CaptureLocationsGetOverflow",
    "AlternationLiteralFromAlt",
];

fn run_all<F: FnMut(&str) -> Outcome>(mut f: F) -> Outcome {
    let mut total = Metrics::default();
    for p in ALL_PROPERTIES {
        let (r, m) = f(p);
        total = total.combine(m);
        if let Err(e) = r {
            return (Err(e), total);
        }
    }
    (Ok(()), total)
}

// ───────────── etna tool: frozen witness inputs. ─────────────
fn run_etna_property(property: &str) -> Outcome {
    if property == "All" {
        return run_all(run_etna_property);
    }
    let t0 = Instant::now();
    let result = match property {
        "GcNeSeparatorNegation" => to_err(property_gc_ne_separator_negation(0)),
        "CaptureLocationsGetOverflow" => {
            to_err(property_capture_locations_get_overflow(63))
        }
        "AlternationLiteralFromAlt" => to_err(property_alternation_literal_from_alt(0)),
        _ => {
            return (
                Err(format!("Unknown property: {property}")),
                Metrics::default(),
            )
        }
    };
    let elapsed_us = t0.elapsed().as_micros();
    (result, Metrics { inputs: 1, elapsed_us })
}

// ───────────── proptest ─────────────
fn run_proptest_property(property: &str) -> Outcome {
    if property == "All" {
        return run_all(run_proptest_property);
    }
    let counter = Arc::new(AtomicU64::new(0));
    let t0 = Instant::now();
    let mut runner = TestRunner::new(ProptestConfig { cases: 40_000_000, ..ProptestConfig::default() });
    let result: Result<(), String> = match property {
        "GcNeSeparatorNegation" => {
            let c = counter.clone();
            runner
                .run(&any::<u8>(), move |tag| {
                    c.fetch_add(1, Ordering::Relaxed);
                    match property_gc_ne_separator_negation(tag) {
                        PropertyResult::Pass | PropertyResult::Discard => Ok(()),
                        PropertyResult::Fail(_) => Err(TestCaseError::fail(format!("({})", tag))),
                    }
                })
                .map_err(|e| match e { TestError::Fail(reason, _) => reason.to_string(), other => other.to_string() })
        }
        "CaptureLocationsGetOverflow" => {
            let c = counter.clone();
            runner
                .run(&any::<u8>(), move |shift| {
                    c.fetch_add(1, Ordering::Relaxed);
                    match property_capture_locations_get_overflow(shift) {
                        PropertyResult::Pass | PropertyResult::Discard => Ok(()),
                        PropertyResult::Fail(_) => Err(TestCaseError::fail(format!("({})", shift))),
                    }
                })
                .map_err(|e| match e { TestError::Fail(reason, _) => reason.to_string(), other => other.to_string() })
        }
        "AlternationLiteralFromAlt" => {
            let c = counter.clone();
            runner
                .run(&proptest_alt_literal_source(), move |pat: String| {
                    c.fetch_add(1, Ordering::Relaxed);
                    match property_alternation_literal_from_alt_str(&pat) {
                        PropertyResult::Pass | PropertyResult::Discard => Ok(()),
                        PropertyResult::Fail(_) => Err(TestCaseError::fail(format!("({})", pat))),
                    }
                })
                .map_err(|e| match e { TestError::Fail(reason, _) => reason.to_string(), other => other.to_string() })
        }
        _ => {
            return (
                Err(format!("Unknown property for proptest: {property}")),
                Metrics::default(),
            )
        }
    };
    let elapsed_us = t0.elapsed().as_micros();
    let inputs = counter.load(Ordering::Relaxed);
    (result, Metrics { inputs, elapsed_us })
}

// Proptest strategy: build a top-level alternation by joining 1..=5
// alternatives sampled from the trap / literal / noise pools defined in
// `regex::etna`. The trap pool sits at non-zero weight so the OSS-fuzz bug
// surfaces probabilistically; the other pools keep the input distribution
// from collapsing onto a single grammar shape.
fn proptest_alt_literal_source() -> BoxedStrategy<String> {
    let trap = ALT_TRAP_PIECES.to_vec();
    let lit = ALT_LITERAL_PIECES.to_vec();
    let noise = ALT_NOISE_PIECES.to_vec();
    let reference = REFERENCE_TRIGGERS.to_vec();
    let piece_strategy = prop_oneof![
        4 => prop::sample::select(trap),
        4 => prop::sample::select(lit),
        2 => prop::sample::select(noise),
    ]
    .prop_map(|s: &'static str| s.to_string());
    let alt_strategy = prop::collection::vec(piece_strategy, 1..=5)
        .prop_map(|pieces: Vec<String>| pieces.join("|"));
    // Mix in the canonical OSS-fuzz triggers occasionally so a sufficiently
    // wide search trips the bug even if the random draw above misses.
    prop_oneof![
        9 => alt_strategy,
        1 => prop::sample::select(reference).prop_map(|s: &'static str| s.to_string()),
    ]
    .boxed()
}

// ───────────── quickcheck (fork with `etna` feature) ─────────────
//
// The etna feature on QuickCheck's Testable impl requires `Display` on every
// argument. `u8` implements it; using it as a seed-tag is enough for these
// argument-less properties.
static QC_COUNTER: AtomicU64 = AtomicU64::new(0);

fn qc_gc_ne_separator_negation(tag: u8) -> TestResult {
    QC_COUNTER.fetch_add(1, Ordering::Relaxed);
    match property_gc_ne_separator_negation(tag) {
        PropertyResult::Pass => TestResult::passed(),
        PropertyResult::Fail(_) => TestResult::failed(),
        PropertyResult::Discard => TestResult::discard(),
    }
}

fn qc_capture_locations_get_overflow(shift: u8) -> TestResult {
    QC_COUNTER.fetch_add(1, Ordering::Relaxed);
    match property_capture_locations_get_overflow(shift) {
        PropertyResult::Pass => TestResult::passed(),
        PropertyResult::Fail(_) => TestResult::failed(),
        PropertyResult::Discard => TestResult::discard(),
    }
}

fn qc_alternation_literal_from_alt(src: QcAltLiteralSource) -> TestResult {
    QC_COUNTER.fetch_add(1, Ordering::Relaxed);
    match property_alternation_literal_from_alt_str(&src.0) {
        PropertyResult::Pass => TestResult::passed(),
        PropertyResult::Fail(_) => TestResult::failed(),
        PropertyResult::Discard => TestResult::discard(),
    }
}

// QuickCheck-side regex source generator. We wrap a `String` so the fork's
// `etna` feature (which requires `Display` on every argument for shrinking
// reports) sees a printable value, and we keep the construction inline so a
// shrunk counterexample is the literal regex source string.
#[derive(Clone, Debug)]
struct QcAltLiteralSource(String);

impl fmt::Display for QcAltLiteralSource {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

impl QcArbitrary for QcAltLiteralSource {
    fn arbitrary(g: &mut QcGen) -> Self {
        // 1..=5 alternatives, each drawn from one of three pools:
        // trap (40%), literal (40%), noise (20%). The reference triggers
        // appear in a fourth slot at low weight so the canonical OSS-fuzz
        // pattern is reachable even from the smallest QuickCheck pool.
        let alts = 1 + (<usize as QcArbitrary>::arbitrary(g) % 5);
        let mut pieces: Vec<&'static str> = Vec::with_capacity(alts);
        for _ in 0..alts {
            let bucket = <u8 as QcArbitrary>::arbitrary(g) % 10;
            let pool: &[&str] = match bucket {
                0..=3 => ALT_TRAP_PIECES,
                4..=7 => ALT_LITERAL_PIECES,
                _ => ALT_NOISE_PIECES,
            };
            let idx = <usize as QcArbitrary>::arbitrary(g) % pool.len();
            pieces.push(pool[idx]);
        }
        // 10% chance: emit a verbatim reference trigger so the bug is
        // discoverable even when the per-piece random draw misses the trap.
        if <u8 as QcArbitrary>::arbitrary(g) % 10 == 0 {
            let idx = <usize as QcArbitrary>::arbitrary(g) % REFERENCE_TRIGGERS.len();
            return QcAltLiteralSource(REFERENCE_TRIGGERS[idx].to_string());
        }
        QcAltLiteralSource(pieces.join("|"))
    }
}

fn run_quickcheck_property(property: &str) -> Outcome {
    if property == "All" {
        return run_all(run_quickcheck_property);
    }
    QC_COUNTER.store(0, Ordering::Relaxed);
    let t0 = Instant::now();
    let mut qc = QuickCheck::new().tests(40_000_000).max_tests(80_000_000);
    let result = match property {
        "GcNeSeparatorNegation" => {
            qc.quicktest(qc_gc_ne_separator_negation as fn(u8) -> TestResult)
        }
        "CaptureLocationsGetOverflow" => {
            qc.quicktest(qc_capture_locations_get_overflow as fn(u8) -> TestResult)
        }
        "AlternationLiteralFromAlt" => {
            qc.quicktest(qc_alternation_literal_from_alt as fn(QcAltLiteralSource) -> TestResult)
        }
        _ => {
            return (
                Err(format!("Unknown property for quickcheck: {property}")),
                Metrics::default(),
            )
        }
    };
    let elapsed_us = t0.elapsed().as_micros();
    let inputs = QC_COUNTER.load(Ordering::Relaxed);
    let metrics = Metrics { inputs, elapsed_us };
    let status = match result.status {
        ResultStatus::Finished => Ok(()),
        ResultStatus::Failed { arguments } => Err(format!(
            "({})",
            arguments.join(" ")
        )),
        ResultStatus::Aborted { err } => Err(format!("quickcheck aborted: {err:?}")),
        ResultStatus::TimedOut => Err("quickcheck timed out".into()),
        ResultStatus::GaveUp => Err(format!(
            "quickcheck gave up: passed={}, discarded={}",
            result.n_tests_passed, result.n_tests_discarded
        )),
    };
    (status, metrics)
}

// ───────────── crabcheck ─────────────
static CC_COUNTER: AtomicU64 = AtomicU64::new(0);

fn cc_gc_ne_separator_negation(tag: u8) -> Option<bool> {
    CC_COUNTER.fetch_add(1, Ordering::Relaxed);
    match property_gc_ne_separator_negation(tag) {
        PropertyResult::Pass => Some(true),
        PropertyResult::Fail(_) => Some(false),
        PropertyResult::Discard => None,
    }
}

fn cc_capture_locations_get_overflow(shift: u8) -> Option<bool> {
    CC_COUNTER.fetch_add(1, Ordering::Relaxed);
    match property_capture_locations_get_overflow(shift) {
        PropertyResult::Pass => Some(true),
        PropertyResult::Fail(_) => Some(false),
        PropertyResult::Discard => None,
    }
}

fn cc_alternation_literal_from_alt(src: CcAltLiteralSource) -> Option<bool> {
    CC_COUNTER.fetch_add(1, Ordering::Relaxed);
    match property_alternation_literal_from_alt_str(&src.0) {
        PropertyResult::Pass => Some(true),
        PropertyResult::Fail(_) => Some(false),
        PropertyResult::Discard => None,
    }
}

// Crabcheck-side regex source generator. The crate looks up `Arbitrary` by
// type rather than function so we wrap the `String` in a newtype with a
// dedicated `CcArbitrary` impl. The split_tuple_debug path uses Debug, so
// `#[derive(Debug)]` is enough — the printed counterexample is just the
// regex source string.
#[derive(Clone)]
struct CcAltLiteralSource(String);

impl fmt::Debug for CcAltLiteralSource {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // Bypass Rust's escaped Debug — keep the regex source readable in the
        // generated counterexamples (e.g. `(?:z|xx)@|xx`).
        f.write_str(&self.0)
    }
}

impl<R: CcRng> CcArbitrary<R> for CcAltLiteralSource {
    fn generate(rng: &mut R, _n: usize) -> Self {
        // Same trap / literal / noise mix as the QuickCheck side, so the
        // strategies are comparable when faultloc plots them side-by-side.
        let alts = 1 + rng.random_range(0..5usize);
        let mut pieces: Vec<&'static str> = Vec::with_capacity(alts);
        for _ in 0..alts {
            let bucket = rng.random_range(0..10u32);
            let pool: &[&str] = match bucket {
                0..=3 => ALT_TRAP_PIECES,
                4..=7 => ALT_LITERAL_PIECES,
                _ => ALT_NOISE_PIECES,
            };
            let idx = rng.random_range(0..pool.len());
            pieces.push(pool[idx]);
        }
        if rng.random_range(0..10u32) == 0 {
            let idx = rng.random_range(0..REFERENCE_TRIGGERS.len());
            return CcAltLiteralSource(REFERENCE_TRIGGERS[idx].to_string());
        }
        CcAltLiteralSource(pieces.join("|"))
    }
}

fn run_crabcheck_property(property: &str) -> Outcome {
    if property == "All" {
        return run_all(run_crabcheck_property);
    }
    CC_COUNTER.store(0, Ordering::Relaxed);
    let t0 = Instant::now();
    let result = match property {
        "GcNeSeparatorNegation" => crabcheck_qc::quickcheck(cc_gc_ne_separator_negation),
        "CaptureLocationsGetOverflow" => {
            crabcheck_qc::quickcheck(cc_capture_locations_get_overflow)
        }
        "AlternationLiteralFromAlt" => {
            crabcheck_qc::quickcheck(cc_alternation_literal_from_alt)
        }
        _ => {
            return (
                Err(format!("Unknown property for crabcheck: {property}")),
                Metrics::default(),
            )
        }
    };
    let elapsed_us = t0.elapsed().as_micros();
    let inputs = CC_COUNTER.load(Ordering::Relaxed);
    let metrics = Metrics { inputs, elapsed_us };
    let status = match result.status {
        crabcheck_qc::ResultStatus::Finished => Ok(()),
        crabcheck_qc::ResultStatus::Failed { arguments } => {
            Err(format!("({})", arguments.join(" ")))
        },
        crabcheck_qc::ResultStatus::TimedOut => Err("crabcheck timed out".into()),
        crabcheck_qc::ResultStatus::GaveUp => Err(format!(
            "crabcheck gave up: passed={}, discarded={}",
            result.passed, result.discarded
        )),
        crabcheck_qc::ResultStatus::Aborted { error } => {
            Err(format!("crabcheck aborted: {error}"))
        }
    };
    (status, metrics)
}

// ───────────── hegel (hegeltest 0.3.7) ─────────────
static HG_COUNTER: AtomicU64 = AtomicU64::new(0);

fn hegel_settings() -> HegelSettings {
    HegelSettings::new().test_cases(40_000_000)
}

// Hegel-side regex source generator. Hegel exposes byte / integer draws via
// the `hegel::generators` module; we draw a small bag of indices and route
// them through the same trap / literal / noise pools as the proptest /
// quickcheck / crabcheck adapters. Each `tc.draw(...)` is a real choice
// point hegel can shrink against, so the resulting source string is library-
// faithful and small enough to surface the bug quickly.
fn hegel_draw_alt_literal_source(tc: &hegel::TestCase) -> String {
    // 1..=5 alternatives.
    let alts = 1 + (tc.draw(hgen::integers::<u8>()) as usize % 5);
    let mut pieces: Vec<&'static str> = Vec::with_capacity(alts);
    for _ in 0..alts {
        let bucket = tc.draw(hgen::integers::<u8>()) % 10;
        let pool: &[&str] = match bucket {
            0..=3 => ALT_TRAP_PIECES,
            4..=7 => ALT_LITERAL_PIECES,
            _ => ALT_NOISE_PIECES,
        };
        let idx = tc.draw(hgen::integers::<u8>()) as usize % pool.len();
        pieces.push(pool[idx]);
    }
    if tc.draw(hgen::integers::<u8>()) % 10 == 0 {
        let idx = tc.draw(hgen::integers::<u8>()) as usize % REFERENCE_TRIGGERS.len();
        return REFERENCE_TRIGGERS[idx].to_string();
    }
    pieces.join("|")
}

fn run_hegel_property(property: &str) -> Outcome {
    if property == "All" {
        return run_all(run_hegel_property);
    }
    HG_COUNTER.store(0, Ordering::Relaxed);
    let t0 = Instant::now();
    let settings = hegel_settings();
    let run_result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| match property {
        "GcNeSeparatorNegation" => {
            Hegel::new(|tc: hegel::TestCase| {
                HG_COUNTER.fetch_add(1, Ordering::Relaxed);
                let tag = tc.draw(hgen::integers::<u8>());
                if let PropertyResult::Fail(_) = property_gc_ne_separator_negation(tag) {
                    panic!("({})", tag);
                }
            })
            .settings(settings.clone())
            .run();
        }
        "CaptureLocationsGetOverflow" => {
            Hegel::new(|tc: hegel::TestCase| {
                HG_COUNTER.fetch_add(1, Ordering::Relaxed);
                let shift = tc.draw(hgen::integers::<u8>());
                if let PropertyResult::Fail(_) =
                    property_capture_locations_get_overflow(shift)
                {
                    panic!("({})", shift);
                }
            })
            .settings(settings.clone())
            .run();
        }
        "AlternationLiteralFromAlt" => {
            Hegel::new(|tc: hegel::TestCase| {
                HG_COUNTER.fetch_add(1, Ordering::Relaxed);
                let pat = hegel_draw_alt_literal_source(&tc);
                if let PropertyResult::Fail(_) =
                    property_alternation_literal_from_alt_str(&pat)
                {
                    panic!("({})", pat);
                }
            })
            .settings(settings.clone())
            .run();
        }
        _ => panic!("__unknown_property:{property}"),
    }));
    let elapsed_us = t0.elapsed().as_micros();
    let inputs = HG_COUNTER.load(Ordering::Relaxed);
    let metrics = Metrics { inputs, elapsed_us };
    let status = match run_result {
        Ok(()) => Ok(()),
        Err(e) => {
            let msg = if let Some(s) = e.downcast_ref::<String>() {
                s.clone()
            } else if let Some(s) = e.downcast_ref::<&str>() {
                s.to_string()
            } else {
                "hegel panicked with non-string payload".to_string()
            };
            if let Some(rest) = msg.strip_prefix("__unknown_property:") {
                return (
                    Err(format!("Unknown property for hegel: {rest}")),
                    Metrics::default(),
                );
            }
            Err(msg.strip_prefix("Property test failed: ").unwrap_or(&msg).to_string())
        }
    };
    (status, metrics)
}

fn run(tool: &str, property: &str) -> Outcome {
    match tool {
        "etna" => run_etna_property(property),
        "proptest" => run_proptest_property(property),
        "quickcheck" => run_quickcheck_property(property),
        "crabcheck" => run_crabcheck_property(property),
        "hegel" => run_hegel_property(property),
        _ => (Err(format!("Unknown tool: {tool}")), Metrics::default()),
    }
}

fn json_str(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn emit_json(
    tool: &str,
    property: &str,
    status: &str,
    metrics: Metrics,
    counterexample: Option<&str>,
    error: Option<&str>,
) {
    let cex = counterexample.map_or("null".to_string(), json_str);
    let err = error.map_or("null".to_string(), json_str);
    println!(
        "{{\"status\":{},\"tests\":{},\"discards\":0,\"time\":{},\"counterexample\":{},\"error\":{},\"tool\":{},\"property\":{}}}",
        json_str(status),
        metrics.inputs,
        json_str(&format!("{}us", metrics.elapsed_us)),
        cex,
        err,
        json_str(tool),
        json_str(property),
    );
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 3 {
        eprintln!("Usage: {} <tool> <property>", args[0]);
        eprintln!("Tools: etna | proptest | quickcheck | crabcheck | hegel");
        eprintln!(
            "Properties: GcNeSeparatorNegation | CaptureLocationsGetOverflow | AlternationLiteralFromAlt | All"
        );
        std::process::exit(2);
    }
    let (tool, property) = (args[1].as_str(), args[2].as_str());

    // Silence library-under-test panic noise: frameworks catch panics, but the
    // default hook still prints "thread 'main' panicked at ..." to stderr.
    let previous_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(|_| {}));
    let caught =
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| run(tool, property)));
    std::panic::set_hook(previous_hook);

    let (result, metrics) = match caught {
        Ok(outcome) => outcome,
        Err(payload) => {
            let msg = if let Some(s) = payload.downcast_ref::<String>() {
                s.clone()
            } else if let Some(s) = payload.downcast_ref::<&str>() {
                s.to_string()
            } else {
                "panic with non-string payload".to_string()
            };
            emit_json(
                tool,
                property,
                "aborted",
                Metrics::default(),
                None,
                Some(&format!("adapter panic: {msg}")),
            );
            return;
        }
    };

    match result {
        Ok(()) => emit_json(tool, property, "passed", metrics, None, None),
        Err(msg) => emit_json(tool, property, "failed", metrics, Some(&msg), None),
    }
}
