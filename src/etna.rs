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
// ──────────────────────────────────────────────────────────────────────────

pub fn property_alternation_literal_from_alt(_tag: u8) -> PropertyResult {
    // Keep the exact pattern from the OSS-fuzz report.
    let pat = r"(?:z|xx)@|xx";
    let hir = match regex_syntax::Parser::new().parse(pat) {
        Ok(h) => h,
        Err(e) => {
            return PropertyResult::Fail(format!(
                "regex-syntax failed to parse {pat:?}: {e}"
            ))
        }
    };
    if hir.properties().is_alternation_literal() {
        return PropertyResult::Fail(format!(
            "is_alternation_literal() = true for {pat:?}, but \"(?:z|xx)@\" is not a literal"
        ));
    }
    // Sanity-check on a pattern that *is* an alternation of literals — both
    // fixed and buggy code agree here, so it guards against accidentally
    // inverting the property.
    let lit_pat = r"foo|bar|baz";
    let lit_hir = match regex_syntax::Parser::new().parse(lit_pat) {
        Ok(h) => h,
        Err(e) => {
            return PropertyResult::Fail(format!(
                "regex-syntax failed to parse {lit_pat:?}: {e}"
            ))
        }
    };
    if !lit_hir.properties().is_alternation_literal() {
        return PropertyResult::Fail(format!(
            "is_alternation_literal() = false for {lit_pat:?} (pure literal alternation)"
        ));
    }
    PropertyResult::Pass
}
