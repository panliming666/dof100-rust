include!("protection_authority_tcp.rs");
#[path = "support/protection_catalog_cases.rs"]
mod catalog_cases;

#[test]
#[ignore = "actual fd72 three-directory protection through native TCP with original owner and capacity rules"]
fn actual_fd72_protection_catalog_cases_tcp() {
    run_authority_tcp(
        catalog_cases::source(),
        "dnf100_protection_catalog_rust_",
        (17, 0),
    );
    println!(
        "\nNATIVE_PROTECTION_CATALOG_CASES_TCP_PASS cases=17 source-frames=true directories=3"
    );
}
