//! Deterministic witness tests for the `regex` ETNA variants.
//!
//! Each `witness_<name>_case_<tag>` passes on the base HEAD and fails under
//! the corresponding `etna/<variant>` branch. Witnesses call `property_<name>`
//! directly with frozen inputs — no proptest/quickcheck/RNG/clock machinery.

use regex::etna::{
    property_alternation_literal_compiles, property_capture_locations_get_overflow,
    property_gc_ne_separator_negation, PropertyResult,
};

fn expect_pass(r: PropertyResult, what: &str) {
    match r {
        PropertyResult::Pass => {}
        PropertyResult::Fail(m) => panic!("{what}: property failed: {m}"),
        PropertyResult::Discard => panic!("{what}: unexpected discard"),
    }
}

// Variant: unicode_named_value_negation_c4865a0_1
#[test]
fn witness_gc_ne_separator_negation_case_letters_vs_spaces() {
    expect_pass(
        property_gc_ne_separator_negation(0),
        "gc_ne_separator_negation / letters_vs_spaces",
    );
}

// Variant: captures_get_group_overflow_ab76b86_1
#[test]
fn witness_capture_locations_get_overflow_case_high_bit_index() {
    // shift=63 yields index = 1 << 63, whose doubling wraps to 0.
    expect_pass(
        property_capture_locations_get_overflow(63),
        "capture_locations_get_overflow / high_bit_index",
    );
}

// Variant: alternation_literal_from_alt_33898de_1
#[test]
fn witness_alternation_literal_compiles_case_ossfuzz_58173() {
    expect_pass(
        property_alternation_literal_compiles(0),
        "alternation_literal_compiles / ossfuzz_58173",
    );
}
