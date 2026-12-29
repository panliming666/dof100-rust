include!("protection_authority.rs");
#[path = "support/protection_avatar_cases.rs"]
mod avatar_cases;

#[test]
#[ignore = "actual fd72 eleven-avatar-kind-directory held items, closed capacity and wrong-tab persistence"]
fn actual_fd72_protection_avatar_cases_sql() {
    run_authority_sql(
        avatar_cases::source(),
        "dnf100_protection_avatars_rust_",
        (6, 5, 0),
    );
    println!(
        "\nNATIVE_PROTECTION_AVATAR_CASES_SQL_PASS cases=17 saves=6 denied=5 noop=6 directories=11"
    );
}
