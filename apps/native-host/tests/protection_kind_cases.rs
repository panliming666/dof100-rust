include!("protection_authority.rs");
#[path = "support/protection_kind_cases.rs"]
mod kind_cases;

#[test]
#[ignore = "actual fd72 six-special-kind-directory held items, closed capacity and wrong-tab persistence"]
fn actual_fd72_protection_kind_cases_sql() {
    run_authority_sql(
        kind_cases::source(),
        "dnf100_protection_kinds_rust_",
        (6, 5, 0),
    );
    println!(
        "\nNATIVE_PROTECTION_KIND_CASES_SQL_PASS cases=17 saves=6 denied=5 noop=6 directories=6"
    );
}
