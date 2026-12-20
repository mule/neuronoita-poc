//! Headless cellular simulation.
#![forbid(unsafe_code)]

#[test]
fn headless_smoke() {
    assert_eq!(env!("CARGO_PKG_NAME"), "sim");
}
