use dof100_domain::native_kurun_route_metadata::{
    KURUN_SOURCE_DUNGEONS, KurunRoom, kurun_source_layout,
};
use std::collections::BTreeSet;

type ExpectedRoom = (u32, u8, u8);

#[test]
fn exact_three_source_layouts_and_fourteen_native_rooms() {
    // Independent source coordinates and endpoints from the original KurunCN table.
    let expected: [(u32, u32, u32, &[ExpectedRoom]); 3] = [
        (
            3200,
            38115,
            38119,
            &[
                (38115, 0, 0),
                (38116, 1, 0),
                (38117, 2, 0),
                (38118, 3, 0),
                (38119, 4, 0),
            ],
        ),
        (
            3201,
            38120,
            38124,
            &[
                (38120, 0, 1),
                (38121, 1, 1),
                (38122, 1, 0),
                (38123, 1, 2),
                (38124, 2, 2),
            ],
        ),
        (
            3202,
            38125,
            38128,
            &[(38125, 0, 0), (38126, 1, 0), (38127, 2, 0), (38128, 3, 0)],
        ),
    ];
    assert_eq!(
        KURUN_SOURCE_DUNGEONS,
        expected.map(|(dungeon, _, _, _)| dungeon)
    );
    let mut rooms = BTreeSet::new();
    for (dungeon, start, end, original) in expected {
        let actual = kurun_source_layout(dungeon, 0).unwrap();
        assert_eq!((actual.dungeon, actual.maze), (dungeon, 0));
        assert_eq!((actual.start, actual.end), (start, end));
        assert_eq!(actual.rooms.len(), original.len());
        assert!(actual.room(start).is_some());
        assert!(actual.room(end).is_some());
        let mut coordinates = BTreeSet::new();
        for (&a, &(map, x, y)) in actual.rooms.iter().zip(original) {
            let e = KurunRoom {
                map,
                x,
                y,
                layer: false,
            };
            assert_eq!(a, e);
            assert_eq!(actual.room(map), Some(e));
            assert!(coordinates.insert((x, y)));
            assert!(rooms.insert(map));
        }
    }
    assert_eq!(rooms.len(), 14);
    assert_eq!(
        rooms.into_iter().collect::<Vec<_>>(),
        (38115..=38128).collect::<Vec<_>>()
    );
}

#[test]
fn exact_static_undirected_geometry_including_fork_north_room() {
    let expected: [(u32, &[(u32, u32)]); 3] = [
        (
            3200,
            &[
                (38115, 38116),
                (38116, 38117),
                (38117, 38118),
                (38118, 38119),
            ],
        ),
        (
            3201,
            &[
                (38120, 38121),
                (38121, 38122),
                (38121, 38123),
                (38123, 38124),
            ],
        ),
        (3202, &[(38125, 38126), (38126, 38127), (38127, 38128)]),
    ];
    for (dungeon, edges) in expected {
        let source = kurun_source_layout(dungeon, 0).unwrap();
        let mut count = 0;
        for a in 38114..=38129 {
            for b in 38114..=38129 {
                let adjacent = source.source_coordinates_adjacent(a, b);
                assert_eq!(adjacent, edges.contains(&(a, b)) || edges.contains(&(b, a)));
                count += usize::from(adjacent);
            }
        }
        assert_eq!(count, edges.len() * 2);
    }
    let fork = kurun_source_layout(3201, 0).unwrap();
    assert!(fork.source_coordinates_adjacent(38122, 38121));
    assert!(!fork.source_coordinates_adjacent(38121, 38124));
    assert!(!fork.source_coordinates_adjacent(38122, 38123));
}

#[test]
fn missing_dungeon_maze_and_cross_layout_rooms_are_not_in_source() {
    // Adjacent story entries 9617/9618 are distinct, not ordinary Kurun layouts.
    for dungeon in [0, 3199, 3203, 9617, 9618, u32::MAX] {
        assert!(kurun_source_layout(dungeon, 0).is_none());
    }
    for dungeon in KURUN_SOURCE_DUNGEONS {
        for maze in 1..=u8::MAX {
            assert!(kurun_source_layout(dungeon, maze).is_none());
        }
    }
    let a = kurun_source_layout(3200, 0).unwrap();
    assert!(a.room(38120).is_none());
    assert!(!a.source_coordinates_adjacent(38119, 38120));
}
