# regex — Injected Bugs

Total mutations: 3

All variants are patch-based; apply the listed patch to a clean HEAD to reproduce the buggy build. Each `etna/<variant>` branch is a pre-applied snapshot.

## Bug Index

| # | Name | Variant | File | Injection | Fix Commit |
|---|------|---------|------|-----------|------------|
| 1 | `\p{name!=value}` ignores `!=` operator when lowering to HIR | `unicode_named_value_negation_c4865a0_1` | `patches/unicode_named_value_negation_c4865a0_1.patch` | patch | `c4865a0c8446a701e10b0fd987f19068f5dcc365` |
| 2 | `CaptureLocations::get(i)` wraps on `i * 2` overflow | `captures_get_group_overflow_ab76b86_1` | `patches/captures_get_group_overflow_ab76b86_1.patch` | patch | `ab76b863b4b7bb21608a61e5fee2fc968501791c` |
| 3 | `Properties::from_alt` recurses through `is_alternation_literal()` | `alternation_literal_from_alt_33898de_1` | `patches/alternation_literal_from_alt_33898de_1.patch` | patch | `33898de870fc584ce912651590d8715d1178e667` |

## Property Mapping

| Variant | Property | Witness(es) |
|---------|----------|-------------|
| `unicode_named_value_negation_c4865a0_1` | `property_gc_ne_separator_negation` | `witness_gc_ne_separator_negation_case_letters_vs_spaces` |
| `captures_get_group_overflow_ab76b86_1` | `property_capture_locations_get_overflow` | `witness_capture_locations_get_overflow_case_high_bit_index` |
| `alternation_literal_from_alt_33898de_1` | `property_alternation_literal_from_alt` | `witness_alternation_literal_from_alt_case_ossfuzz_58173` |

## Framework Coverage

| Property | etna | proptest | quickcheck | crabcheck | hegel |
|----------|:----:|:--------:|:----------:|:---------:|:-----:|
| `property_gc_ne_separator_negation` | ✓ | ✓ | ✓ | ✓ | ✓ |
| `property_capture_locations_get_overflow` | ✓ | ✓ | ✓ | ✓ | ✓ |
| `property_alternation_literal_from_alt` | ✓ | ✓ | ✓ | ✓ | ✓ |

## Bug Details

### 1. `\p{name!=value}` ignores `!=` operator when lowering to HIR

- **Variant**: `unicode_named_value_negation_c4865a0_1`
- **Location**: `patches/unicode_named_value_negation_c4865a0_1.patch` (applies to `regex-syntax/src/hir/translate.rs`)
- **Property**: `property_gc_ne_separator_negation`
- **Witness**: `witness_gc_ne_separator_negation_case_letters_vs_spaces`
- **Fix commit**: `c4865a0c8446a701e10b0fd987f19068f5dcc365` — `syntax: fix negation handling in HIR translation`
- **Invariant violated**: `\p{gc!=Separator}` must match every character whose General_Category is *not* `Separator` and must not match any character whose General_Category is `Separator`.
- **How the mutation triggers**: Replaces `ast_class.is_negated()` with the bare `ast_class.negated` field in `hir_ascii_unicode_class`. The bare field only tracks the `\P` vs `\p` sigil; it ignores the `!=` operator inside `\p{name!=value}`. With the mutation, `\p{gc!=Separator}` is lowered as its *non-negated* variant, so spaces match and letters do not — the inverse of the requested class.

### 2. `CaptureLocations::get(i)` wraps on `i * 2` overflow

- **Variant**: `captures_get_group_overflow_ab76b86_1`
- **Location**: `patches/captures_get_group_overflow_ab76b86_1.patch` (applies to `regex-automata/src/util/captures.rs`)
- **Property**: `property_capture_locations_get_overflow`
- **Witness**: `witness_capture_locations_get_overflow_case_high_bit_index`
- **Fix commit**: `ab76b863b4b7bb21608a61e5fee2fc968501791c` — `bug: fix CaptureLocations::get to handle invalid offsets`
- **Invariant violated**: For any `i >= locs.len()`, `CaptureLocations::get(i)` must return `None`. The doubling used internally to find `(start_slot, end_slot)` must not silently wrap for large `i`.
- **How the mutation triggers**: Reverts the `index.checked_mul(2)?` / `checked_add(1)?` guards to the plain `(index * 2, index * 2 + 1)` arithmetic. For `index = 1 << 63`, `index * 2` wraps to `0`, and the lookup hands back the span for capture group `0` (the whole-match slot) instead of `None`. Release builds mask the wrap silently; debug builds may panic.

### 3. `Properties::from_alt` recurses through `is_alternation_literal()`

- **Variant**: `alternation_literal_from_alt_33898de_1`
- **Location**: `patches/alternation_literal_from_alt_33898de_1.patch` (applies to `regex-syntax/src/hir/mod.rs`)
- **Property**: `property_alternation_literal_from_alt`
- **Witness**: `witness_alternation_literal_from_alt_case_ossfuzz_58173`
- **Fix commit**: `33898de870fc584ce912651590d8715d1178e667` — `syntax: fix bug in new alternation literal analysis`
- **Invariant violated**: `Hir::properties().is_alternation_literal()` must be `true` only when the top-level pattern is an alternation whose alternatives are each *single literals*. An alternative like `(?:z|xx)@` is a concatenation and is not a literal, so any alternation containing it must be flagged `false`.
- **How the mutation triggers**: In the `Properties::from_alt` fold, the mutation replaces `p.is_literal()` with `p.is_alternation_literal()` when ANDing the alternatives' flags. The child `(?:z|xx)@` is itself classified as alternation-literal (because its inner alternation is one), so the outer alternation `(?:z|xx)@|xx` inherits the flag even though it is not literal. The regression surfaces from OSS-Fuzz #58173, where a downstream literal optimizer trusted the flag and panicked.
