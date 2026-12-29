include!("protection_authority.rs");
#[path = "support/protection_known31.rs"]
mod known31;

#[test]
#[ignore = "actual fd72 held31 protection, rejections and no-op persistence; isolated MySQL"]
fn actual_fd72_protection_known31_sql() {
    run_authority_sql(
        known31::source(),
        "dnf100_protection_known31_rust_",
        (2, 1, 0),
    );
    println!("\nNATIVE_PROTECTION_KNOWN31_SQL_PASS cases=6 saves=2 denied=1 noop=3");
}
