# regex — ETNA Tasks

Total tasks: 12

## Task Index

| Task | Variant | Framework | Property | Witness |
|------|---------|-----------|----------|---------|
| 001 | `alternation_literal_from_alt_33898de_1` | proptest | `AlternationLiteralFromAlt` | `witness_alternation_literal_from_alt_case_ossfuzz_58173` |
| 002 | `alternation_literal_from_alt_33898de_1` | quickcheck | `AlternationLiteralFromAlt` | `witness_alternation_literal_from_alt_case_ossfuzz_58173` |
| 003 | `alternation_literal_from_alt_33898de_1` | crabcheck | `AlternationLiteralFromAlt` | `witness_alternation_literal_from_alt_case_ossfuzz_58173` |
| 004 | `alternation_literal_from_alt_33898de_1` | hegel | `AlternationLiteralFromAlt` | `witness_alternation_literal_from_alt_case_ossfuzz_58173` |
| 005 | `captures_get_group_overflow_ab76b86_1` | proptest | `CaptureLocationsGetOverflow` | `witness_capture_locations_get_overflow_case_high_bit_index` |
| 006 | `captures_get_group_overflow_ab76b86_1` | quickcheck | `CaptureLocationsGetOverflow` | `witness_capture_locations_get_overflow_case_high_bit_index` |
| 007 | `captures_get_group_overflow_ab76b86_1` | crabcheck | `CaptureLocationsGetOverflow` | `witness_capture_locations_get_overflow_case_high_bit_index` |
| 008 | `captures_get_group_overflow_ab76b86_1` | hegel | `CaptureLocationsGetOverflow` | `witness_capture_locations_get_overflow_case_high_bit_index` |
| 009 | `unicode_named_value_negation_c4865a0_1` | proptest | `GcNeSeparatorNegation` | `witness_gc_ne_separator_negation_case_letters_vs_spaces` |
| 010 | `unicode_named_value_negation_c4865a0_1` | quickcheck | `GcNeSeparatorNegation` | `witness_gc_ne_separator_negation_case_letters_vs_spaces` |
| 011 | `unicode_named_value_negation_c4865a0_1` | crabcheck | `GcNeSeparatorNegation` | `witness_gc_ne_separator_negation_case_letters_vs_spaces` |
| 012 | `unicode_named_value_negation_c4865a0_1` | hegel | `GcNeSeparatorNegation` | `witness_gc_ne_separator_negation_case_letters_vs_spaces` |

## Witness Catalog

- `witness_alternation_literal_from_alt_case_ossfuzz_58173` — base passes, variant fails
- `witness_capture_locations_get_overflow_case_high_bit_index` — base passes, variant fails
- `witness_gc_ne_separator_negation_case_letters_vs_spaces` — base passes, variant fails
