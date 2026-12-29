include!("protection_authority.rs");
#[path = "support/protection_catalog_cases.rs"]
mod catalog_cases;

#[test]
#[ignore = "actual fd72 three-directory held items, closed capacity and wrong-tab persistence"]
fn actual_fd72_protection_catalog_cases_sql() {
    run_authority_sql(
        catalog_cases::source(),
        "dnf100_protection_catalog_rust_",
        (6, 5, 0),
    );
    println!(
        "\nNATIVE_PROTECTION_CATALOG_CASES_SQL_PASS cases=17 saves=6 denied=5 noop=6 directories=3"
    );
}
