//! Static CN100 Dark Dimension courtyard source layouts: dungeons 400000897..901.
//! Original DarkDimensionCN.Pvf.cs (ef1dcd73) explicitly lists every pair.
//! No route draw, actual door/entry/movement, combat, or settlement.

pub const DARK_COURTYARD_SOURCE_DUNGEONS: [u32; 5] =
    [400000897, 400000898, 400000899, 400000900, 400000901];
pub const DARK_COURTYARD_SOURCE_VARIANTS: [u8; 3] = [0, 1, 2];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct DarkCourtyardSourceTile {
    pub map: u32,
    pub x: u8,
    pub y: u8,
    /// Static source bit field; not an opened door or permission.
    pub raw_door_mask: u8,
    /// Original layout marker, not an enemy or completion observation.
    pub source_terminal_marker: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct DarkCourtyardSourceLayout {
    pub dungeon: u32,
    pub variant: u8,
    /// Original layout descriptor only, not an unlocked difficulty.
    pub source_difficulty: u8,
    pub start: u32,
    pub end: u32,
    pub rooms: [DarkCourtyardSourceTile; 4],
}

const fn tile(map: u32, x: u8, doors: u8, terminal: bool) -> DarkCourtyardSourceTile {
    DarkCourtyardSourceTile {
        map,
        x,
        y: 0,
        raw_door_mask: doors,
        source_terminal_marker: terminal,
    }
}

/// The five original DGN IDs each explicitly have these same three
/// variants. Later courtyard groups are not extrapolated from this one.
pub const fn dark_courtyard_source_layout(
    dungeon: u32,
    variant: u8,
) -> Option<DarkCourtyardSourceLayout> {
    if !matches!(dungeon, 400000897..=400000901) {
        return None;
    }
    let middle = match variant {
        0 => [400001633, 400001634],
        1 => [400001634, 400001635],
        2 => [400001635, 400001633],
        _ => return None,
    };
    Some(DarkCourtyardSourceLayout {
        dungeon,
        variant,
        source_difficulty: 4,
        start: 400001632,
        end: 400001648,
        rooms: [
            tile(400001632, 0, 1, false),
            tile(middle[0], 1, 5, false),
            tile(middle[1], 2, 5, false),
            tile(400001648, 3, 4, true),
        ],
    })
}

impl DarkCourtyardSourceLayout {
    pub fn source_tile(&self, map: u32) -> Option<DarkCourtyardSourceTile> {
        self.rooms.iter().copied().find(|tile| tile.map == map)
    }
}

/// History for the already observed current week and character. Missing
/// means known absent in that source read, not an unobserved history.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DarkObservedSequence {
    Current(i32),
    KnownMissing,
}

/// The source's legacy window comparison for the same week and character.
/// No character identity, account state, or permission is established here.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DarkObservedWindow {
    Matching { completed: i32 },
    NotMatching,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ObservedDarkFloorHistory {
    pub sequence: DarkObservedSequence,
    /// None means this comparison is not observed, not NotMatching.
    pub legacy_window: Option<DarkObservedWindow>,
}

/// Source fd72 GameServer.DarkWorld.cs DarkNextFloor display only.
/// Returns no candidate for unknown or invalid required observations.
/// This is neither a next-floor action nor an actual progress receipt.
pub fn observe_dark_next_floor(observed: Option<ObservedDarkFloorHistory>) -> Option<u8> {
    let observed = observed?;
    let cleared = match observed.sequence {
        DarkObservedSequence::Current(-1) | DarkObservedSequence::KnownMissing => {
            match observed.legacy_window? {
                DarkObservedWindow::Matching { completed } => completed,
                DarkObservedWindow::NotMatching => 0,
            }
        }
        DarkObservedSequence::Current(sequence) => sequence,
    };
    match cleared {
        0..=19 => Some((cleared + 1) as u8),
        20 => Some(1),
        _ => None,
    }
}

/// Source fd72 CharStore.DarkRewards.cs d78fb722e6277dc9faccb67ade8e4b9ea06459a8.
/// Both flags must describe an independently observed, already published
/// courtyard result; they do not establish delivery or entitlement.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ObservedDarkCourtyardResult {
    pub floor: u8,
    pub stage_mailed: bool,
    pub victory_mailed: bool,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum DarkCourtyardResultDisplay {
    MailFeedback(String),
    ContributionText(String),
}

/// Pure description of the observed source result, not publication, mail,
/// resource calculation, grant, receipt, permission or state creation.
pub fn observe_dark_courtyard_result(
    observed: Option<ObservedDarkCourtyardResult>,
) -> Option<DarkCourtyardResultDisplay> {
    let observed = observed?;
    if !(1..=20).contains(&observed.floor) {
        return None;
    }
    let boxes = match (observed.stage_mailed, observed.victory_mailed) {
        (false, false) => {
            return Some(DarkCourtyardResultDisplay::ContributionText(format!(
                "庭院第{}层 · 已计入贡献，本周本层礼盒已寄过",
                observed.floor
            )));
        }
        (true, false) => "阶段突破奖励礼盒 ×1",
        (false, true) => "黑色魔物阻截成功礼盒 ×1",
        (true, true) => "阶段突破奖励礼盒 ×1、黑色魔物阻截成功礼盒 ×1",
    };
    Some(DarkCourtyardResultDisplay::MailFeedback(format!(
        "庭院第{}层 · {boxes} 已寄到邮箱",
        observed.floor
    )))
}
