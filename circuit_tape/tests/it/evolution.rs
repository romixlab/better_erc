//! The record types against the snapshot of their version in `api_snapshots/`: a change needs a new version of the
//! crate, and only appends. `WW_API_SAVE=1 cargo nextest run -p circuit_tape evolution` saves the snapshot.

#[test]
fn records_only_grow() {
    wire_weaver_evolution::Check::new(env!("CARGO_MANIFEST_DIR"))
        .require_current(true)
        .assert();
}

/// A release raises the version of the workspace. This crate must not take it, and a version set here by hand needs
/// the snapshot of its types.
#[test]
fn the_version_is_that_of_the_newest_snapshot() {
    let manifest = include_str!("../../Cargo.toml");
    let own = format!("\nversion = \"{}\"\n", env!("CARGO_PKG_VERSION"));
    assert!(
        manifest.contains(&own),
        "circuit_tape has a version of its own, not `version.workspace`"
    );
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/api_snapshots");
    let versions = std::fs::read_dir(dir).unwrap().filter_map(|f| {
        let name = f.unwrap().file_name().into_string().unwrap();
        let version = name.strip_prefix("circuit_tape_")?.strip_suffix(".ron")?;
        let parts = version.split('_').map(|p| p.parse::<u32>().unwrap());
        Some(parts.collect::<Vec<_>>())
    });
    let newest = versions.max().unwrap();
    let newest: Vec<String> = newest.iter().map(u32::to_string).collect();
    assert_eq!(newest.join("."), env!("CARGO_PKG_VERSION"));
}
