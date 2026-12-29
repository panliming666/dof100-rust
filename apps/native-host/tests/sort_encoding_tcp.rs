include!("sort_replay_tcp.rs");
#[path = "support/sort_encoding.rs"]
mod encoding;

#[test]
#[ignore = "fd72 actual main sort preserved alias physical state through native TCP"]
fn actual_fd72_sort_saved_state_encoding_tcp() {
    run_native_sort_tcp(encoding::source(), (1, 6), "dnf100_sort_encoding_rust_");
    println!("\nNATIVE_SORT_ENCODING_TCP_PASS cases=1 frames=6 raw=true");
}
