//! Offline regression test for the workspace minimum supported Rust version.
//!
//! Issue #6: the workspace once declared Rust 1.85 while resolved dependencies
//! required 1.89. This test runs `cargo metadata` without network access and
//! checks the dependency graph and both README files.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde::Deserialize;

#[derive(Debug, Deserialize)]
struct Metadata {
    packages: Vec<Package>,
    workspace_members: Vec<String>,
}

#[derive(Debug, Deserialize)]
struct Package {
    id: String,
    name: String,
    rust_version: Option<String>,
}

#[test]
fn workspace_msrv_covers_dependencies_and_matches_readmes() {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let workspace_root = manifest_dir
        .parent()
        .and_then(Path::parent)
        .expect("workspace root is two levels above the crate");
    let metadata = load_metadata(workspace_root);
    let workspace_msrv = workspace_msrv(&metadata);
    let (required_msrv, required_by) = highest_dependency_msrv(&metadata);

    assert!(
        parse_version(&workspace_msrv) >= parse_version(&required_msrv),
        "workspace rust-version {workspace_msrv} is lower than {required_msrv}, required by {required_by}"
    );

    let (major, minor, patch) = parse_version(&workspace_msrv);
    let short = format!("Rust {major}.{minor}");
    let full = format!("Rust {major}.{minor}.{patch}");
    for readme in ["README.md", "README.pt-BR.md"] {
        let contents = std::fs::read_to_string(workspace_root.join(readme))
            .unwrap_or_else(|error| panic!("failed to read {readme}: {error}"));
        assert!(
            contents.contains(&short) || contents.contains(&full),
            "{readme} must state the workspace MSRV as {short} or {full}"
        );
    }
}

fn load_metadata(workspace_root: &Path) -> Metadata {
    let output = Command::new(env!("CARGO"))
        .args(["metadata", "--format-version", "1", "--offline", "--locked"])
        .current_dir(workspace_root)
        .output()
        .expect("cargo metadata should run");

    assert!(
        output.status.success(),
        "cargo metadata failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );

    serde_json::from_slice(&output.stdout).expect("cargo metadata should return JSON")
}

fn workspace_msrv(metadata: &Metadata) -> String {
    let mut versions = BTreeSet::new();

    for member in &metadata.workspace_members {
        let package = metadata
            .packages
            .iter()
            .find(|package| &package.id == member)
            .unwrap_or_else(|| panic!("workspace member {member} is missing from packages"));
        let version = package.rust_version.as_deref().unwrap_or_else(|| {
            panic!(
                "workspace member {} must declare rust-version",
                package.name
            )
        });
        versions.insert(version.to_string());
    }

    assert_eq!(
        versions.len(),
        1,
        "workspace members must agree on rust-version, got {versions:?}"
    );

    versions
        .into_iter()
        .next()
        .expect("workspace should have at least one member")
}

fn highest_dependency_msrv(metadata: &Metadata) -> (String, String) {
    metadata
        .packages
        .iter()
        .filter_map(|package| {
            package
                .rust_version
                .as_deref()
                .map(|version| (parse_version(version), version, package.name.as_str()))
        })
        .max_by_key(|(version, _, _)| *version)
        .map(|(_, version, name)| (version.to_string(), name.to_string()))
        .expect("dependency graph should declare at least one rust-version")
}

fn parse_version(version: &str) -> (u64, u64, u64) {
    let mut parts = version.split('.');
    (
        component(&mut parts, version),
        component(&mut parts, version),
        component(&mut parts, version),
    )
}

fn component(parts: &mut std::str::Split<'_, char>, version: &str) -> u64 {
    parts
        .next()
        .unwrap_or("0")
        .parse::<u64>()
        .unwrap_or_else(|_| panic!("invalid MSRV '{version}'"))
}
