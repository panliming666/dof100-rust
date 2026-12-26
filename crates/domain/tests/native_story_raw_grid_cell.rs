use dof100_domain::native_story::raw_story_grid_cell;

#[test]
fn original_raw_grid_letters_and_source_row_examples() {
    let alphabet = ["ABCDEFGHIJKLMNOP"];
    for index in 0..=15 {
        assert_eq!(raw_story_grid_cell(Some(&alphabet), index, 0), Some(index));
    }
    let source_rows = ["BNMA", "ALOA"];
    for (y, expected) in [(0, [1, 13, 12, 0]), (1, [0, 11, 14, 0])] {
        for (x, value) in expected.into_iter().enumerate() {
            assert_eq!(
                raw_story_grid_cell(Some(&source_rows), x as u8, y),
                Some(value)
            );
        }
    }
    assert_eq!(source_rows, ["BNMA", "ALOA"]);
}

#[test]
fn original_known_ragged_or_out_of_range_and_unknown_are_distinct() {
    let ragged = ["P", "", "ABCDE"];
    for (x, y, value) in [
        (0, 0, 15),
        (1, 0, 0),
        (0, 1, 0),
        (4, 2, 4),
        (5, 2, 0),
        (0, 3, 0),
        (u8::MAX, u8::MAX, 0),
    ] {
        assert_eq!(raw_story_grid_cell(Some(&ragged), x, y), Some(value));
    }
    assert_eq!(raw_story_grid_cell(Some(&[]), 0, 0), Some(0));
    assert_eq!(raw_story_grid_cell(None, 0, 0), None);
    for invalid in ["Q", "@", "a", "1", " A", "地图"] {
        assert_eq!(raw_story_grid_cell(Some(&[invalid]), 0, 0), None);
        // A complete invalid grid is not accepted merely because its
        // offending cell isn't the queried coordinate.
        assert_eq!(raw_story_grid_cell(Some(&["A", invalid]), 0, 0), None);
        assert_eq!(raw_story_grid_cell(Some(&[invalid]), 9, 9), None);
    }
}
