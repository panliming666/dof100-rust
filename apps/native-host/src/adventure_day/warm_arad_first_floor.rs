//! Paired ordinary owner first-floor service plans.
//! Source C1793 and C1794 stop/defeat only. No clear report, grant, pass
//! enrollment, merchant encounter, arbitrary member or expedition admission.
use super::*;
use crate::arad_state::{AradPreset, AradRun, AradSeat, AradUnit};
use std::path::Path;

const REGION: u8 = 1;
const FIRST_DUNGEON: i32 = 1;
fn invalid() -> StoreError {
    StoreError::InvalidRecord
}
fn word(body: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(body.get(at..at + 4)?.try_into().ok()?))
}
fn first_floor(catalog: &AradCatalog) -> bool {
    catalog.campaign.areas.iter().any(|area| {
        area.start == FIRST_DUNGEON
            && area.region == i32::from(REGION)
            && area.previous_region == -1
            && area.mode == 0
            && !area.powers.is_empty()
    })
}
fn owner_seats(seats: &[AradSeat], owner: u16) -> bool {
    // The verified source first-floor request contains one actual current
    // hero and three all-zero empty seats. Preserve the original narrow
    // shape; do not interpret a legacy sentinel or opaque seat as authority.
    owner != 0
        && seats.len() == 4
        && seats.iter().all(|seat| {
            seat.other.is_empty()
                && seat.mercenary == 0
                && (seat.character == 0 && seat.region == 0
                    || seat.character == u32::from(owner) && seat.region == u32::from(REGION))
        })
        && seats
            .iter()
            .filter(|seat| seat.character == u32::from(owner))
            .count()
            == 1
}
fn normal_traits(traits: &[i32]) -> bool {
    traits.len() == 3
        && (1..15).contains(&traits[0])
        && (15..20).contains(&traits[1])
        && (20..24).contains(&traits[2])
}
fn exact_hero_power(catalog: &AradCatalog, hero: &AradUnit) -> Option<i32> {
    if hero.grade != 5 || hero.base_power < 0 || hero.exp < 0 || hero.reward_level < 0 {
        return None;
    }
    // Same source Power formula, with checked arithmetic for malformed
    // legacy records. Do not admit a run that cannot pass paired cleanup.
    let level_increment = catalog.unit_level(hero).checked_sub(1)?;
    catalog
        .arad_roster
        .level_power
        .checked_mul(level_increment)?
        .checked_add(hero.base_power)
}
fn read_start(body: &[u8], owner: u16) -> Option<Vec<AradSeat>> {
    // Source AradBattleWire.ReadStart has a different seat order from C1798.
    if body.len() != 68
        || word(body, 0)? != u32::from(REGION)
        || word(body, 4)? != FIRST_DUNGEON as u32
        || word(body, 8)? != 0
        || word(body, 12)? != 0
        || word(body, 16)? != 0
    {
        return None;
    }
    let seats = (0..4)
        .map(|i| {
            let at = 20 + i * 12;
            Some(AradSeat {
                region: word(body, at)?,
                character: word(body, at + 4)?,
                mercenary: word(body, at + 8)?,
                ..AradSeat::default()
            })
        })
        .collect::<Option<Vec<_>>>()?;
    owner_seats(&seats, owner).then_some(seats)
}

fn selected_current(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
) -> Result<bool, StoreError> {
    if row.id == 0 || row.account_id != snapshot.account.id {
        return Ok(false);
    }
    let Some(physical) = snapshot
        .characters
        .iter()
        .find(|physical| physical.id == row.id && physical.account_id == row.account_id)
    else {
        return Ok(false);
    };
    Ok(crate::selection_switch::source_selected_runtime(snapshot, physical)? == *row)
}

fn account_state(
    snapshot: &NativeAccountSnapshot,
) -> Result<(Value, AradAccountState), StoreError> {
    let data = account(snapshot).ok_or_else(invalid)?.clone();
    let state = AradAccountState::read_native(data["AradState"].as_str())?;
    Ok((data, state))
}
fn with_state(
    snapshot: &NativeAccountSnapshot,
    mut data: Value,
    state: &AradAccountState,
) -> Result<Value, StoreError> {
    data["AradState"] = json!(state.write_native()?);
    Ok(globals(snapshot, data))
}

