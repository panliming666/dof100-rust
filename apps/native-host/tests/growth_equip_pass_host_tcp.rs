include!("growth_equip_ticket_tcp.rs");

#[test]
#[ignore = "original managed activation after C4, then real C44/C507 and the complete post-dispatch pass view"]
fn actual_fd72_slot_ticket_managed_pass_native_tcp() {
    let bytes =
        std::fs::read(std::env::var("CSHARP_GROWTH_EQUIP_PASS_HOST_JSON").unwrap()).unwrap();
    assert!(bytes.len() < 67_108_864);
    assert_eq!(
        format!("{:x}", Sha256::digest(&bytes)),
        std::env::var("CSHARP_GROWTH_EQUIP_PASS_HOST_SHA256").unwrap()
    );
    let source: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(
        source["SourceCommit"],
        "fd72e69992bcdf9cf46257469944832420df8a28"
    );
    assert_eq!(source["Host"], true);
    assert_eq!(source["PassFlow"], true);
    assert_eq!(source["Cases"].as_array().unwrap().len(), 2);
    run_equipment_ticket_tcp(source);
    println!(
        "\nNATIVE_FD72_GROWTH_EQUIP_PASS_HOST_TCP_PASS cases=2 saves=2 frames=25 repeats=2 managed-after-entry=true"
    );
}
