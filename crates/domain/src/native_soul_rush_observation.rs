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

/// Source fd72 GameServer.SoulRush.cs cac5c93d0ab12aa6c1fc7df509c0198fa599535d
/// State.Add statistics only. An existing paid-rank or reward is not an input.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ObservedSoulRushRecords {
    pub normal_score: i32,
    pub normal_best_ms: i32,
    pub hard_score: i32,
    pub hard_best_ms: i32,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ObservedSoulRushDifficulty {
    Normal,
    Hard,
}

/// Before and after must each be independently observed for the same
/// existing record and already published positive-rank result. Progress
/// elapsed_ms is the observed source Run.Millis report, not a raw clock.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ObservedSoulRushRecordComparison {
    pub difficulty: ObservedSoulRushDifficulty,
    pub progress: ObservedSoulRushProgress,
    pub before: ObservedSoulRushRecords,
    pub after: ObservedSoulRushRecords,
}

/// Compares four observed statistics only, returning no state plan or
/// authority. Missing, invalid or rank-zero observations cannot be compared.
pub fn compare_observed_records(input: Option<ObservedSoulRushRecordComparison>) -> Option<bool> {
    let value = input?;
    // Stored historical values are signed i32 in the source. Do not
    // repair, range-check or clamp either observed record.
    if !(1..=120_000).contains(&value.progress.elapsed_ms) {
        return None;
    }
    let progress = observe_progress(Some(value.progress))?;
    if progress.rank == 0 {
        return None;
    }
    let best = |prior: i32| {
        if progress.rank < 4 {
            prior
        } else if prior == 0 {
            progress.reported_ms as i32
        } else {
            prior.min(progress.reported_ms as i32)
        }
    };
    let a = value.after;
    let b = value.before;
    Some(match value.difficulty {
        ObservedSoulRushDifficulty::Normal => {
            a.normal_score == b.normal_score.max(progress.score)
                && a.normal_best_ms == best(b.normal_best_ms)
                && a.hard_score == b.hard_score
                && a.hard_best_ms == b.hard_best_ms
        }
        ObservedSoulRushDifficulty::Hard => {
            a.hard_score == b.hard_score.max(progress.score)
                && a.hard_best_ms == best(b.hard_best_ms)
                && a.normal_score == b.normal_score
                && a.normal_best_ms == b.normal_best_ms
        }
    })
}