/// An uncommitted plan only. Its eventual real session caller must use the
/// same source-selected owner snapshot and existing atomic account save;
/// never publish these packets before successful durable commit. This module
/// is used only by the authenticated command and connection boundaries.
pub struct FirstFloorPlan {
    pub globals: Value,
    pub packets: Vec<EntryPacket>,
}

pub struct FirstFloorScope<'a> {
    pub row: &'a CharacterRecord,
    pub cache: &'a AdventureSession,
    pub runtime: &'a crate::room_loading::RoomRuntime,
    pub region: u8,
    pub now: i64,
    /// Server-configured activity file, never request input. No pass fact 60
    /// is staged in this narrow scope. If enabled, the operation stays closed.
    pub activity_file: Option<&'a Path>,
}

fn overview<'a>(
    snapshot: &'a NativeAccountSnapshot,
    scope: &FirstFloorScope<'a>,
    state: &'a AradAccountState,
) -> AradOverview<'a> {
    AradOverview {
        state,
        characters: &snapshot.characters,
        team_level: i32::from(scope.cache.progress.level),
        team_coins: scope.cache.progress.coins,
        today: scope.cache.day,
        region: scope.region,
    }
}
fn ack(opcode: u16, body: Vec<u8>) -> EntryPacket {
    EntryPacket {
        class: 1,
        opcode,
        body,
        compressed: false,
    }
}

pub fn prepare_first_floor_start(
    snapshot: &NativeAccountSnapshot,
    scope: &FirstFloorScope<'_>,
    body: &[u8],
) -> Result<Option<FirstFloorPlan>, StoreError> {
    if scope.region != REGION
        || scope.now <= 0
        || scope.runtime.phase != "Town"
        || !scope.runtime.backpack_init_sent
        || scope.cache.challenge_award_pending
        || crate::skin_slot_unlock::visible_configured_events(scope.activity_file)?.contains(&2520)
        || !selected_current(snapshot, scope.row)?
    {
        return Ok(None);
    }
    let Some(seats) = read_start(body, scope.row.id) else {
        return Ok(None);
    };
    if warm_region_overview(snapshot, scope.row, scope.cache, scope.now, REGION)?.is_none() {
        return Ok(None);
    }
    let (data, mut state) = account_state(snapshot)?;
    let catalog = AradCatalog::pinned()?;
    if !first_floor(catalog)
        || !state.tutorial_gift
        || state.active_player != 0
        || !state.campaign.runs.is_empty()
        || !state.campaign.rest_until.is_empty()
        // Original Accessible: floor <= Best(region, false) + 1.
        // Restrict to the normal source record range; never turn an invalid
        // negative or beyond-catalog record into first-floor authority.
        || !(0..=50).contains(&state.campaign.best.get(&i32::from(REGION)).copied().unwrap_or(0))
    {
        return Ok(None);
    }
    let mut heroes = state
        .roster
        .heroes
        .iter()
        .filter(|hero| hero.id == i32::from(scope.row.id) && hero.grade == 5);
    let Some(hero) = heroes.next() else {
        return Ok(None);
    };
    if heroes.next().is_some() {
        return Ok(None);
    }
    let Some(actor) = catalog.template(hero) else {
        return Ok(None);
    };
    let Some(traits) = state
        .campaign
        .daily_attributes
        .get(&i32::from(REGION))
        .cloned()
    else {
        return Ok(None);
    };
    // Ready attributes came from the already-validated warm source state.
    // Never reroll an attribute from start or manufacture unsupported state.
    if !normal_traits(&traits) {
        return Ok(None);
    }
    let Some(power) = exact_hero_power(catalog, hero) else {
        return Ok(None);
    };
    let matches = traits
        .iter()
        .filter(|t| actor.attributes.contains(t))
        .count() as i32;
    let run = AradRun {
        dungeon: FIRST_DUNGEON,
        day: state.campaign.day,
        week: state.campaign.week,
        power,
        matches,
        matched_members: i32::from(matches > 0),
        seats: seats.clone(),
        attributes: traits,
        started_at: scope.now,
        last_at: scope.now,
        // Source ordinary run has no deadline, monster, score, reward,
        // readiness or synergy in a one-member party.
        ..AradRun::default()
    };
    state.campaign.runs.push(run);
    state.campaign.session_coins = 0;
    state.campaign.last_cleared = 0;
    state.current = Some(AradPreset {
        index: 0,
        name: String::new(),
        seats,
        ..AradPreset::default()
    });
    state.first_adventure = 1;
    state.active_player = i32::from(scope.row.id);
    // Every new admission must already satisfy the exact paired stop and
    // connection-cleanup witness before its durable transaction.
    if owned_run(&state, scope.row.id).is_none() {
        return Ok(None);
    }
    let view = overview(snapshot, scope, &state);
    Ok(Some(FirstFloorPlan {
        globals: with_state(snapshot, data, &state)?,
        packets: vec![
            packet(1879, view.presets()?),
            packet(1883, view.status()),
            ack(1793, vec![1]),
        ],
    }))
}

