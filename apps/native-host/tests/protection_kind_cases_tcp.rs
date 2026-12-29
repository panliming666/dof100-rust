include!("protection_authority_tcp.rs");
#[path = "support/protection_kind_cases.rs"]
mod kind_cases;

#[test]
#[ignore = "actual fd72 six-special-kind-directory protection through native TCP with original owner and capacity rules"]
fn actual_fd72_protection_kind_cases_tcp() {
    run_authority_tcp(
        kind_cases::source(),
        "dnf100_protection_kinds_rust_",
        (17, 0),
    );
    println!("\nNATIVE_PROTECTION_KIND_CASES_TCP_PASS cases=17 source-frames=true directories=6");
}
