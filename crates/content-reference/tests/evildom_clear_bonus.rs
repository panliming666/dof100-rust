use dof100_content_reference::evildom_clear_bonus::observed_clear_bonus_percent;

#[test]
fn source_clear_bonus_boundaries() {
    let cases = [(0, 0), (1, 15), (2, 30), (3, 30), (u32::MAX, 30)];
    for (observed_count, expected) in cases {
        assert_eq!(observed_clear_bonus_percent(observed_count), expected);
    }
}
