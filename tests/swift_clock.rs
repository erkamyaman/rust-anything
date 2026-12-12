//! Swift's media clock and the Foundation spellings of the clock and random ids (#2203). A
//! function that returns one of them reads the clock or randomness, so `reason` must keep it in
//! the original. This sits in `tests/` rather than in `src/lang/effects.rs`'s unit tests so that
//! the regression gate can run it against a base commit without the rule it checks.

use rust_anything::lang::{Lang, effects::reason};

#[test]
fn swift_media_clock_and_foundation_ids_are_clock_and_random() {
    for (signature, body) in [
        ("public func f() -> Double", "return CACurrentMediaTime()"),
        (
            "public func f() -> Double",
            "return NSDate().timeIntervalSince1970",
        ),
        ("public func f() -> String", "return NSUUID().uuidString"),
        (
            "public func f() -> Double",
            "return Date().timeIntervalSince1970",
        ),
    ] {
        let code = format!("{signature} {{\n    {body}\n}}");
        assert!(reason(Lang::Swift, &[], &code).is_some(), "{body}");
    }
}
