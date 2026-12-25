use dof100_wire::TownArea36Request;

#[test]
fn actual_starter_disassembly_npc_area36_source_and_logged_coordinate_fields() {
    // Actual C# NativeJob9StarterDisassemblyOracle commit158f3aed,
    // fixture blob91dbd3a6, run51752406356/job159988107667: 83 assertions
    // PASS. Source builds the 10B target40/1 with current X/Y/dir.
    // Actual log shows 450/234/5 before and at the target, then N23
    // len13 / N24 len16 and successful C26 NPC11. These bytes come from
    // the source fixture and actual logged fields, not a raw hex capture.
    let body = [40, 0, 0, 0, 1, 194, 1, 234, 0, 5];
    let parsed = TownArea36Request::decode(&body).unwrap();
    assert_eq!((parsed.town(), parsed.area()), (40, 1));
    assert_eq!((parsed.x(), parsed.y()), (450, 234));
    assert_eq!(parsed.direction(), Some(5));
    assert!(parsed.uninterpreted_tail().is_empty());
    assert_eq!(parsed.encode(), body);
    // Existing parser only preserves location report syntax. It does
    // not establish a legal route, actually move the role, select an
    // NPC, prepare an ACK or authorize a disassembly.
}
