include!("protection_authority_tcp.rs");
#[path = "support/protection_known31.rs"]
mod known31;

#[test]
#[ignore = "actual fd72 legal held31 through native TCP without granting or using it"]
fn actual_fd72_protection_known31_tcp() {
    run_authority_tcp(known31::source(), "dnf100_protection_known31_rust_", (6, 0));
    println!("\nNATIVE_PROTECTION_KNOWN31_TCP_PASS cases=6 source-frames=true held31=1");
}
