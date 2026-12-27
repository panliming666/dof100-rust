//! Original overview-time campaign progression; no settlement or reward credit.
use crate::{
    arad_catalog::AradCatalog,
    arad_state::{AradAccountState, AradCampaignState, AradSeat},
    store::StoreError,
};
use std::collections::{BTreeMap, BTreeSet};

/// Trusted observations of the original random outcomes, never a replacement
/// campaign state. All deterministic progression still runs through the engine.
pub struct ObservedAradCampaignEntropy {
    pub limit_region: Option<i32>,
    pub daily_attributes: BTreeMap<i32, Vec<i32>>,
    pub formation: BTreeMap<i32, i32>,
}

fn invalid() -> StoreError {
    StoreError::InvalidRecord
}
fn random(count: usize) -> Result<usize, StoreError> {
    let bound = u64::try_from(count).map_err(|_| invalid())?;
    if bound == 0 {
        return Err(invalid());
    }
    let threshold = bound.wrapping_neg() % bound;
    loop {
        let mut bytes = [0; 8];
        getrandom::fill(&mut bytes).map_err(|_| StoreError::Unavailable)?;
        let n = u64::from_le_bytes(bytes);
        if n >= threshold {
            return Ok((n % bound) as usize);
        }
    }
}
fn key(seat: &AradSeat) -> i32 {
    if !matches!(seat.character, 0 | u32::MAX) {
        seat.character as i32
    } else if !matches!(seat.mercenary, 0 | u32::MAX) {
        (seat.mercenary as i32).wrapping_neg()
    } else {
        0
    }
}
fn day(seconds: i64) -> Result<i32, StoreError> {
    if !(0..=253_402_271_999).contains(&seconds) {
        return Err(invalid());
    }
    i32::try_from((seconds + 7200) / 86400).map_err(|_| invalid())
}
fn draw_attributes(count: usize) -> Result<Vec<i32>, StoreError> {
    if !(3..=23).contains(&count) {
        return Err(invalid());
    }
    let mut traits = vec![
        1 + random(14)? as i32,
        15 + random(5)? as i32,
        20 + random(4)? as i32,
    ];
    while traits.len() < count {
        let n = 1 + random(23)? as i32;
        if !traits.contains(&n) {
            traits.push(n);
        }
    }
    Ok(traits)
}
fn observed_attributes(
    key: i32,
    count: usize,
    observed: Option<&ObservedAradCampaignEntropy>,
) -> Result<Vec<i32>, StoreError> {
    let Some(observed) = observed else {
        return draw_attributes(count);
    };
    let traits = observed.daily_attributes.get(&key).ok_or_else(invalid)?;
    if !(3..=23).contains(&count)
        || traits.len() != count
        || !(1..=14).contains(&traits[0])
        || !(15..=19).contains(&traits[1])
        || !(20..=23).contains(&traits[2])
        || traits.iter().any(|value| !(1..=23).contains(value))
        || traits.iter().collect::<BTreeSet<_>>().len() != count
    {
        return Err(invalid());
    }
    Ok(traits.clone())
}
/// Clone first so malformed state or an entropy failure cannot publish a partial reset.
pub fn advance_campaign(
    saved: &AradCampaignState,
    catalog: &AradCatalog,
    now: i64,
    was_online: bool,
) -> Result<AradCampaignState, StoreError> {
    advance_campaign_inner(saved, catalog, now, was_online, None)
}
pub fn advance_campaign_observed(
    saved: &AradCampaignState,
    catalog: &AradCatalog,
    now: i64,
    was_online: bool,
    observed: &ObservedAradCampaignEntropy,
) -> Result<AradCampaignState, StoreError> {
    advance_campaign_inner(saved, catalog, now, was_online, Some(observed))
}
fn advance_campaign_inner(
    saved: &AradCampaignState,
    catalog: &AradCatalog,
    now: i64,
    was_online: bool,
    observed: Option<&ObservedAradCampaignEntropy>,
) -> Result<AradCampaignState, StoreError> {
    let mut state = saved.clone();
    let today = day(now)?;
    let week = today / 7;
    if let Some(observed) = observed {
        let daily_keys = if today > state.day {
            catalog
                .campaign
                .areas
                .iter()
                .filter(|a| a.mode == 0)
                .map(|a| a.region)
                .chain(catalog.campaign.raids.iter().map(|r| r.id))
                .collect()
        } else {
            BTreeSet::new()
        };
        let formation_keys = if week > state.week {
            catalog
                .campaign
                .raids
                .iter()
                .filter(|r| r.scene != 2)
                .map(|r| r.area)
                .collect()
        } else {
            BTreeSet::new()
        };
        if observed.limit_region.is_some() != (today > state.day)
            || observed
                .daily_attributes
                .keys()
                .copied()
                .collect::<BTreeSet<_>>()
                != daily_keys
            || observed.formation.keys().copied().collect::<BTreeSet<_>>() != formation_keys
        {
            return Err(invalid());
        }
    }
    for id in &state.cleared {
        if catalog.campaign.raids.iter().any(|r| r.id == *id) {
            state.settled_conquests.insert(*id);
        }
    }
    if today > state.day {
        state.day = today;
        state.limit_clears = 0;
        state.limit_dungeon = 0;
        let choices = catalog
            .campaign
            .areas
            .iter()
            .filter(|a| a.mode == 2)
            .collect::<Vec<_>>();
        state.limit_region = if let Some(observed) = observed {
            let region = observed.limit_region.ok_or_else(invalid)?;
            choices
                .iter()
                .find(|area| area.region == region)
                .ok_or_else(invalid)?
                .region
        } else {
            choices
                .get(random(choices.len())?)
                .ok_or_else(invalid)?
                .region
        };
        state.daily_attributes.clear();
        for area in catalog.campaign.areas.iter().filter(|a| a.mode == 0) {
            state
                .daily_attributes
                .entry(area.region)
                .or_insert(observed_attributes(area.region, 3, observed)?);
        }
        for raid in &catalog.campaign.raids {
            state
                .daily_attributes
                .entry(raid.id)
                .or_insert(observed_attributes(raid.id, raid.attributes, observed)?);
        }
    }
    if week > state.week {
        state.week = week;
        state.cleared.clear();
        state.claims.clear();
        state.rest_count.clear();
        state.formation.clear();
        state.conquer_area = 0;
        for raid in &catalog.campaign.raids {
            if raid.scene == 2 {
                continue;
            }
            if let std::collections::btree_map::Entry::Vacant(entry) =
                state.formation.entry(raid.area)
            {
                let pool = catalog
                    .campaign
                    .formations
                    .get(&raid.area)
                    .ok_or_else(invalid)?;
                let index = if let Some(observed) = observed {
                    usize::try_from(*observed.formation.get(&raid.area).ok_or_else(invalid)?)
                        .map_err(|_| invalid())?
                } else {
                    random(pool.len())?
                };
                if index >= pool.len() {
                    return Err(invalid());
                }
                entry.insert(index as i32);
            }
        }
    }
    for run in &mut state.runs {
        let Some(raid) = catalog.campaign.raids.iter().find(|r| r.id == run.dungeon) else {
            continue;
        };
        if run.ready || now <= run.last_at {
            continue;
        }
        if was_online {
            let remaining = run
                .ends_at
                .checked_sub(run.last_at)
                .ok_or_else(invalid)?
                .max(0);
            let elapsed = now.checked_sub(run.last_at).ok_or_else(invalid)?;
            let online = elapsed.min(remaining.checked_add(1).ok_or_else(invalid)? / 2);
            run.online_seconds = run.online_seconds.checked_add(online).ok_or_else(invalid)?;
            run.ends_at = run
                .ends_at
                .checked_sub(online.min(remaining / 2))
                .ok_or_else(invalid)?;
        }
        run.last_at = now;
        let minutes = i32::try_from((run.online_seconds / 60).min(240)).map_err(|_| invalid())?;
        let span = raid
            .excess_power
            .checked_sub(raid.power)
            .ok_or_else(invalid)?;
        let surplus = if span <= 0 {
            0
        } else {
            run.power
                .checked_sub(raid.power)
                .ok_or_else(invalid)?
                .clamp(0, span)
        };
        let power = if span <= 0 {
            0
        } else {
            130i32.checked_mul(surplus).ok_or_else(invalid)? / span
        };
        run.score = minutes
            .checked_add(run.matches.checked_mul(70).ok_or_else(invalid)?)
            .and_then(|n| n.checked_add(power))
            .ok_or_else(invalid)?;
        run.rank = raid
            .thresholds
            .iter()
            .rposition(|&threshold| run.score >= threshold)
            .map_or(-1, |i| i as i32);
        if now >= run.ends_at {
            run.ready = true;
            if catalog.campaign.cooldown.is_empty() {
                return Err(invalid());
            }
            for seat in &run.seats {
                let id = key(seat);
                if id == 0 {
                    continue;
                }
                let index = state
                    .rest_count
                    .get(&id)
                    .copied()
                    .unwrap_or(0)
                    .clamp(0, catalog.campaign.cooldown.len() as i32 - 1)
                    as usize;
                let until = run
                    .ends_at
                    .checked_add(i64::from(catalog.campaign.cooldown[index]))
                    .ok_or_else(invalid)?;
                let previous = state.rest_until.get(&id).copied().unwrap_or(0);
                state.rest_until.insert(id, previous.max(until));
                if day(run.ends_at)? / 7 == state.week {
                    state.rest_count.insert(
                        id,
                        (index + 1).min(catalog.campaign.cooldown.len() - 1) as i32,
                    );
                }
            }
        }
    }
    state.rest_until.retain(|_, until| *until > now);
    Ok(state)
}
/// DateOnly day zero is Monday; the original Thursday shop rollover uses +4.
pub fn rollover_gabriel(state: &mut AradAccountState, today: i32) {
    let shop = &mut state.gabriel;
    if shop.day >= today {
        return;
    }
    if shop.day >= 0 && (shop.day + 4) / 7 != (today + 4) / 7 {
        // Original Close leaves an unrecognized saved item untouched.
        if matches!(shop.item, 10316619..=10316628 | 10319284..=10319286) {
            shop.item = 0;
            shop.sold = false;
        }
    }
    shop.day = today;
    shop.opens = 0;
}