fn owned_run(state: &AradAccountState, owner: u16) -> Option<&AradRun> {
    if owner == 0 || state.active_player != i32::from(owner) || state.campaign.runs.len() != 1 {
        return None;
    }
    let run = &state.campaign.runs[0];
    let preset = state.current.as_ref()?;
    let catalog = AradCatalog::pinned().ok()?;
    // The run's original source day is computed from its actual trusted
    // start time, then retained while it is active. Connection cleanup may
    // advance the campaign to a later day *after* this exact shape matches.
    let start_day = i32::try_from(run.started_at.checked_add(7200)? / 86400).ok()?;
    let traits = state.campaign.daily_attributes.get(&i32::from(REGION))?;
    if !normal_traits(traits) || run.attributes != *traits {
        return None;
    }
    let mut heroes = state
        .roster
        .heroes
        .iter()
        .filter(|hero| hero.id == i32::from(owner) && hero.grade == 5);
    let hero = heroes.next()?;
    if heroes.next().is_some() {
        return None;
    }
    let actor = catalog.template(hero)?;
    let power = exact_hero_power(catalog, hero)?;
    let matches = i32::try_from(
        traits
            .iter()
            .filter(|t| actor.attributes.contains(t))
            .count(),
    )
    .ok()?;
    (run.dungeon == FIRST_DUNGEON
        && run.other.is_empty()
        && run.started_at > 0
        && run.last_at == run.started_at
        && run.day >= 0
        && run.day == start_day
        && run.day == state.campaign.day
        && run.week == run.day / 7
        && run.week == state.campaign.week
        && run.power == power
        && run.matches == matches
        && run.matched_members == i32::from(matches > 0)
        && run.ends_at == 0
        && run.monster == 0
        && run.score == 0
        && run.rank == 0
        && run.buffs.is_empty()
        && !run.ready
        && run.online_seconds == 0
        && state.tutorial_gift
        && state.first_adventure == 1
        && state.campaign.session_coins == 0
        && state.campaign.last_cleared == 0
        && (0..=50).contains(
            &state
                .campaign
                .best
                .get(&i32::from(REGION))
                .copied()
                .unwrap_or(0),
        )
        && state.campaign.rest_until.is_empty()
        && preset.index == 0
        && preset.name.is_empty()
        && preset.other.is_empty()
        && preset.seats == run.seats
        && owner_seats(&run.seats, owner))
    .then_some(run)
}

