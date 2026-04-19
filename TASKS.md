# regex — ETNA Tasks

Total tasks: 12

ETNA tasks are **mutation/property/witness triplets**. Each row below is one runnable task: the command executes the framework-specific adapter against the buggy variant branch and should report a counterexample.

Run against a variant by first checking out its branch (`git checkout etna/<variant>`) or applying its patch on a clean tree (`git apply patches/<variant>.patch`).

## Task Index

| Task | Variant | Framework | Property | Witness(es) | Command |
|------|---------|-----------|----------|-------------|---------|
| 001 | `unicode_named_value_negation_c4865a0_1` | proptest | `property_gc_ne_separator_negation` | `witness_gc_ne_separator_negation_case_letters_vs_spaces` | `cargo run --release --bin etna -- proptest GcNeSeparatorNegation` |
| 002 | `unicode_named_value_negation_c4865a0_1` | quickcheck | `property_gc_ne_separator_negation` | `witness_gc_ne_separator_negation_case_letters_vs_spaces` | `cargo run --release --bin etna -- quickcheck GcNeSeparatorNegation` |
| 003 | `unicode_named_value_negation_c4865a0_1` | crabcheck | `property_gc_ne_separator_negation` | `witness_gc_ne_separator_negation_case_letters_vs_spaces` | `cargo run --release --bin etna -- crabcheck GcNeSeparatorNegation` |
| 004 | `unicode_named_value_negation_c4865a0_1` | hegel | `property_gc_ne_separator_negation` | `witness_gc_ne_separator_negation_case_letters_vs_spaces` | `cargo run --release --bin etna -- hegel GcNeSeparatorNegation` |
| 005 | `captures_get_group_overflow_ab76b86_1` | proptest | `property_capture_locations_get_overflow` | `witness_capture_locations_get_overflow_case_high_bit_index` | `cargo run --release --bin etna -- proptest CaptureLocationsGetOverflow` |
| 006 | `captures_get_group_overflow_ab76b86_1` | quickcheck | `property_capture_locations_get_overflow` | `witness_capture_locations_get_overflow_case_high_bit_index` | `cargo run --release --bin etna -- quickcheck CaptureLocationsGetOverflow` |
| 007 | `captures_get_group_overflow_ab76b86_1` | crabcheck | `property_capture_locations_get_overflow` | `witness_capture_locations_get_overflow_case_high_bit_index` | `cargo run --release --bin etna -- crabcheck CaptureLocationsGetOverflow` |
| 008 | `captures_get_group_overflow_ab76b86_1` | hegel | `property_capture_locations_get_overflow` | `witness_capture_locations_get_overflow_case_high_bit_index` | `cargo run --release --bin etna -- hegel CaptureLocationsGetOverflow` |
| 009 | `alternation_literal_from_alt_33898de_1` | proptest | `property_alternation_literal_from_alt` | `witness_alternation_literal_from_alt_case_ossfuzz_58173` | `cargo run --release --bin etna -- proptest AlternationLiteralFromAlt` |
| 010 | `alternation_literal_from_alt_33898de_1` | quickcheck | `property_alternation_literal_from_alt` | `witness_alternation_literal_from_alt_case_ossfuzz_58173` | `cargo run --release --bin etna -- quickcheck AlternationLiteralFromAlt` |
| 011 | `alternation_literal_from_alt_33898de_1` | crabcheck | `property_alternation_literal_from_alt` | `witness_alternation_literal_from_alt_case_ossfuzz_58173` | `cargo run --release --bin etna -- crabcheck AlternationLiteralFromAlt` |
| 012 | `alternation_literal_from_alt_33898de_1` | hegel | `property_alternation_literal_from_alt` | `witness_alternation_literal_from_alt_case_ossfuzz_58173` | `cargo run --release --bin etna -- hegel AlternationLiteralFromAlt` |

## Witness catalog

Each witness is a deterministic concrete test in `tests/etna_witnesses.rs`. Base build: passes. Variant-active build: fails.

- `witness_gc_ne_separator_negation_case_letters_vs_spaces` — `property_gc_ne_separator_negation(0)` → `Pass`. Compiles `\p{gc!=Separator}` and asserts that `a`, `Z`, `0`, `!`, `@`, `ß` match while `' '`, `U+00A0`, `U+2028` do not. Under `unicode_named_value_negation_c4865a0_1` the class is lowered non-negated: letters fail to match and spaces match, so the assertion flips.
- `witness_capture_locations_get_overflow_case_high_bit_index` — `property_capture_locations_get_overflow(63)` → `Pass`. Builds the 3-group regex `(a)(b)(c)`, runs `captures_read` against `"abc"`, then calls `locs.get(1usize << 63)`. Under `captures_get_group_overflow_ab76b86_1` the naive `i * 2` overflows to `0` and `get` hands back the whole-match span instead of `None`.
- `witness_alternation_literal_from_alt_case_ossfuzz_58173` — `property_alternation_literal_from_alt(0)` → `Pass`. Parses `(?:z|xx)@|xx` with `regex_syntax::Parser` and asserts `hir.properties().is_alternation_literal() == false`. Under `alternation_literal_from_alt_33898de_1` the AND over alternatives uses `is_alternation_literal()` recursively, so the concatenation `(?:z|xx)@` inherits the literal flag from its inner alternation and the outer flag incorrectly becomes `true`.
