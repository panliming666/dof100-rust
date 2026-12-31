use dof100_domain::native_dark_courtyard_route_metadata::{
    DARK_COURTYARD_SOURCE_DUNGEONS, DARK_COURTYARD_SOURCE_VARIANTS, DarkCourtyardSourceTile,
    dark_courtyard_source_layout,
};
use std::collections::BTreeSet;

const EXPECTED: [[u32; 4]; 3] = [
    [400001632, 400001633, 400001634, 400001648],
    [400001632, 400001634, 400001635, 400001648],
    [400001632, 400001635, 400001633, 400001648],
];

#[test]
fn exact_five_original_dungeons_and_three_variants_preserve_all_source_geometry() {
    assert_eq!(
        DARK_COURTYARD_SOURCE_DUNGEONS,
        [400000897, 400000898, 400000899, 400000900, 400000901]
    );
    assert_eq!(DARK_COURTYARD_SOURCE_VARIANTS, [0, 1, 2]);
    let mut layout_count = 0;
    let mut all_maps = BTreeSet::new();
    for dungeon in [400000897, 400000898, 400000899, 400000900, 400000901] {
        for (variant, maps) in (0u8..3).zip(EXPECTED) {
            let layout = dark_courtyard_source_layout(dungeon, variant).unwrap();
            assert_eq!((layout.dungeon, layout.variant), (dungeon, variant));
            assert_eq!(layout.source_difficulty, 4);
            assert_eq!((layout.start, layout.end), (400001632, 400001648));
            for ((x, map), doors) in (0u8..4).zip(maps).zip([1, 5, 5, 4]) {
                let source = DarkCourtyardSourceTile {
                    map,
                    x,
                    y: 0,
                    raw_door_mask: doors,
                    source_terminal_marker: x == 3,
                };
                assert_eq!(layout.rooms[usize::from(x)], source);
                assert_eq!(layout.source_tile(map), Some(source));
                all_maps.insert(map);
            }
            layout_count += 1;
        }
    }
    assert_eq!(layout_count, 15);
    assert_eq!(all_maps.len(), 5);
}

#[test]
fn original_variant_order_and_coordinate_changes_are_not_inferred() {
    for dungeon in DARK_COURTYARD_SOURCE_DUNGEONS {
        for (variant, expected) in (0u8..3).zip(EXPECTED) {
            let layout = dark_courtyard_source_layout(dungeon, variant).unwrap();
            for map in 400001632..=400001649 {
                assert_eq!(layout.source_tile(map).is_some(), expected.contains(&map));
                if let Some(tile) = layout.source_tile(map) {
                    assert_eq!(expected[usize::from(tile.x)], map);
                }
            }
        }
    }
}

#[test]
fn adjacent_courtyard_groups_and_unknown_variants_are_not_extrapolated() {
    for dungeon in [0, 9650, 400000896, 400000902, 400000916, u32::MAX] {
        for variant in 0..=u8::MAX {
            assert!(dark_courtyard_source_layout(dungeon, variant).is_none());
        }
    }
    for dungeon in DARK_COURTYARD_SOURCE_DUNGEONS {
        for variant in 3..=u8::MAX {
            assert!(dark_courtyard_source_layout(dungeon, variant).is_none());
        }
    }
}

#[test]
fn dark_floor_view_uses_current_sequence_before_legacy_window() {
    use dof100_domain::native_dark_courtyard_route_metadata::{
        DarkObservedSequence as Seq, DarkObservedWindow as Window, ObservedDarkFloorHistory,
        observe_dark_next_floor as display,
    };
    // Synthetic source table arithmetic only, not actual dungeon progress.
    for (sequence, expected) in [
        (0, Some(1)),
        (19, Some(20)),
        (20, Some(1)),
        (-2, None),
        (21, None),
    ] {
        let observed = ObservedDarkFloorHistory {
            sequence: Seq::Current(sequence),
            legacy_window: Some(Window::Matching { completed: 7 }),
        };
        assert_eq!(display(Some(observed)), expected);
        assert_eq!(
            display(Some(ObservedDarkFloorHistory {
                legacy_window: None,
                ..observed
            })),
            expected
        );
    }
}

#[test]
fn dark_floor_legacy_fallback_requires_an_observed_window_comparison() {
    use dof100_domain::native_dark_courtyard_route_metadata::{
        DarkObservedSequence as Seq, DarkObservedWindow as Window, ObservedDarkFloorHistory,
        observe_dark_next_floor as display,
    };
    for sequence in [Seq::KnownMissing, Seq::Current(-1)] {
        for (legacy_window, expected) in [
            (Some(Window::Matching { completed: 0 }), Some(1)),
            (Some(Window::Matching { completed: 7 }), Some(8)),
            (Some(Window::Matching { completed: 19 }), Some(20)),
            (Some(Window::Matching { completed: 20 }), Some(1)),
            (Some(Window::NotMatching), Some(1)),
            (Some(Window::Matching { completed: -1 }), None),
            (Some(Window::Matching { completed: 21 }), None),
            (None, None),
        ] {
            assert_eq!(
                display(Some(ObservedDarkFloorHistory {
                    sequence,
                    legacy_window,
                })),
                expected
            );
        }
    }
    assert_eq!(display(None), None);
}

#[test]
fn already_observed_courtyard_result_has_exact_source_text_order() {
    use dof100_domain::native_dark_courtyard_route_metadata::{
        DarkCourtyardResultDisplay as View, ObservedDarkCourtyardResult as Seen,
        observe_dark_courtyard_result as display,
    };
    // Synthetic display flags only; no actual settlement or delivery.
    for (stage, victory, expected) in [
        (
            false,
            false,
            View::ContributionText("庭院第7层 · 已计入贡献，本周本层礼盒已寄过".into()),
        ),
        (
            true,
            false,
            View::MailFeedback("庭院第7层 · 阶段突破奖励礼盒 ×1 已寄到邮箱".into()),
        ),
        (
            false,
            true,
            View::MailFeedback("庭院第7层 · 黑色魔物阻截成功礼盒 ×1 已寄到邮箱".into()),
        ),
        (
            true,
            true,
            View::MailFeedback(
                "庭院第7层 · 阶段突破奖励礼盒 ×1、黑色魔物阻截成功礼盒 ×1 已寄到邮箱".into(),
            ),
        ),
    ] {
        assert_eq!(
            display(Some(Seen {
                floor: 7,
                stage_mailed: stage,
                victory_mailed: victory,
            })),
            Some(expected)
        );
    }
    for floor in [0, 21, 255] {
        assert_eq!(
            display(Some(Seen {
                floor,
                stage_mailed: false,
                victory_mailed: false,
            })),
            None
        );
    }
    assert!(display(None).is_none());
}