pub fn prepare_first_floor_stop(
    snapshot: &NativeAccountSnapshot,
    scope: &FirstFloorScope<'_>,
    body: &[u8],
) -> Result<Option<FirstFloorPlan>, StoreError> {
    // Source outcome 0=defeat, 2=stop. Never admit a clear report (1).
    if !matches!(body, [0, 0, 0, 0] | [2, 0, 0, 0])
        || scope.region != REGION
        || !matches!(scope.runtime.phase.as_str(), "Town" | "Dungeon")
        || !scope.runtime.backpack_init_sent
        || scope.cache.owner != scope.row.id
        || scope.cache.challenge_award_pending
        || scope.cache.day != crate::journey::service_day(scope.now)?
        || !selected_current(snapshot, scope.row)?
    {
        return Ok(None);
    }
    let fresh = AdventureSession::from_snapshot(snapshot, scope.row.id, scope.now)?;
    if fresh.progress != scope.cache.progress
        || fresh.challenges != scope.cache.challenges
        || fresh.mastery_level != scope.cache.mastery_level
        || fresh.last_mastery_experience != scope.cache.last_mastery_experience
        || arad_globals(snapshot, scope.now, None)? != snapshot.globals
    {
        return Ok(None);
    }
    let (data, mut state) = account_state(snapshot)?;
    let Some(run) = owned_run(&state, scope.row.id) else {
        return Ok(None);
    };
    let Some(elapsed) = scope.now.checked_sub(run.started_at).filter(|n| *n >= 0) else {
        return Ok(None);
    };
    if state.campaign.session_coins != 0 {
        return Ok(None);
    }
    state.campaign.runs.clear();
    state.active_player = 0;
    let view = overview(snapshot, scope, &state);
    let catalog = AradCatalog::pinned()?;
    // Source AradBattleWire.Result: success, new record=false, Gabriel=false,
    // elapsed seconds, coins=0, session coins=0, attribute coins=0.
    let mut response = vec![1, 0, 0];
    response.extend((elapsed.min(i64::from(i32::MAX)) as i32).to_le_bytes());
    response.extend([0; 12]);
    Ok(Some(FirstFloorPlan {
        globals: with_state(snapshot, data, &state)?,
        packets: vec![
            packet(1880, view.members(catalog, true, false)?),
            packet(1882, view.members(catalog, false, false)?),
            packet(1881, view.progress(catalog)?),
            ack(1794, response),
        ],
    }))
}

/// Recognize only this exact retained owner ordinary visit; legacy or other
/// campaign runs remain outside this implementation. No persisted receipt
/// gives admission or reward authority.
pub fn pending_first_floor_owner(snapshot: &NativeAccountSnapshot) -> Option<u16> {
    let (_, state) = account_state(snapshot).ok()?;
    let owner = u16::try_from(state.active_player).ok()?;
    if !snapshot
        .characters
        .iter()
        .any(|row| row.id == owner && row.account_id == snapshot.account.id)
    {
        return None;
    }
    if owned_run(&state, owner).is_some()
        || no_gift_committed_start(snapshot, &state, owner).is_some()
    {
        Some(owner)
    } else {
        None
    }
}

/// Source MarkAradConnection's ordinary cancellation at a verified first/last
/// owner connection boundary. No client request invokes this plan. No packet,
/// award or campaign claim is emitted. The caller must establish that this is
/// the authenticated owner's actual connection boundary and use a fresh
/// physical snapshot before committing. It handles source day/week rollover
/// on disconnect/reselect, so a closed window cannot strand an ordinary run.
pub fn prepare_first_floor_connection_cleanup(
    snapshot: &NativeAccountSnapshot,
    physical: &CharacterRecord,
    now: i64,
    connected: bool,
) -> Result<Option<FirstFloorPlan>, StoreError> {
    if physical.account_id != snapshot.account.id
        || !snapshot.characters.iter().any(|row| row == physical)
    {
        return Ok(None);
    }
    let (data, mut state) = account_state(snapshot)?;
    // Source first/last account connection transitions cancel an existing
    // ordinary run even if reselecting a different owned character. Resolve
    // the persisted active player against this *same* actual account roster.
    let Ok(active_owner) = u16::try_from(state.active_player) else {
        return Ok(None);
    };
    if !snapshot
        .characters
        .iter()
        .any(|row| row.id == active_owner && row.account_id == snapshot.account.id)
    {
        return Ok(None);
    }
    let started_at = if let Some(run) = owned_run(&state, active_owner) {
        run.started_at
    } else if physical.id == active_owner {
        let Some(started) = no_gift_committed_start(snapshot, &state, active_owner) else {
            return Ok(None);
        };
        started
    } else {
        return Ok(None);
    };
    if now < started_at {
        return Ok(None);
    }
    state.campaign = crate::arad_progress::advance_campaign(
        &state.campaign,
        AradCatalog::pinned()?,
        now,
        !connected,
    )?;
    state.campaign.runs.clear();
    state.active_player = 0;
    Ok(Some(FirstFloorPlan {
        globals: with_state(snapshot, data, &state)?,
        packets: Vec::new(),
    }))
}

