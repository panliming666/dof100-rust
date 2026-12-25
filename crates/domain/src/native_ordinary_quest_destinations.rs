//! Read-only ordinary EpicQuests.Range metadata. The original quest NPC
//! indices are raw QST fields, not resolved NPC placement or navigation.
//! Source: epic-quests-meta.json f082f9c5 and past-quest-texts.json 831b9408.
use crate::native_story_range::StoryRectangle;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct OrdinaryQuestDestination {
    pub rectangle: StoryRectangle,
    /// Original [npc index], preserving id 0 distinctly from sentinel -1.
    pub origin_npc: Option<u32>,
    /// Original [complete npc index]; does not identify a map placement.
    pub completion_npc: Option<u32>,
}

const fn row(
    rectangle: StoryRectangle,
    origin_npc: Option<u32>,
    completion_npc: Option<u32>,
) -> OrdinaryQuestDestination {
    OrdinaryQuestDestination {
        rectangle,
        origin_npc,
        completion_npc,
    }
}

const fn rect(
    quest: u16,
    town: u16,
    area: u16,
    x: i32,
    y: i32,
    width: i32,
    height: i32,
) -> StoryRectangle {
    StoryRectangle {
        quest,
        town,
        area,
        x,
        y,
        width,
        height,
    }
}

const DESTINATIONS: &[OrdinaryQuestDestination] = &[
    row(rect(3156, 38, 3, 445, 115, 400, 300), Some(2), Some(501)),
    row(rect(3160, 40, 3, 1034, 180, 100, 100), Some(2), None),
    row(rect(3185, 40, 3, 55, 125, 100, 160), Some(358), Some(308)),
    row(rect(3218, 39, 0, 932, 159, 800, 300), Some(149), Some(28)),
    row(rect(3223, 39, 2, 388, 165, 300, 300), Some(308), Some(29)),
    row(rect(3256, 42, 1, 299, 259, 100, 100), Some(304), Some(305)),
    row(rect(3278, 42, 1, 346, 152, 300, 300), Some(304), Some(305)),
    row(rect(3332, 39, 3, 11, 175, 400, 150), Some(358), Some(1251)),
    row(rect(3673, 40, 2, 254, 218, 100, 145), Some(126), Some(0)),
    row(rect(3677, 40, 2, 204, 215, 350, 145), Some(126), Some(2)),
    row(rect(3845, 22, 4, 33, 251, 200, 200), Some(352), None),
    row(rect(3860, 22, 1, 1517, 187, 700, 300), Some(353), Some(362)),
    row(rect(3977, 30, 1, 1344, 231, 300, 300), Some(474), None),
    row(
        rect(4828, 30, 1, 1275, 230, 300, 300),
        Some(1147),
        Some(453),
    ),
    row(
        rect(4829, 30, 1, 1275, 230, 300, 300),
        Some(1147),
        Some(453),
    ),
    row(rect(6015, 54, 2, 38, 86, 1080, 280), Some(1338), Some(607)),
    row(rect(6022, 54, 2, 38, 86, 1080, 280), Some(608), None),
    row(
        rect(6028, 54, 1, 1805, 467, 250, 250),
        Some(1341),
        Some(607),
    ),
    row(rect(6039, 35, 2, 194, 44, 400, 300), Some(1341), None),
    row(rect(6043, 35, 2, 12, 180, 1100, 250), Some(1357), Some(486)),
    row(
        rect(6349, 68, 1, 0, 0, 2000, 500),
        Some(68),
        Some(100000092),
    ),
    row(rect(6359, 22, 2, 0, 0, 1000, 500), None, Some(150)),
    row(rect(6362, 6, 2, 0, 0, 850, 400), Some(57), Some(57)),
    row(
        rect(8754, 47, 5, 836, 383, 300, 100),
        Some(400001172),
        Some(400001172),
    ),
    row(
        rect(8756, 47, 54, 1603, 404, 300, 100),
        Some(400001173),
        Some(400001173),
    ),
    row(
        rect(8757, 47, 13, 973, 348, 300, 100),
        Some(400001173),
        Some(400001173),
    ),
    row(
        rect(8759, 47, 15, 1245, 219, 300, 100),
        Some(400001176),
        Some(400001174),
    ),
    row(
        rect(8760, 47, 20, 836, 383, 300, 100),
        Some(400001173),
        Some(400001176),
    ),
    row(
        rect(8762, 47, 28, 552, 624, 300, 100),
        Some(400001172),
        Some(400001176),
    ),
    row(
        rect(8763, 47, 26, 236, 383, 300, 100),
        Some(400001175),
        Some(400001172),
    ),
    row(
        rect(8767, 47, 38, 600, 319, 300, 100),
        Some(400001172),
        Some(400001173),
    ),
    row(
        rect(8769, 47, 40, 951, 44, 300, 100),
        Some(400001209),
        Some(400001177),
    ),
    row(
        rect(8770, 47, 42, 1070, 255, 300, 100),
        Some(400001173),
        Some(400001209),
    ),
    row(
        rect(8772, 47, 50, 1122, 149, 300, 100),
        Some(400001173),
        Some(400001209),
    ),
    row(
        rect(8773, 47, 53, 224, 263, 300, 100),
        Some(400001172),
        Some(400001209),
    ),
    row(
        rect(12217, 77, 0, 0, 0, 2000, 2000),
        Some(100000534),
        Some(100000507),
    ),
];

/// Source order, no fallback from ExileRange or other quest types.
pub fn destinations() -> &'static [OrdinaryQuestDestination] {
    DESTINATIONS
}

pub fn destination(quest: u16) -> Option<OrdinaryQuestDestination> {
    DESTINATIONS
        .iter()
        .find(|r| r.rectangle.quest == quest)
        .copied()
}
