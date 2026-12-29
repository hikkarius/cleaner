#![cfg(windows)]
//! Asking the real DISM, which needs administrator rights: without them the test is skipped, unless
//! `CLEANER_REQUIRE_ELEVATED` is set, as in CI. It only looks; nothing is cleaned.

use cleaner_core::elevation::is_elevated;
use cleaner_core::leftovers::look;

#[test]
fn dism_says_how_much_the_component_store_holds() {
    if !is_elevated() {
        assert!(
            std::env::var_os("CLEANER_REQUIRE_ELEVATED").is_none(),
            "CLEANER_REQUIRE_ELEVATED is set, but this process has no administrator rights"
        );
        eprintln!("skipped: DISM needs administrator rights");
        return;
    }
    let store = look().expect("DISM answers");
    eprintln!("component store: {store:?}");
    assert!(store.bytes > 1 << 30, "Windows itself takes gigabytes");
    assert!(store.old_bytes < store.bytes);
}