/// A013 fixed #731 source no-gift first-floor business image. Pure only:
/// the caller must independently prove the actual currently selected ordinary
/// owner and observed own seat before creating a real run. This helper does
/// not change the warm route, activity admission, or commit any fact.
pub(crate) fn exact_no_gift_first_floor_image(
    prior: &AradAccountState,
    owner: u16,
    observed_seat: &AradSeat,
    now: i64,
) -> Result<Option<AradAccountState>, StoreError> {
    if owner == 0
        || now <= 0
        || prior.tutorial_gift
        || prior.recruited
        || prior.active_player != 0
        || prior.first_adventure != 0
        || prior.current.is_some()
        || !prior.campaign.runs.is_empty()
        || !prior.campaign.rest_until.is_empty()
        || prior.roster.heroes.len() != 1
        || !prior.roster.mercenaries.is_empty()
        || !prior.roster.presets.is_empty()
        || prior.roster.capsules != 0
        || prior.roster.login_paid != 0
        || prior.roster.last_gold_day >= 0
        || prior.connect_day >= prior.campaign.day
        || prior.campaign.session_coins != 0
        || prior.campaign.last_cleared != 0
        || prior
            .campaign
            .best
            .get(&i32::from(REGION))
            .copied()
            .unwrap_or(0)
            != 0
        || observed_seat.character != u32::from(owner)
        || observed_seat.region != 0
        || observed_seat.mercenary != 0
        || !observed_seat.other.is_empty()
    {
        crate::game::a013_source_diagnostic("image-default-shape");
        return Ok(None);
    }
    let Some(today) = now
        .checked_add(7200)
        .and_then(|v| i32::try_from(v / 86400).ok())
    else {
        crate::game::a013_source_diagnostic("image-day-range");
        return Ok(None);
    };
    if prior.campaign.day != today || prior.campaign.week != today / 7 {
        crate::game::a013_source_diagnostic("image-day-mismatch");
        return Ok(None);
    }
    let catalog = AradCatalog::pinned()?;
    if !first_floor(catalog) {
        crate::game::a013_source_diagnostic("image-floor-catalog");
        return Ok(None);
    };
    let hero = &prior.roster.heroes[0];
    if hero.id != i32::from(owner) || hero.grade != 5 || hero.job != 2 || hero.grow != 1 {
        crate::game::a013_source_diagnostic("image-hero-shape");
        return Ok(None);
    }
    let Some(actor) = catalog.template(hero) else {
        crate::game::a013_source_diagnostic("image-template");
        return Ok(None);
    };
    let Some(power) = exact_hero_power(catalog, hero) else {
        crate::game::a013_source_diagnostic("image-power");
        return Ok(None);
    };
    let Some(traits) = prior.campaign.daily_attributes.get(&i32::from(REGION)) else {
        crate::game::a013_source_diagnostic("image-traits-absent");
        return Ok(None);
    };
    if !normal_traits(traits) {
        crate::game::a013_source_diagnostic("image-traits-shape");
        return Ok(None);
    };
    let matches = i32::try_from(
        traits
            .iter()
            .filter(|t| actor.attributes.contains(t))
            .count(),
    )
    .map_err(|_| invalid())?;
    let seats = vec![
        observed_seat.clone(),
        AradSeat::default(),
        AradSeat::default(),
        AradSeat::default(),
    ];
    let mut next = prior.clone();
    next.campaign.runs.push(AradRun {
        dungeon: FIRST_DUNGEON,
        day: today,
        week: prior.campaign.week,
        power,
        matches,
        matched_members: i32::from(matches > 0),
        seats: seats.clone(),
        attributes: traits.clone(),
        started_at: now,
        last_at: now,
        ..AradRun::default()
    });
    next.current = Some(AradPreset {
        index: 0,
        name: String::new(),
        seats,
        ..AradPreset::default()
    });
    next.first_adventure = 1;
    next.active_player = i32::from(owner);
    Ok(Some(next))
}

