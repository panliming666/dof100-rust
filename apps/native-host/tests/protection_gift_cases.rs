include!("protection_authority.rs");
#[path = "support/protection_gift_cases.rs"]
mod gift_cases;

#[test]
#[ignore = "actual fd72 complete gift-directory held items, closed capacity and wrong-tab persistence"]
fn actual_fd72_protection_gift_cases_sql() {
    run_authority_sql(
        gift_cases::source(),
        "dnf100_protection_gifts_rust_",
        (6, 5, 0),
    );
    println!(
        "\nNATIVE_PROTECTION_GIFT_CASES_SQL_PASS cases=17 saves=6 denied=5 noop=6 directories=1"
    );
}
