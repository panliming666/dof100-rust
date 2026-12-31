//! fd72 GameServer.SoulRush.cs original score/time and coordinate display
//! for independently observed runs only. No admission, run creation, actor,
//! kill, expiration, settlement, reward, clock, or packet generation.

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ObservedSoulRushProgress {
    pub score: i32,
    pub elapsed_ms: i64,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SoulRushProgressDisplay {
    pub score: i32,
    pub rank: u8,
    pub reported_ms: u32,
}

/// Pure display of already observed values, not proof of an actual score
/// or completion. Missing or negative observations give no candidate.
pub fn observe_progress(
    observed: Option<ObservedSoulRushProgress>,
) -> Option<SoulRushProgressDisplay> {
    let p = observed?;
    if p.score < 0 || p.elapsed_ms < 0 {
        return None;
    }
    let rank = match p.score {
        100.. => 4,
        65..=99 => 3,
        40..=64 => 2,
        20..=39 => 1,
        _ => 0,
    };
    Some(SoulRushProgressDisplay {
        score: p.score,
        rank,
        reported_ms: p.elapsed_ms.clamp(1, 120_000) as u32,
    })
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SoulRushObservedRoom {
    pub index: u8,
    pub map: u32,
    pub x: u8,
    pub y: u8,
}

/// Compare the reported index/map, not a live route or position setter.
pub fn observe_room(index: u8, reported_map: u32) -> Option<SoulRushObservedRoom> {
    if index >= 25 {
        return None;
    }
    let x = index % 5;
    let y = index / 5;
    if reported_map != 550_125 + 5 * u32::from(x) + u32::from(y) {
        return None;
    }
    Some(SoulRushObservedRoom {
        index,
        map: reported_map,
        x,
        y,
    })
}
