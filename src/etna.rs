//! ETNA framework-neutral property functions for the `regex` workload.
//!
//! Each `property_<name>` is a pure function taking concrete, owned inputs and
//! returning `PropertyResult`. Framework adapters (proptest / quickcheck /
//! crabcheck / hegel) in `src/bin/etna.rs` and deterministic witness tests in
//! `tests/etna_witnesses.rs` both call these functions directly — there is no
//! re-implementation of the invariant inside any adapter.
//!
//! Gated on the `std` feature because the `regex` crate's public API itself
//! requires `std`.

#![allow(missing_docs)]

use alloc::format;
use alloc::string::String;

#[derive(Debug)]
pub enum PropertyResult {
    Pass,
    Fail(String),
    Discard,
}

// ──────────────────────────────────────────────────────────────────────────
// Property 1: `\p{gc!=Separator}` is properly negated.
//
// Regression for c4865a0 — the HIR translator consulted `ast_class.negated`
// (which only tracks `\p` vs `\P`) instead of `ast_class.is_negated()` (which
// also accounts for the `!=` operator in `\p{name!=value}`). With the bug,
// `\p{gc!=Separator}` compiles to the non-negated class, so it matches spaces
// and does *not* match letters — the opposite of what the pattern says.
// ──────────────────────────────────────────────────────────────────────────

const NON_SEPARATORS: &[char] = &['a', 'Z', '0', '!', '@', 'ß'];
const SEPARATORS: &[char] = &[' ', '\u{00A0}', '\u{2028}'];

pub fn property_gc_ne_separator_negation(_tag: u8) -> PropertyResult {
    let re = match crate::Regex::new(r"\p{gc!=Separator}") {
        Ok(re) => re,
        Err(e) => {
            return PropertyResult::Fail(format!("Regex::new failed: {e}"))
        }
    };
    for &c in NON_SEPARATORS {
        let mut buf = [0u8; 4];
        let s = c.encode_utf8(&mut buf);
        if !re.is_match(s) {
            return PropertyResult::Fail(format!(
                "expected {:?} (non-separator) to match \\p{{gc!=Separator}}",
                c
            ));
        }
    }
    for &c in SEPARATORS {
        let mut buf = [0u8; 4];
        let s = c.encode_utf8(&mut buf);
        if re.is_match(s) {
            return PropertyResult::Fail(format!(
                "expected {:?} (separator) to NOT match \\p{{gc!=Separator}}",
                c
            ));
        }
    }
    PropertyResult::Pass
}

// ──────────────────────────────────────────────────────────────────────────
// Property 2: `CaptureLocations::get` with an out-of-range index returns None,
// including indices large enough to overflow `i * 2`.
//
// Regression for ab76b86 — the old `(i*2, i*2+1)` computation wrapped on
// overflow instead of returning `None`, so `CaptureLocations::get(big)` could
// hand back a (wrong) match span belonging to a low-index slot.
// ──────────────────────────────────────────────────────────────────────────

pub fn property_capture_locations_get_overflow(shift: u8) -> PropertyResult {
    // `shift` ≥ 32 picks an index whose doubling overflows 64-bit usize.
    // With shift < 32, the resulting index is small enough that neither the
    // fixed nor buggy code would return None — discard it so the generator
    // doesn't waste cycles on uninteresting cases.
    if shift < 32 {
        return PropertyResult::Discard;
    }
    let bad_index: usize = 1usize << shift.min(63);

    let re = match crate::Regex::new(r"(a)(b)(c)") {
        Ok(re) => re,
        Err(e) => {
            return PropertyResult::Fail(format!("Regex::new failed: {e}"))
        }
    };
    let mut locs = re.capture_locations();
    let _ = re.captures_read(&mut locs, "abc");
    if locs.get(bad_index).is_some() {
        return PropertyResult::Fail(format!(
            "CaptureLocations::get({bad_index}) returned Some; expected None"
        ));
    }
    // Also exercise the canonical None path: one past the last valid group.
    let beyond = locs.len();
    if locs.get(beyond).is_some() {
        return PropertyResult::Fail(format!(
            "CaptureLocations::get({beyond}) returned Some past the last group"
        ));
    }
    PropertyResult::Pass
}

// ──────────────────────────────────────────────────────────────────────────
// Property 3: For any alternation that contains a non-literal alternative,
// `Hir::properties().is_alternation_literal()` returns false.
//
// Regression for 33898de — `Properties::from_alt` was comparing
// `p.is_alternation_literal()` instead of `p.is_literal()`. That makes the
// alternation-literal flag recursive and too permissive: a pattern like
// `(?:z|xx)@|xx` has a non-literal alternative `(?:z|xx)@` but still winds
// up flagged as an alternation-of-literals.
//
// The generator-facing entry point takes a regex source `&str`. Callers use
// `RegexSource::from_seed` (below) to produce library-faithful alternation
// inputs that probabilistically include the trap shape `(?:LIT|LIT)EXTRA`.
// The witness path passes the OSS-fuzz pattern directly.
// ──────────────────────────────────────────────────────────────────────────

use alloc::string::ToString;
use alloc::vec::Vec;

/// Reference patterns used in the OSS-fuzz report (always in the input pool
/// so the bug can be hit by any sufficiently wide search).
pub const REFERENCE_TRIGGERS: &[&str] = &[
    "(?:z|xx)@|xx",
    "(?:a|bb)c|d",
    "(?:foo|bar)x|baz",
];

