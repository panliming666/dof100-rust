use dof100_content_reference::anton_raid_dungeon_names::dungeon_name;

#[test]
fn every_source_raid_dungeon_name_is_preserved() {
    let expected = [
        Some("黑雾之源"),
        Some("黑雾之源"),
        Some("震颤的大地 A战区"),
        Some("擎天之柱 A战区"),
        Some("震颤的大地 B战区"),
        Some("擎天之柱 B战区"),
        Some("舰炮防御战"),
        None,
        Some("能量阻截战"),
        Some("黑色火山"),
        Some("安徒恩的心脏"),
        Some("第一孵化中心"),
        Some("第二孵化中心"),
        Some("第三孵化中心"),
        Some("第四孵化中心"),
    ];
    assert_eq!(expected.iter().flatten().count(), 14);
    for (dungeon, name) in (210..=224).zip(expected) {
        assert_eq!(dungeon_name(dungeon), name);
    }
    assert_eq!(dungeon_name(210), dungeon_name(211));
}

#[test]
fn unknown_dungeons_and_ordinary_hunt_ids_have_no_raid_name() {
    for dungeon in [i32::MIN, -1, 0, 209, 217, 225, 5054, 5055, i32::MAX] {
        assert_eq!(dungeon_name(dungeon), None);
    }
}
