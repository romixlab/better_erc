//! The record types against the snapshot of their version in `api_snapshots/`: a change needs a new version of the
//! crate, and only appends. `WW_API_SAVE=1 cargo nextest run -p circuit_tape evolution` saves the snapshot.

#[test]
fn records_only_grow() {
    wire_weaver_evolution::Check::new(env!("CARGO_MANIFEST_DIR"))
        .require_current(true)
        .assert();
}
