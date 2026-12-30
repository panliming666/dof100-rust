//! Read-only Pixel (601) side-mission display metadata and current-day view.
//!
//! Source fd72e699: `Activities03/SideMissions.Pvf.cs`, `SideLog.At/Value`
//! and `GameServer.PixelView03.cs` side-mission display. No activity admission,
//! event routing, state transition, reward or claim implementation.
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PixelMissionDefinition {
    pub daily: bool,
    pub id: u8,
    pub kind: &'static str,
    pub param: i32,
    pub goal: i32,
    /// Descriptive source reward metadata, not a grant or claim authorization.
    pub item: u32,
    pub count: i32,
    pub gold: i32,
}

macro_rules! objective {
    ($daily:literal, $id:literal, $kind:literal, $param:literal, $goal:literal, $item:literal, $count:literal, $gold:literal) => {
        PixelMissionDefinition {
            daily: $daily,
            id: $id,
            kind: $kind,
            param: $param,
            goal: $goal,
            item: $item,
            count: $count,
            gold: $gold,
        }
    };
}

/// Original ordering: daily ids 0..3 then total ids 0..17. The same numeric id
/// in the two groups addresses a different saved counter and claimed bit.
pub const PIXEL_SIDE_MISSIONS: [PixelMissionDefinition; 22] = [
    objective!(true, 0, "game connect", -1, 1, 490020712, 40, 500),
    objective!(true, 1, "go expedition", -1, 1, 490020712, 40, 500),
    objective!(true, 2, "make item", -1, 30, 490020712, 40, 500),
    objective!(true, 3, "clear all mission", -1, 1, 490020712, 80, 1000),
    objective!(false, 0, "game connect", -1, 5, 490020712, 50, 10000),
    objective!(false, 1, "game connect", -1, 10, 490020712, 100, 20000),
    objective!(false, 2, "game connect", -1, 15, 490020712, 150, 50000),
    objective!(false, 3, "upgrade building", 29000, 5, 490020712, 50, 10000),
    objective!(
        false,
        4,
        "upgrade building",
        29000,
        10,
        490020712,
        100,
        20000
    ),
    objective!(false, 5, "upgrade building", 29000, 15, 490020866, 1, 50000),
    objective!(false, 6, "make item", -1, 1000, 490020712, 50, 1000),
    objective!(false, 7, "make item", -1, 2000, 490020712, 100, 7500),
    objective!(false, 8, "make item", -1, 3000, 490020712, 150, 15000),
    objective!(false, 9, "boss mission", 0, 1, 490020712, 50, 500),
    objective!(false, 10, "boss mission", 1, 1, 490020712, 100, 1000),
    objective!(false, 11, "boss mission", 2, 1, 490020767, 1, 5000),
    objective!(false, 12, "boss mission", 3, 1, 490020768, 1, 7500),
    objective!(false, 13, "boss mission", 4, 1, 490020774, 1, 10000),
    objective!(false, 14, "boss mission", 5, 1, 490020768, 1, 20000),
    objective!(false, 15, "boss mission", 6, 1, 490020788, 1, 30000),
    objective!(false, 16, "boss mission", 7, 1, 490020787, 1, 40000),
    objective!(false, 17, "clear all mission", -1, 1, 490020775, 1, 50000),
];

/// Caller-established, already-loaded account Pixel snapshot; not client
/// input and not a route to select another account. This view does not process
/// any facts or change the underlying day/claim maps.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PixelMissionLedger {
    pub day: i32,
    pub today: BTreeMap<i32, i32>,
    pub total: BTreeMap<i32, i32>,
    pub daily_claims: u64,
    pub once_claims: u64,
}

impl Default for PixelMissionLedger {
    fn default() -> Self {
        Self {
            day: -1,
            today: BTreeMap::new(),
            total: BTreeMap::new(),
            daily_claims: 0,
            once_claims: 0,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PixelMissionView {
    pub definition: PixelMissionDefinition,
    /// Preserves original loaded value; the source display does not clamp it.
    pub progress: i32,
    pub claimed: bool,
}

/// Pure projection of the already-owned Pixel mission display. `day` is the
/// original festival day, supplied by the caller. A newer day clears only the
/// daily display; equal/older days retain the saved view, matching SideLog.At.
/// It neither updates the persisted day nor treats a display as an entitlement.
pub fn project(ledger: &PixelMissionLedger, day: i32) -> [PixelMissionView; 22] {
    PIXEL_SIDE_MISSIONS.map(|definition| {
        let (progress, claims) = if definition.daily {
            if ledger.day < day {
                (0, 0)
            } else {
                (
                    ledger
                        .today
                        .get(&i32::from(definition.id))
                        .copied()
                        .unwrap_or_default(),
                    ledger.daily_claims,
                )
            }
        } else {
            (
                ledger
                    .total
                    .get(&i32::from(definition.id))
                    .copied()
                    .unwrap_or_default(),
                ledger.once_claims,
            )
        };
        PixelMissionView {
            definition,
            progress,
            claimed: claims & (1u64 << definition.id) != 0,
        }
    })
}