/// Original exact ordinary stop image for the actually committed no-gift
/// first run. Reconstruct the previous default to compare the whole modeled
/// business value; never clear another run or award a reward.
pub(crate) fn exact_no_gift_first_stop_image(
    running: &AradAccountState,
    owner: u16,
    now: i64,
) -> Result<Option<(AradAccountState, i32)>, StoreError> {
    let [run] = running.campaign.runs.as_slice() else {
        return Ok(None);
    };
    let [seat, _, _, _] = run.seats.as_slice() else {
        return Ok(None);
    };
    let Some(elapsed) = now.checked_sub(run.started_at).filter(|n| *n >= 0) else {
        return Ok(None);
    };
    if now.checked_add(7200).map(|v| v / 86400) != Some(i64::from(run.day)) {
        return Ok(None);
    };
    let mut prior = running.clone();
    prior.campaign.runs.clear();
    prior.active_player = 0;
    prior.first_adventure = 0;
    prior.current = None;
    if exact_no_gift_first_floor_image(&prior, owner, seat, run.started_at)?.as_ref()
        != Some(running)
    {
        return Ok(None);
    }
    let mut stopped = running.clone();
    stopped.campaign.runs.clear();
    stopped.active_player = 0;
    Ok(Some((stopped, elapsed.min(i64::from(i32::MAX)) as i32)))
}

fn no_gift_business_prior(
    snapshot: &NativeAccountSnapshot,
    scope: &FirstFloorScope<'_>,
) -> Result<bool, StoreError> {
    if scope.region != 0
        || scope.now <= 0
        || scope.runtime.phase != "Town"
        || !scope.runtime.backpack_init_sent
        || scope.cache.owner != scope.row.id
        || scope.cache.challenge_award_pending
        || scope.cache.day != crate::journey::service_day(scope.now)?
        || snapshot.characters.len() != 1
        || !selected_current(snapshot, scope.row)?
        || !crate::skin_slot_unlock::visible_configured_events(scope.activity_file)?.contains(&2520)
    {
        crate::game::a013_source_diagnostic("business-prior-unavailable");
        return Ok(false);
    };
    let fresh = AdventureSession::from_snapshot(snapshot, scope.row.id, scope.now)?;
    let cache_exact = fresh.progress == scope.cache.progress
        && fresh.challenges == scope.cache.challenges
        && fresh.mastery_level == scope.cache.mastery_level
        && fresh.last_mastery_experience == scope.cache.last_mastery_experience;
    if !cache_exact {
        crate::game::a013_source_diagnostic("business-cache-mismatch");
        return Ok(false);
    };
    let exact = arad_globals(snapshot, scope.now, None)? == snapshot.globals;
    if !exact {
        crate::game::a013_source_diagnostic("business-normalization-mismatch");
    }
    Ok(exact)
}

/// #731 exact current no-gift ordinary first-floor plan. Only called from the
/// existing current-owner command after actual A012 Rev1 publication; the plan
/// writes the accepted run and exact existing own fact together, no new pass.
pub fn prepare_no_gift_first_floor_fact(
    snapshot: &NativeAccountSnapshot,
    scope: &FirstFloorScope<'_>,
    body: &[u8],
) -> Result<Option<FirstFloorPlan>, StoreError> {
    if !no_gift_business_prior(snapshot, scope)? {
        return Ok(None);
    };
    let mut expected = [0u8; 68];
    expected[..4].copy_from_slice(&1u32.to_le_bytes());
    expected[4..8].copy_from_slice(&1u32.to_le_bytes());
    expected[24..28].copy_from_slice(&u32::from(scope.row.id).to_le_bytes());
    if body != expected {
        crate::game::a013_source_diagnostic("business-fixed-shape-mismatch");
        return Ok(None);
    };
    let (data, prior) = account_state(snapshot)?;
    let seat = AradSeat {
        character: u32::from(scope.row.id),
        ..AradSeat::default()
    };
    crate::game::a013_source_diagnostic("business-prior-matched");
    let Some(next) = exact_no_gift_first_floor_image(&prior, scope.row.id, &seat, scope.now)?
    else {
        crate::game::a013_source_diagnostic("business-no-gift-image-mismatch");
        return Ok(None);
    };
    crate::game::a013_source_diagnostic("business-no-gift-image-matched");
    let Some(book) = snapshot
        .globals
        .get("BattlePass")
        .and_then(Value::as_object)
    else {
        crate::game::a013_source_diagnostic("business-pass-book-missing");
        return Ok(None);
    };
    if book.len() != 1 {
        crate::game::a013_source_diagnostic("business-pass-book-shape");
        return Ok(None);
    };
    let Some(page) = book.get(&scope.row.account_id) else {
        crate::game::a013_source_diagnostic("business-pass-own-page-missing");
        return Ok(None);
    };
    let Some(fact) = crate::growth_equip_ticket::pass::first_free_page::first_arad_fact(
        &scope.row.account_id,
        scope.row.id,
        scope.now,
        page,
    )?
    else {
        crate::game::a013_source_diagnostic("business-fact-model-mismatch");
        return Ok(None);
    };
    crate::game::a013_source_diagnostic("business-fact-model-matched");
    let mut globals = with_state(snapshot, data, &next)?;
    globals["BattlePass"][&scope.row.account_id] = fact.image().clone();
    let view = overview(snapshot, scope, &next);
    let mut packets = vec![
        packet(1879, view.presets()?),
        packet(1883, view.status()),
        ack(1793, vec![1]),
    ];
    for index in 0..3 {
        packets.push(fact.packet(index)?);
    }
    Ok(Some(FirstFloorPlan { globals, packets }))
}

