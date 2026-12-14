/// The names in svvoice's `[dependencies]` section.
fn dependency_names() -> Vec<&'static str> {
    let manifest = include_str!("../Cargo.toml");
    manifest
        .split_once("[dependencies]")
        .expect("svvoice manifest must have a dependencies section")
        .1
        .split("\n[")
        .next()
        .expect("dependencies section must be readable")
        .lines()
        .filter_map(|line| line.split_once('='))
        .map(|(name, _)| name.trim().split('.').next().unwrap_or_default())
        .collect()
}

#[test]
fn svvoice_manifest_has_no_product_or_transport_dependencies() {
    let dependencies = dependency_names();

    for forbidden in [
        "svapi",
        "svtypes",
        "svid",
        "axum",
        "diesel",
        "sqlx",
        "tokio-postgres",
        "postgres",
    ] {
        assert!(
            !dependencies.contains(&forbidden),
            "svvoice must remain product-agnostic; forbidden dependency '{forbidden}' was found"
        );
    }
}

/// svvoice runs in the browser, so it never depends on a Tokio runtime:
/// tokio-util (for `CancellationToken`) is its one Tokio crate.
/// `scripts/svvoice-tokio-free.sh` checks the resolved features in CI.
#[test]
fn svvoice_manifest_stays_tokio_free() {
    for name in dependency_names() {
        assert!(
            name == "tokio-util" || !name.starts_with("tokio"),
            "svvoice must remain Tokio-free; dependency '{name}' was found"
        );
    }
}
