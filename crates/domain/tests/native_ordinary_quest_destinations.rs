use dof100_domain::{
    native_ordinary_quest_destinations::{destination, destinations},
    native_story_range::{self, StoryPosition},
};

// Source-derived metadata; not captures of client guidance or NPC placement.
#[test]
fn all_36_rows_preserve_exact_original_indices_and_rectangles() {
    let expected = [
        (3156, Some(2), Some(501), 38, 3, 445, 115, 400, 300),
        (3160, Some(2), None, 40, 3, 1034, 180, 100, 100),
        (3185, Some(358), Some(308), 40, 3, 55, 125, 100, 160),
        (3218, Some(149), Some(28), 39, 0, 932, 159, 800, 300),
        (3223, Some(308), Some(29), 39, 2, 388, 165, 300, 300),
        (3256, Some(304), Some(305), 42, 1, 299, 259, 100, 100),
        (3278, Some(304), Some(305), 42, 1, 346, 152, 300, 300),
        (3332, Some(358), Some(1251), 39, 3, 11, 175, 400, 150),
        (3673, Some(126), Some(0), 40, 2, 254, 218, 100, 145),
        (3677, Some(126), Some(2), 40, 2, 204, 215, 350, 145),
        (3845, Some(352), None, 22, 4, 33, 251, 200, 200),
        (3860, Some(353), Some(362), 22, 1, 1517, 187, 700, 300),
        (3977, Some(474), None, 30, 1, 1344, 231, 300, 300),
        (4828, Some(1147), Some(453), 30, 1, 1275, 230, 300, 300),
        (4829, Some(1147), Some(453), 30, 1, 1275, 230, 300, 300),
        (6015, Some(1338), Some(607), 54, 2, 38, 86, 1080, 280),
        (6022, Some(608), None, 54, 2, 38, 86, 1080, 280),
        (6028, Some(1341), Some(607), 54, 1, 1805, 467, 250, 250),
        (6039, Some(1341), None, 35, 2, 194, 44, 400, 300),
        (6043, Some(1357), Some(486), 35, 2, 12, 180, 1100, 250),
        (6349, Some(68), Some(100000092), 68, 1, 0, 0, 2000, 500),
        (6359, None, Some(150), 22, 2, 0, 0, 1000, 500),
        (6362, Some(57), Some(57), 6, 2, 0, 0, 850, 400),
        (
            8754,
            Some(400001172),
            Some(400001172),
            47,
            5,
            836,
            383,
            300,
            100,
        ),
        (
            8756,
            Some(400001173),
            Some(400001173),
            47,
            54,
            1603,
            404,
            300,
            100,
        ),
        (
            8757,
            Some(400001173),
            Some(400001173),
            47,
            13,
            973,
            348,
            300,
            100,
        ),
        (
            8759,
            Some(400001176),
            Some(400001174),
            47,
            15,
            1245,
            219,
            300,
            100,
        ),
        (
            8760,
            Some(400001173),
            Some(400001176),
            47,
            20,
            836,
            383,
            300,
            100,
        ),
        (
            8762,
            Some(400001172),
            Some(400001176),
            47,
            28,
            552,
            624,
            300,
            100,
        ),
        (
            8763,
            Some(400001175),
            Some(400001172),
            47,
            26,
            236,
            383,
            300,
            100,
        ),
        (
            8767,
            Some(400001172),
            Some(400001173),
            47,
            38,
            600,
            319,
            300,
            100,
        ),
        (
            8769,
            Some(400001209),
            Some(400001177),
            47,
            40,
            951,
            44,
            300,
            100,
        ),
        (
            8770,
            Some(400001173),
            Some(400001209),
            47,
            42,
            1070,
            255,
            300,
            100,
        ),
        (
            8772,
            Some(400001173),
            Some(400001209),
            47,
            50,
            1122,
            149,
            300,
            100,
        ),
        (
            8773,
            Some(400001172),
            Some(400001209),
            47,
            53,
            224,
            263,
            300,
            100,
        ),
        (
            12217,
            Some(100000534),
            Some(100000507),
            77,
            0,
            0,
            0,
            2000,
            2000,
        ),
    ];
    assert_eq!(destinations().len(), expected.len());
    for (actual, (quest, origin, completion, town, area, x, y, w, h)) in
        destinations().iter().zip(expected)
    {
        let r = actual.rectangle;
        assert_eq!(destination(quest), Some(*actual));
        assert_eq!(
            (actual.origin_npc, actual.completion_npc),
            (origin, completion)
        );
        assert_eq!(
            (r.quest, r.town, r.area, r.x, r.y, r.width, r.height),
            (quest, town, area, x, y, w, h)
        );
        let p = StoryPosition { town, area, x, y };
        assert!(r.contains(p));
        assert!(r.contains(StoryPosition {
            x: x + w - 1,
            y: y + h - 1,
            ..p
        }));
        for wrong in [
            StoryPosition { x: x - 1, ..p },
            StoryPosition { y: y - 1, ..p },
            StoryPosition { x: x + w, ..p },
            StoryPosition { y: y + h, ..p },
            StoryPosition {
                town: town + 1,
                ..p
            },
            StoryPosition {
                area: area + 1,
                ..p
            },
        ] {
            assert!(!r.contains(wrong));
        }
    }
}

#[test]
fn distinct_source_tables_and_full_width_npc_indices() {
    assert_eq!(destination(3673).unwrap().completion_npc, Some(0));
    assert_eq!(destination(6359).unwrap().origin_npc, None);
    assert_eq!(destination(3160).unwrap().completion_npc, None);
    assert_eq!(destination(8759).unwrap().origin_npc, Some(400001176));
    assert_eq!(destination(8759).unwrap().completion_npc, Some(400001174));
    assert_eq!(destination(8756).unwrap().rectangle.area, 54);
    assert!(native_story_range::destination(12112).is_some());
    assert!(destination(12112).is_none());
    assert_eq!(
        destination(12217).unwrap().rectangle,
        native_story_range::destination(12217).unwrap()
    );
    for unknown in [0, 3145, 3162, 7978, 65535] {
        assert_eq!(destination(unknown), None);
    }
}

#[test]
fn ordinary_npc_target_word_preserves_original_width_and_explicit_missing() {
    use dof100_domain::native_ordinary_quest_destinations::npc_quest_destination;
    // In the seek-and-meet row 3173 the first Data word is 10164787,
    // but the destination is the last word (29).
    for (quest, raw_npc) in [
        (62, 72),
        (3173, 29),
        (4873, 1),
        (6218, -1),
        (6306, 100000094),
        (6315, -1),
        (6380, -1),
        (9758, 500000173),
        (9759, 500000175),
    ] {
        assert_eq!(npc_quest_destination(quest), Some(raw_npc));
    }
    // Neo runtime-added rows are deliberately outside this original
    // source file subset. No fallback to a different quest table.
    for unknown in [0, 8891, 8892, 8893, 8759, u32::MAX] {
        assert_eq!(npc_quest_destination(unknown), None);
    }
    assert_eq!(destination(8759).unwrap().completion_npc, Some(400001174));
}