/// #731 source ordinary stop only, preserving exact previously earned fact.
pub fn prepare_no_gift_first_floor_stop(
    snapshot: &NativeAccountSnapshot,
    scope: &FirstFloorScope<'_>,
    body: &[u8],
) -> Result<Option<FirstFloorPlan>, StoreError> {
    if body != [2, 0, 0, 0] || !no_gift_business_prior(snapshot, scope)? {
        return Ok(None);
    };
    let (data, running) = account_state(snapshot)?;
    let Some((stopped, elapsed)) =
        exact_no_gift_first_stop_image(&running, scope.row.id, scope.now)?
    else {
        return Ok(None);
    };
    let Some(book) = snapshot
        .globals
        .get("BattlePass")
        .and_then(Value::as_object)
    else {
        return Ok(None);
    };
    if book.len() != 1 {
        return Ok(None);
    };
    let Some(page) = book.get(&scope.row.account_id) else {
        return Ok(None);
    };
    let Some(first) = crate::growth_equip_ticket::pass::first_free_page::first_free_page(
        &scope.row.account_id,
        scope.row.id,
        scope.now,
        None,
    )?
    else {
        return Ok(None);
    };
    let Some(fact) = crate::growth_equip_ticket::pass::first_free_page::first_arad_fact(
        &scope.row.account_id,
        scope.row.id,
        scope.now,
        first.image(),
    )?
    else {
        return Ok(None);
    };
    if page != fact.image() {
        return Ok(None);
    };
    let view = overview(snapshot, scope, &stopped);
    let catalog = AradCatalog::pinned()?;
    let mut response = vec![1, 0, 0];
    response.extend(elapsed.to_le_bytes());
    response.extend([0; 12]);
    Ok(Some(FirstFloorPlan {
        globals: with_state(snapshot, data, &stopped)?,
        packets: vec![
            packet(1880, view.members(catalog, true, false)?),
            packet(1882, view.members(catalog, false, false)?),
            packet(1881, view.progress(catalog)?),
            ack(1794, response),
        ],
    }))
}

// Only the exact known source no-gift run and previously committed whole
// current-owned fact can be recognized by existing ordinary retirement.
// The original warm cancellation path remains unchanged.
fn no_gift_committed_start(
    snapshot: &NativeAccountSnapshot,
    state: &AradAccountState,
    owner: u16,
) -> Option<i64> {
    let [row] = snapshot.characters.as_slice() else {
        return None;
    };
    if row.id != owner || row.account_id != snapshot.account.id {
        return None;
    }
    let [run] = state.campaign.runs.as_slice() else {
        return None;
    };
    let _ = exact_no_gift_first_stop_image(state, owner, run.started_at).ok()??;
    let book = snapshot.globals.get("BattlePass")?.as_object()?;
    if book.len() != 1 {
        return None;
    }
    let first = crate::growth_equip_ticket::pass::first_free_page::first_free_page(
        &row.account_id,
        owner,
        run.started_at,
        None,
    )
    .ok()??;
    let fact = crate::growth_equip_ticket::pass::first_free_page::first_arad_fact(
        &row.account_id,
        owner,
        run.started_at,
        first.image(),
    )
    .ok()??;
    (book.get(&row.account_id)? == fact.image()).then_some(run.started_at)
}
