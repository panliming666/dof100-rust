//! Static CN100 fun_test2.dgn (LostLand) map descriptions.
//! Original LostLandCN.Pvf.cs (2b5ad43f) and LostLandCN.cs (ca3f9fbf).
//! No live dungeon, door operation, warp, movement, combat or settlement.

pub const LOST_LAND_SOURCE_DUNGEON: u32 = 4000;
pub const LOST_LAND_SOURCE_START: u32 = 11200;
pub const LOST_LAND_SOURCE_DOCTOR: u32 = 11250;
pub const LOST_LAND_SOURCE_TOWERS: [u32; 3] = [11247, 11248, 11249];

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct LostLandSourceCoordinate {
    pub x: u8,
    pub y: u8,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct LostLandSourceCell {
    pub map: u32,
    pub coordinate: LostLandSourceCoordinate,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct LostLandSourceWarp {
    pub from: LostLandSourceCoordinate,
    pub to: LostLandSourceCoordinate,
}

const fn coordinate(x: u8, y: u8) -> LostLandSourceCoordinate {
    LostLandSourceCoordinate { x, y }
}

const fn cell(map: u32, x: u8, y: u8) -> LostLandSourceCell {
    LostLandSourceCell {
        map,
        coordinate: coordinate(x, y),
    }
}

const fn warp(x: u8, y: u8, to_x: u8, to_y: u8) -> LostLandSourceWarp {
    LostLandSourceWarp {
        from: coordinate(x, y),
        to: coordinate(to_x, to_y),
    }
}

/// Source placement order, including all three tower alternatives at (7,0).
pub static LOST_LAND_SOURCE_CELLS: [LostLandSourceCell; 88] = [
    cell(11230, 0, 0),
    cell(11229, 1, 0),
    cell(11224, 2, 0),
    cell(11223, 3, 0),
    cell(11222, 4, 0),
    cell(11247, 7, 0),
    cell(11248, 7, 0),
    cell(11249, 7, 0),
    cell(11231, 0, 1),
    cell(11232, 1, 1),
    cell(11225, 2, 1),
    cell(11228, 3, 1),
    cell(11221, 4, 1),
    cell(38000, 6, 1),
    cell(38001, 7, 1),
    cell(38004, 8, 1),
    cell(38003, 9, 1),
    cell(11250, 0, 2),
    cell(38062, 1, 2),
    cell(11226, 2, 2),
    cell(11227, 3, 2),
    cell(11220, 4, 2),
    cell(38005, 5, 2),
    cell(38006, 6, 2),
    cell(38015, 7, 2),
    cell(38008, 8, 2),
    cell(38009, 9, 2),
    cell(38050, 1, 3),
    cell(38051, 2, 3),
    cell(38052, 3, 3),
    cell(38053, 4, 3),
    cell(38010, 6, 3),
    cell(38011, 7, 3),
    cell(38012, 8, 3),
    cell(38054, 1, 4),
    cell(38055, 2, 4),
    cell(38056, 3, 4),
    cell(38057, 4, 4),
    cell(38013, 5, 4),
    cell(38014, 6, 4),
    cell(38007, 7, 4),
    cell(38016, 8, 4),
    cell(38017, 9, 4),
    cell(38058, 1, 5),
    cell(38059, 2, 5),
    cell(38060, 3, 5),
    cell(38061, 4, 5),
    cell(38018, 5, 5),
    cell(38019, 6, 5),
    cell(38020, 7, 5),
    cell(38021, 8, 5),
    cell(11252, 0, 6),
    cell(11205, 1, 6),
    cell(38030, 2, 6),
    cell(38031, 3, 6),
    cell(38032, 4, 6),
    cell(38033, 5, 6),
    cell(38034, 6, 6),
    cell(11251, 8, 6),
    cell(11200, 9, 6),
    cell(11207, 0, 7),
    cell(11206, 1, 7),
    cell(38035, 2, 7),
    cell(38036, 3, 7),
    cell(38037, 4, 7),
    cell(11204, 5, 7),
    cell(38039, 6, 7),
    cell(11203, 7, 7),
    cell(11202, 8, 7),
    cell(11212, 0, 8),
    cell(11213, 1, 8),
    cell(38040, 2, 8),
    cell(38041, 3, 8),
    cell(38042, 4, 8),
    cell(38043, 5, 8),
    cell(38044, 6, 8),
    cell(11219, 7, 8),
    cell(11218, 8, 8),
    cell(11217, 9, 8),
    cell(11209, 0, 9),
    cell(11211, 1, 9),
    cell(38045, 2, 9),
    cell(38046, 3, 9),
    cell(38048, 5, 9),
    cell(38047, 6, 9),
    cell(11214, 7, 9),
    cell(11215, 8, 9),
    cell(11216, 9, 9),
];

/// Directed source warp declarations in the original table.
/// The self-reference and cross-coordinate declarations are descriptive
/// even where current runtime conditions would reject a real transition.
pub const LOST_LAND_SOURCE_WARPS: [LostLandSourceWarp; 45] = [
    warp(3, 9, 2, 6),
    warp(5, 9, 2, 8),
    warp(8, 6, 1, 6),
    warp(8, 1, 9, 2),
    warp(9, 2, 9, 1),
    warp(0, 6, 8, 6),
    warp(1, 9, 9, 6),
    warp(8, 5, 9, 1),
    warp(2, 3, 1, 3),
    warp(2, 4, 1, 4),
    warp(2, 5, 1, 5),
    warp(3, 4, 1, 2),
    warp(1, 3, 2, 3),
    warp(1, 4, 2, 4),
    warp(1, 5, 2, 5),
    warp(1, 2, 3, 4),
    warp(8, 7, 0, 9),
    warp(0, 2, 1, 2),
    warp(1, 7, 8, 6),
    warp(1, 6, 8, 6),
    warp(0, 9, 8, 7),
    warp(2, 6, 3, 9),
    warp(2, 8, 5, 9),
    warp(9, 6, 9, 6),
    warp(7, 0, 7, 8),
    warp(7, 0, 2, 9),
    warp(7, 0, 6, 1),
    warp(7, 0, 1, 2),
    warp(7, 0, 1, 1),
    warp(7, 0, 6, 9),
    warp(7, 8, 7, 0),
    warp(2, 9, 7, 0),
    warp(6, 1, 7, 0),
    warp(1, 2, 7, 0),
    warp(1, 1, 7, 0),
    warp(6, 9, 7, 0),
    warp(9, 2, 8, 1),
    warp(9, 1, 9, 2),
    warp(8, 6, 0, 6),
    warp(9, 6, 1, 9),
    warp(1, 2, 0, 2),
    warp(8, 6, 1, 7),
    warp(9, 6, 7, 9),
    warp(7, 9, 9, 6),
    warp(6, 2, 7, 5),
];

const SOURCE_DOORS: [&[u8; 10]; 10] = [
    b"JFNNMAAIAI",
    b"DELPOAJFNE",
    b"IBDHOBHFOA",
    b"ABJNOABMKA",
    b"ABLPOBNHHE",
    b"ABDHHNGBEA",
    b"IIBNFHMAJE",
    b"BEBPFFPFGA",
    b"JMBHFFGBFM",
    b"CCBEABEBFG",
];

/// Raw source character, not an opened door or evidence a map exists.
/// Unoccupied coordinates also have entries in the original 10x10 table.
pub fn lost_land_source_door_symbol(x: u8, y: u8) -> Option<u8> {
    SOURCE_DOORS
        .get(usize::from(y))?
        .get(usize::from(x))
        .copied()
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct LostLandSourceLayout {
    tower: u32,
}

/// Static view of one of the three explicitly selected source tower variants.
/// The caller supplies a descriptive variant, not a live choice or admission.
pub const fn lost_land_source_layout(
    dungeon: u32,
    maze: u8,
    tower: u32,
) -> Option<LostLandSourceLayout> {
    if dungeon != LOST_LAND_SOURCE_DUNGEON || maze != 0 || !matches!(tower, 11247..=11249) {
        return None;
    }
    Some(LostLandSourceLayout { tower })
}

impl LostLandSourceLayout {
    pub const fn tower(self) -> u32 {
        self.tower
    }

    /// The original layout lists the start first, then stable source order,
    /// retaining just the designated one of three co-located tower rooms.
    pub fn cells(&self) -> impl Iterator<Item = LostLandSourceCell> + '_ {
        std::iter::once(cell(LOST_LAND_SOURCE_START, 9, 6)).chain(
            LOST_LAND_SOURCE_CELLS.iter().copied().filter(|cell| {
                cell.map != LOST_LAND_SOURCE_START
                    && (!LOST_LAND_SOURCE_TOWERS.contains(&cell.map) || cell.map == self.tower)
            }),
        )
    }

    pub fn source_cell(&self, map: u32) -> Option<LostLandSourceCell> {
        self.cells().find(|cell| cell.map == map)
    }

    pub fn source_cell_at(&self, point: LostLandSourceCoordinate) -> Option<LostLandSourceCell> {
        self.cells().find(|cell| cell.coordinate == point)
    }
}

/// Original CN100 Lost Land elapsed-time display; not run or phase state.
/// C# 246b876 LostLandCN.cs ca3f9fbf (duration and period) and
/// GameServer.LostLand.cs 71adac90 (integer remaining-minute display).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ObservedElapsedDisplay {
    pub source_period: u8,
    pub phase_label: &'static str,
    pub remaining_minutes: u8,
}

/// Pure display for a synthetic elapsed millisecond observation in the
/// source's valid 30-minute interval. Outside observations have no display;
/// this does not determine expiration, notifications or actual gameplay.
pub const fn observed_elapsed_display(elapsed_ms: i64) -> Option<ObservedElapsedDisplay> {
    const DURATION_MS: i64 = 30 * 60_000;
    const PERIOD_MS: i64 = 120_000;
    if elapsed_ms < 0 || elapsed_ms >= DURATION_MS {
        return None;
    }
    let period = (elapsed_ms / PERIOD_MS) as u8;
    Some(ObservedElapsedDisplay {
        source_period: period,
        phase_label: if period % 2 == 1 { "夜晚" } else { "白天" },
        // Ceiling(30 - elapsed_ms/60000) for this bounded interval.
        remaining_minutes: (30 - elapsed_ms / 60_000) as u8,
    })
}

/// Read-only display markers from the same already observed source run.
/// Absence is not the source's initial zero marker.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ObservedNoticeHistory {
    pub period: u8,
    pub warning: u8,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ObservedLandNotice {
    Period(ObservedElapsedDisplay),
    MinuteWarning(u8),
}

/// Prospective display comparison only: no clock, runtime, send or expiry
/// decision. Source order is period first, warning second, skipping None.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ObservedNoticeDelta {
    pub notices: [Option<ObservedLandNotice>; 2],
    pub observed_next: ObservedNoticeHistory,
}

