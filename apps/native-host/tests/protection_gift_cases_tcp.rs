include!("protection_authority_tcp.rs");
#[path = "support/protection_gift_cases.rs"]
mod gift_cases;

#[test]
#[ignore = "actual fd72 complete gift-directory protection through native TCP with original owner and capacity rules"]
fn actual_fd72_protection_gift_cases_tcp() {
    run_authority_tcp(
        gift_cases::source(),
        "dnf100_protection_gifts_rust_",
        (17, 0),
    );
    println!("\nNATIVE_PROTECTION_GIFT_CASES_TCP_PASS cases=17 source-frames=true directories=1");
}