/// Sanity baseline: alternations of pure literals MUST stay flagged true.
/// Single-char alternatives (e.g. `a|b|c`) parse as `Class(Char)` not
/// `Literal`, so we limit the sanity guard to multi-char literals where the
/// HIR builder consistently emits `Hir::Literal` for each branch.
const SANITY_PURE_LITERAL_ALTS: &[&str] = &["foo|bar|baz", "ab|cd|ef"];

/// Atomic "alternative" pieces used by the generator-side helpers below.
/// Each is a syntactically valid regex source string; some are pure literals
/// and some are concatenations of an alt-literal group with a literal (the
/// trap shape from OSS-fuzz #58173).
pub const ALT_LITERAL_PIECES: &[&str] = &[
    "xx", "yy", "zz", "abc", "foo", "bar", "baz", "qux", "Q", "0",
];

pub const ALT_TRAP_PIECES: &[&str] = &[
    "(?:z|xx)@",
    "(?:a|bb)c",
    "(?:foo|bar)x",
    "(?:p|qq)!",
    "(?:m|nn)#",
    "(?:hi|bye)~",
];

/// Optional "noise" pieces — non-literal AND not alternation-literal — that
/// keep the generator from collapsing onto the trap subgrammar. These are
/// distributed across alternatives to broaden the input space without
/// ever-triggering the buggy path on their own.
pub const ALT_NOISE_PIECES: &[&str] = &[
    "a+", "[abc]", "a{2,3}", ".", "\\d", "(?:foo)?",
];

/// Build a regex source string from a 64-bit seed. The shape is always a
/// top-level alternation of 1..=5 alternatives, each drawn from the trap,
/// literal, or noise pools. With seed=0 we always emit the canonical OSS-fuzz
/// pattern so witness-style frozen inputs stay reproducible.
pub fn regex_source_from_seed(seed: u64) -> String {
    if seed == 0 {
        return REFERENCE_TRIGGERS[0].to_string();
    }
    let mut s = seed;
    let mut next = || {
        // splitmix64 step — small, deterministic, adequate spread for a u64.
        s = s.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = s;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    };
    let alts = 1 + (next() % 5) as usize;
    let mut pieces: Vec<&'static str> = Vec::with_capacity(alts);
    for _ in 0..alts {
        let bucket = next() % 10;
        let pool: &[&str] = match bucket {
            0..=3 => ALT_TRAP_PIECES,    // 40% trap-shaped
            4..=7 => ALT_LITERAL_PIECES, // 40% literal
            _ => ALT_NOISE_PIECES,       // 20% noise
        };
        let idx = (next() as usize) % pool.len();
        pieces.push(pool[idx]);
    }
    pieces.join("|")
}

/// Number of distinct fixed reference patterns / sanity inputs the property
/// considers besides the generator-supplied `pat`.
pub fn property_alternation_literal_from_alt_str(pat: &str) -> PropertyResult {
    // Generator-supplied pattern: skip if regex-syntax can't parse it. A
    // discard keeps the framework from treating "garbage in" as a failure.
    let hir = match regex_syntax::Parser::new().parse(pat) {
        Ok(h) => h,
        Err(_) => return PropertyResult::Discard,
    };
    if !is_top_level_alt(&hir) {
        // Property only constrains alternations.
        return PropertyResult::Discard;
    }
    let alts = match hir.kind() {
        regex_syntax::hir::HirKind::Alternation(alts) => alts,
        _ => return PropertyResult::Discard,
    };
    let any_non_literal = alts.iter().any(|a| !a.properties().is_literal());
    if any_non_literal && hir.properties().is_alternation_literal() {
        return PropertyResult::Fail(format!(
            "is_alternation_literal() = true for {pat:?}, but at least one alternative is not a literal"
        ));
    }
    // Sanity guard: pure-literal alternation MUST keep the flag set.
    for lit_pat in SANITY_PURE_LITERAL_ALTS {
        let lit_hir = match regex_syntax::Parser::new().parse(lit_pat) {
            Ok(h) => h,
            Err(e) => {
                return PropertyResult::Fail(format!(
                    "regex-syntax failed to parse sanity {lit_pat:?}: {e}"
                ))
            }
        };
        if !lit_hir.properties().is_alternation_literal() {
            return PropertyResult::Fail(format!(
                "is_alternation_literal() = false for sanity {lit_pat:?}"
            ));
        }
    }
    PropertyResult::Pass
}

fn is_top_level_alt(h: &regex_syntax::hir::Hir) -> bool {
    matches!(h.kind(), regex_syntax::hir::HirKind::Alternation(_))
}

/// Backwards-compatible u8 entry point — kept so the witness path (and any
/// tag-based callers in src/bin/etna.rs / tests) reproduce the canonical
/// OSS-fuzz pattern. Different tags simply pick different reference triggers
/// from `REFERENCE_TRIGGERS` so deterministic callers can still hit the bug.
pub fn property_alternation_literal_from_alt(tag: u8) -> PropertyResult {
    let pat = REFERENCE_TRIGGERS[(tag as usize) % REFERENCE_TRIGGERS.len()];
    property_alternation_literal_from_alt_str(pat)
}
