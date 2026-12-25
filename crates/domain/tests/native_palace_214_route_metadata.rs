use dof100_domain::native_palace_214_route_metadata::{
    PALACE_214_SOURCE_DUNGEON, PALACE_214_SOURCE_KEYS, Palace214SourceRoom,
    palace_214_source_layout,
};
use std::collections::BTreeSet;

type SourceRoom = (u32, u8, u8);
type SourceRow = (u8, u32, u32, &'static [SourceRoom], &'static [&'static str]);

// Independent complete source layout rows, including the paired variants.
const EXPECTED: [SourceRow; 8] = [
    (
        0,
        100000561,
        100000573,
        &[
            (100000561, 1, 0),
            (100000560, 0, 0),
            (100000562, 2, 0),
            (100000563, 0, 1),
            (100000564, 1, 1),
            (100000565, 2, 1),
            (100000566, 0, 2),
            (100000567, 1, 2),
            (100000568, 2, 2),
            (100000569, 0, 3),
            (100000570, 1, 3),
            (100000571, 2, 3),
            (100000572, 0, 4),
            (100000573, 1, 4),
            (100000574, 2, 4),
        ],
        &["JJNNMM", "LLHHOO", "LLFFOO", "LLFFOO", "DDFFGG"],
    ),
    (
        0,
        100000561,
        100000652,
        &[
            (100000561, 1, 0),
            (100000560, 0, 0),
            (100000562, 2, 0),
            (100000563, 0, 1),
            (100000564, 1, 1),
            (100000565, 2, 1),
            (100000566, 0, 2),
            (100000567, 1, 2),
            (100000568, 2, 2),
            (100000569, 0, 3),
            (100000570, 1, 3),
            (100000571, 2, 3),
            (100000572, 0, 4),
            (100000652, 1, 4),
            (100000574, 2, 4),
        ],
        &["JJNNMM", "LLHHOO", "LLFFOO", "LLFFOO", "DDFFGG"],
    ),
    (
        1,
        100000598,
        100000586,
        &[
            (100000598, 1, 4),
            (100000575, 0, 0),
            (100000586, 1, 0),
            (100000587, 2, 0),
            (100000588, 0, 1),
            (100000589, 1, 1),
            (100000590, 2, 1),
            (100000591, 0, 2),
            (100000592, 1, 2),
            (100000593, 2, 2),
            (100000594, 0, 3),
            (100000595, 1, 3),
            (100000596, 2, 3),
            (100000597, 0, 4),
            (100000599, 2, 4),
        ],
        &["JJFFMM", "LLFFOO", "LLFFOO", "LLNNOO", "DDHHGG"],
    ),
    (
        1,
        100000598,
        100000653,
        &[
            (100000598, 1, 4),
            (100000575, 0, 0),
            (100000653, 1, 0),
            (100000587, 2, 0),
            (100000588, 0, 1),
            (100000589, 1, 1),
            (100000590, 2, 1),
            (100000591, 0, 2),
            (100000592, 1, 2),
            (100000593, 2, 2),
            (100000594, 0, 3),
            (100000595, 1, 3),
            (100000596, 2, 3),
            (100000597, 0, 4),
            (100000599, 2, 4),
        ],
        &["JJFFMM", "LLFFOO", "LLFFOO", "LLNNOO", "DDHHGG"],
    ),
    (
        2,
        100000607,
        100000610,
        &[
            (100000607, 0, 2),
            (100000600, 0, 0),
            (100000601, 1, 0),
            (100000602, 2, 0),
            (100000603, 3, 0),
            (100000604, 0, 1),
            (100000605, 1, 1),
            (100000606, 3, 1),
            (100000608, 1, 2),
            (100000609, 3, 2),
            (100000610, 4, 2),
        ],
        &["JJNNFFMMAA", "LLOOAAKKAA", "DDGGAADDEE"],
    ),
    (
        2,
        100000607,
        100000654,
        &[
            (100000607, 0, 2),
            (100000600, 0, 0),
            (100000601, 1, 0),
            (100000602, 2, 0),
            (100000603, 3, 0),
            (100000604, 0, 1),
            (100000605, 1, 1),
            (100000606, 3, 1),
            (100000608, 1, 2),
            (100000609, 3, 2),
            (100000654, 4, 2),
        ],
        &["JJNNFFMMAA", "LLOOAAKKAA", "DDGGAADDEE"],
    ),
    (
        3,
        100000614,
        100000611,
        &[
            (100000614, 4, 0),
            (100000611, 0, 0),
            (100000612, 1, 0),
            (100000613, 3, 0),
            (100000615, 1, 1),
            (100000616, 3, 1),
            (100000617, 4, 1),
            (100000618, 1, 2),
            (100000619, 2, 2),
            (100000620, 3, 2),
            (100000621, 4, 2),
        ],
        &["BBMMAAJJMM", "AAKKAALLOO", "AADDFFHHGG"],
    ),
    (
        3,
        100000614,
        100000655,
        &[
            (100000614, 4, 0),
            (100000655, 0, 0),
            (100000612, 1, 0),
            (100000613, 3, 0),
            (100000615, 1, 1),
            (100000616, 3, 1),
            (100000617, 4, 1),
            (100000618, 1, 2),
            (100000619, 2, 2),
            (100000620, 3, 2),
            (100000621, 4, 2),
        ],
        &["BBMMAAJJMM", "AAKKAALLOO", "AADDFFHHGG"],
    ),
];

#[test]
fn original_eight_exact_layouts_have_104_rows_and_56_distinct_map_ids() {
    assert_eq!(PALACE_214_SOURCE_DUNGEON, 100000214);
    assert_eq!(
        PALACE_214_SOURCE_KEYS,
        EXPECTED.map(|(maze, _, end, _, _)| (maze, end))
    );
    let mut maps = BTreeSet::new();
    let mut count = 0;
    for (maze, start, end, original, doors) in EXPECTED {
        let layout = palace_214_source_layout(100000214, maze, end).unwrap();
        assert_eq!(layout.maze(), maze);
        assert_eq!(layout.start(), start);
        assert_eq!(layout.end(), end);
        assert_eq!(layout.raw_door_rows(), doors);
        let rooms: Vec<_> = layout.rooms().collect();
        assert_eq!(rooms.len(), original.len());
        assert_eq!(rooms.first().unwrap().map, start);
        assert!(layout.source_room(end).is_some());
        let mut coords = BTreeSet::new();
        for (a, &(map, x, y)) in rooms.into_iter().zip(original) {
            let expected = Palace214SourceRoom {
                map,
                x,
                y,
                layer: false,
            };
            assert_eq!(a, expected);
            assert_eq!(layout.source_room(map), Some(expected));
            maps.insert(map);
            assert!(coords.insert((x, y)));
            count += 1;
        }
    }
    assert_eq!(count, 104);
    assert_eq!(maps.len(), 56);
}

#[test]
fn paired_terminal_maps_share_coordinates_but_not_map_identity() {
    for pair in EXPECTED.chunks_exact(2) {
        let (maze, _, left_end, _, _) = pair[0];
        let (_, _, right_end, _, _) = pair[1];
        let left = palace_214_source_layout(100000214, maze, left_end).unwrap();
        let right = palace_214_source_layout(100000214, maze, right_end).unwrap();
        assert_eq!(left.start(), right.start());
        assert_eq!(left.raw_door_rows(), right.raw_door_rows());
        assert_eq!(left.source_room(right_end), None);
        assert_eq!(right.source_room(left_end), None);
        let mut differing = 0;
        for (a, b) in left.rooms().zip(right.rooms()) {
            assert_eq!((a.x, a.y, a.layer), (b.x, b.y, b.layer));
            if a.map != b.map {
                differing += 1;
                assert_eq!((a.map, b.map), (left_end, right_end));
            }
        }
        assert_eq!(differing, 1);
    }
}

#[test]
fn unknown_dungeon_maze_and_wrong_terminal_pair_are_not_source_layouts() {
    for (maze, _, end, _, _) in EXPECTED {
        for dungeon in [0, 100000213, 100000215, u32::MAX] {
            assert!(palace_214_source_layout(dungeon, maze, end).is_none());
        }
        for other in 0..=u8::MAX {
            let actual = palace_214_source_layout(100000214, other, end);
            assert_eq!(actual.is_some(), other == maze);
        }
        for unknown in [0, 100000572, 100000651, 100000656, u32::MAX] {
            assert!(palace_214_source_layout(100000214, maze, unknown).is_none());
        }
    }
}
