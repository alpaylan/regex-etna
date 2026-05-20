use crabcheck::profiling::quickcheck;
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

fn main() {
    let args = std::env::args().collect::<Vec<_>>();
    if args.len() < 3 {
        return;
    }
    let result = match (args[1].as_str(), args[2].as_str()) {
        ("crabcheck", "GcNeSeparatorNegation") => quickcheck(|tag: usize| {
            to_opt(property_gc_ne_separator_negation(tag as u8))
        }),
        ("crabcheck", "CaptureLocationsGetOverflow") => quickcheck(|shift: usize| {
            // Property discards shift < 32, and the `index * 2` overflow only
            // fires at the top of the usize range. The crabcheck log2-scaled
            // `usize` generator tops out around shift=14, so lift into 60..=63
            // where the overflow actually triggers on 64-bit systems.
            let shift = (60 + (shift % 4)) as u8;
            to_opt(property_capture_locations_get_overflow(shift))
        }),
        // Use a `usize` seed and derive a library-faithful regex source string
        // via `regex_source_from_seed`, which mixes trap shapes (e.g.
        // `(?:LIT|LIT)EXTRA`), single literals, and noise. Crabcheck's `Mutate`
        // impl for `usize` lets the search shrink against a real seed even
        // though the property accepts a string.
        ("crabcheck", "AlternationLiteralFromAlt") => quickcheck(|seed: usize| {
            let pat = regex_source_from_seed(seed as u64);
            to_opt(property_alternation_literal_from_alt_str(&pat))
        }),
        (a, b) => panic!("Unknown: {a} {b}"),
    };
    println!("Result: {:?}", result);
}
