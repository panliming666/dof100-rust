include!("protection_authority_tcp.rs");
#[path = "support/protection_avatar_cases.rs"]
mod avatar_cases;

#[test]
#[ignore = "actual fd72 eleven-avatar-kind-directory protection through native TCP with original owner and capacity rules"]
fn actual_fd72_protection_avatar_cases_tcp() {
    run_authority_tcp(
        avatar_cases::source(),
        "dnf100_protection_avatars_rust_",
        (17, 0),
    );
    println!(
        "\nNATIVE_PROTECTION_AVATAR_CASES_TCP_PASS cases=17 source-frames=true directories=11"
    );
}
