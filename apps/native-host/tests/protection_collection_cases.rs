include!("protection_authority.rs");
#[path = "support/protection_collection_cases.rs"]
mod collection_cases;

#[test]
#[ignore = "actual fd72 quest-and-emblem-directory held items, closed capacity and wrong-tab persistence"]
fn actual_fd72_protection_collection_cases_sql() {
    run_authority_sql(
        collection_cases::source(),
        "dnf100_protection_collections_rust_",
        (6, 5, 0),
    );
    println!(
        "\nNATIVE_PROTECTION_COLLECTION_CASES_SQL_PASS cases=17 saves=6 denied=5 noop=6 directories=4"
    );
}