/// Source fd72 LandClock display branch, after its independent run checks.
/// An absent or inconsistent same-run observation is not a display
/// candidate. Do not infer initial state, skipped warnings, or eligibility.
pub fn observed_notice_delta(
    elapsed_ms: i64,
    previous: Option<ObservedNoticeHistory>,
) -> Option<ObservedNoticeDelta> {
    let previous = previous?;
    let current = observed_elapsed_display(elapsed_ms)?;
    if previous.period > current.source_period
        || !matches!(previous.warning, 0 | 1 | 5)
        || (previous.warning != 0 && current.remaining_minutes > previous.warning)
    {
        return None;
    }
    let period_notice =
        (current.source_period != previous.period).then_some(ObservedLandNotice::Period(current));
    let minute_warning = matches!(current.remaining_minutes, 1 | 5)
        .then_some(current.remaining_minutes)
        .filter(|&minute| minute != previous.warning);
    Some(ObservedNoticeDelta {
        notices: [
            period_notice,
            minute_warning.map(ObservedLandNotice::MinuteWarning),
        ],
        observed_next: ObservedNoticeHistory {
            period: current.source_period,
            warning: minute_warning.unwrap_or(previous.warning),
        },
    })
}

/// Already observed published Lost Land time-result display. No player,
/// run or reward data and no authority to publish or claim anything.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ObservedTimedLandResult {
    pub observed_elapsed_ms: i64,
    pub reported_elapsed_ms: u32,
    pub member_count: u8,
    pub member_elapsed_ms: u32,
    pub rank_point: u8,
    pub ordinary_reward_displayed: bool,
}

/// Compare a known published time-result against the source display math.
/// `None` means no complete observation. `Some(false)` only describes
/// disagreement, never a decision to settle, exit, pay or recover.
pub fn compare_observed_timed_result(result: Option<ObservedTimedLandResult>) -> Option<bool> {
    let result = result?;
    if result.observed_elapsed_ms < 0 {
        return None;
    }
    const DURATION: u32 = 30 * 60_000;
    Some(
        result.observed_elapsed_ms >= i64::from(DURATION)
            && result.reported_elapsed_ms == DURATION
            && result.member_count == 1
            && result.member_elapsed_ms == DURATION
            && result.rank_point == 0
            && !result.ordinary_reward_displayed,
    )
}
