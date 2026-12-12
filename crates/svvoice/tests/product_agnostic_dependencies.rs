#[test]
fn svvoice_manifest_has_no_product_or_transport_dependencies() {
    let manifest = include_str!("../Cargo.toml");
    let dependencies = manifest
        .split_once("[dependencies]")
        .expect("svvoice manifest must have a dependencies section")
        .1
        .split("\n[")
        .next()
        .expect("dependencies section must be readable");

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
            !dependencies.lines().any(|line| {
                line.split_once('=')
                    .is_some_and(|(name, _)| name.trim() == forbidden)
            }),
            "svvoice must remain product-agnostic; forbidden dependency '{forbidden}' was found"
        );
    }
}
