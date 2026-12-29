include!("protection_authority_tcp.rs");
#[path = "support/protection_collection_cases.rs"]
mod collection_cases;

#[test]
#[ignore = "actual fd72 quest-and-emblem-directory protection through native TCP with original owner and capacity rules"]
fn actual_fd72_protection_collection_cases_tcp() {
    run_authority_tcp(
        collection_cases::source(),
        "dnf100_protection_collections_rust_",
        (17, 0),
    );
    println!(
        "\nNATIVE_PROTECTION_COLLECTION_CASES_TCP_PASS cases=17 source-frames=true directories=4"
    );
}
