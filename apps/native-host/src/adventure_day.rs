//! Source GameServer.Adventure.cs service-day refresh. The ordinary archive
//! currently admits no active expedition timer, no pending auto-grant and
//! no nonempty NPC favor records. Those retain their independent guards.
use crate::{
    adventure::NativeAdventureProfile,
    adventure_account::{account_challenges, normalized_account, note_login, weekly_dungeons_body},
    adventure_session::{AdventureProgress, AdventureSession, challenge_changes},
    arad_catalog::AradCatalog,
    arad_packets::AradOverview,
    arad_state::AradAccountState,
    challenges::ChallengeCatalog,
    store::{CharacterRecord, NativeAccountSnapshot, NativeMysqlStore, StoreError},
    town_entry::EntryPacket,
};
use serde_json::{Value, json};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    Login,
    Favor,
    Challenges,
    ShareChallenges,
    Profile,
    ShareProfile,
    AradSave,
    Arad,
}
#[derive(Clone, Copy, Debug)]
pub struct Fault {
    pub stage: Stage,
    pub error: StoreError,
}
fn fault(stage: Stage, error: StoreError) -> Fault {
    Fault { stage, error }
}
#[derive(Clone)]
pub struct DayState {
    pub snapshot: NativeAccountSnapshot,
    pub cache: AdventureSession,
}
fn packet(opcode: u16, body: Vec<u8>) -> EntryPacket {
    EntryPacket {
        class: 0,
        opcode,
        body,
        compressed: false,
    }
}
fn account(snapshot: &NativeAccountSnapshot) -> Option<&Value> {
    snapshot
        .globals
        .get("AdventureAccounts")
        .and_then(|v| v.get(&snapshot.account.id))
}
fn globals(snapshot: &NativeAccountSnapshot, next: Value) -> Value {
    let mut globals = snapshot.globals.clone();
    if globals.get("AdventureAccounts").is_none() {
        globals["AdventureAccounts"] = json!({});
    }
    globals["AdventureAccounts"][&snapshot.account.id] = next;
    globals
}
fn save(
    store: &NativeMysqlStore,
    state: &mut DayState,
    row: &CharacterRecord,
    next: Value,
    stage: Stage,
) -> Result<(), Fault> {
    let physical = state
        .snapshot
        .characters
        .iter()
        .find(|r| r.id == row.id && r.account_id == row.account_id)
        .ok_or_else(|| fault(stage, StoreError::InvalidRecord))?;
    state.snapshot = store
        .save_ordinary3_adventure(&state.snapshot, physical, &next)
        .map_err(|e| fault(stage, e))?
        .snapshot;
    Ok(())
}
fn challenge_globals(
    snapshot: &NativeAccountSnapshot,
    now: i64,
) -> Result<(Value, Vec<u8>), StoreError> {
    let catalog = ChallengeCatalog::pinned()?;
    let plan = catalog.refresh_roster(snapshot, now, AradCatalog::pinned()?)?;
    if catalog.has_unclaimed_awards(&plan.account)? {
        return Err(StoreError::InvalidRecord);
    }
    let next = if plan.changed {
        globals(snapshot, plan.account.clone())
    } else {
        snapshot.globals.clone()
    };
    let data = if plan.changed {
        plan.account
    } else {
        normalized_account(account(snapshot), now)?
    };
    Ok((next, catalog.notification1763(&data, false)?))
}

/// Shared source AradAction(1395) overview plan: retained C4 selection helper
/// and the cross-day refresh both use the same existing campaign authority.
/// Source random draws remain internal, never supplied by the client.
pub fn arad_globals(
    snapshot: &NativeAccountSnapshot,
    now: i64,
    entropy: Option<&crate::arad_progress::ObservedAradCampaignEntropy>,
) -> Result<Value, StoreError> {
    let previous = account(snapshot);
    let mut next = normalized_account(previous, now)?;
    let state = AradAccountState::read_native(next["AradState"].as_str())?;
    let catalog = AradCatalog::pinned()?;
    let mut state =
        crate::arad_roster::synchronize_owned(&state, &snapshot.characters, catalog, now)?;
    let today = crate::journey::service_day(now)?;
    crate::arad_progress::rollover_gabriel(&mut state, today);
    state.campaign = match entropy {
        Some(e) => {
            crate::arad_progress::advance_campaign_observed(&state.campaign, catalog, now, true, e)
        }
        None => crate::arad_progress::advance_campaign(&state.campaign, catalog, now, true),
    }?;
    next["AradState"] =
        json!(serde_json::to_string(&state).map_err(|_| StoreError::InvalidRecord)?);
    next = account_challenges(previous, &next, now)?;
    Ok(if previous != Some(&next) {
        globals(snapshot, next)
    } else {
        snapshot.globals.clone()
    })
}
fn arad_packets(
    snapshot: &NativeAccountSnapshot,
    now: i64,
) -> Result<Vec<EntryPacket>, StoreError> {
    let data = normalized_account(account(snapshot), now)?;
    let state = AradAccountState::read_native(data["AradState"].as_str())?;
    let progress = AdventureProgress::read(snapshot, now)?;
    let view = AradOverview {
        state: &state,
        characters: &snapshot.characters,
        team_level: i32::from(progress.level),
        team_coins: progress.coins,
        today: crate::journey::service_day(now)?,
        region: 0,
    };
    let mut packets = vec![
        packet(707, vec![]),
        packet(708, weekly_dungeons_body(&data)?.to_vec()),
        packet(
            13,
            crate::inventory::arad_inventory_body(&progress.materials)?,
        ),
    ];
    for n in view.initial_notifications(AradCatalog::pinned()?)? {
        packets.push(packet(n.opcode, n.body));
    }
    Ok(packets)
}

/// Source NoteAdventureLogin, complete empty favor list, PublishAdventure
/// and InitializeArad are separate persistence/publication stages. A failed
/// send or SQL write retains exactly the successfully committed prefix.
pub fn refresh(
    store: &NativeMysqlStore,
    state: &mut DayState,
    row: &CharacterRecord,
    now: i64,
    mut publish: impl FnMut(Stage, &DayState, &[EntryPacket]) -> Result<(), StoreError>,
) -> Result<bool, Fault> {
    let today = crate::journey::service_day(now).map_err(|e| fault(Stage::Login, e))?;
    if state.cache.owner != row.id
        || row.account_id != state.snapshot.account.id
        || state.cache.day >= today
    {
        return Ok(false);
    }
    let old =
        normalized_account(account(&state.snapshot), now).map_err(|e| fault(Stage::Login, e))?;
    let arad = AradAccountState::read_native(old["AradState"].as_str())
        .map_err(|e| fault(Stage::AradSave, e))?;
    // Existing selection admission is restricted to inactive campaigns. Do
    // not hide a real timer/award/favor operation behind a fabricated empty UI.
    if !arad.campaign.runs.is_empty() || arad.campaign.rest_until.values().any(|&end| end > 0) {
        return Err(fault(Stage::AradSave, StoreError::InvalidRecord));
    }
    let favor = row.state().map_err(|e| fault(Stage::Favor, e))?;
    if favor
        .get("npc_favor_cn")
        .is_some_and(|v| !v.is_null() && !v.as_object().is_some_and(|o| o.is_empty()))
    {
        return Err(fault(Stage::Favor, StoreError::InvalidRecord));
    }
    let new = if old["LoginDay"]
        .as_i64()
        .is_some_and(|d| d < i64::from(today))
    {
        let next = note_login(account(&state.snapshot), now).map_err(|e| fault(Stage::Login, e))?;
        globals(&state.snapshot, next)
    } else {
        state.snapshot.globals.clone()
    };
    // Admission only for supported no-auto-grant archive. Simulate the
    // original separate writes without authorizing a new reward producer.
    let mut planned = state.snapshot.clone();
    planned.globals = new.clone();
    let (challenge, _) =
        challenge_globals(&planned, now).map_err(|e| fault(Stage::Challenges, e))?;
    planned.globals = challenge;
    if AdventureProgress::read(&planned, now)
        .map_err(|e| fault(Stage::Profile, e))?
        .level
        != state.cache.progress.level
    {
        return Err(fault(Stage::Profile, StoreError::InvalidRecord));
    }
    if new != state.snapshot.globals {
        save(store, state, row, new, Stage::Login)?;
    }
    publish(Stage::Login, state, &[]).map_err(|e| fault(Stage::Login, e))?;
    publish(Stage::Favor, state, &[packet(733, vec![0])]).map_err(|e| fault(Stage::Favor, e))?;
    let (next, body) =
        challenge_globals(&state.snapshot, now).map_err(|e| fault(Stage::Challenges, e))?;
    if next != state.snapshot.globals {
        save(store, state, row, next, Stage::Challenges)?;
    }
    state.cache.mastery_level = AdventureSession::from_snapshot(&state.snapshot, row.id, now)
        .map_err(|e| fault(Stage::Challenges, e))?
        .mastery_level;
    let changes = challenge_changes(&state.cache.challenges, &body)
        .map_err(|e| fault(Stage::Challenges, e))?;
    for p in &changes {
        publish(Stage::Challenges, state, std::slice::from_ref(p))
            .map_err(|e| fault(Stage::Challenges, e))?;
    }
    state.cache.challenges = body;
    if !changes.is_empty() {
        publish(Stage::ShareChallenges, state, &[])
            .map_err(|e| fault(Stage::ShareChallenges, e))?;
    }
    let next =
        AdventureProgress::read(&state.snapshot, now).map_err(|e| fault(Stage::Profile, e))?;
    if state.cache.progress.materials != next.materials {
        let p = packet(
            13,
            crate::inventory::arad_inventory_body(&next.materials)
                .map_err(|e| fault(Stage::Profile, e))?,
        );
        publish(Stage::Profile, state, &[p]).map_err(|e| fault(Stage::Profile, e))?;
    }
    let day = normalized_account(account(&state.snapshot), now)
        .map_err(|e| fault(Stage::Profile, e))?["LoginDay"]
        .as_i64()
        .and_then(|v| i32::try_from(v).ok())
        .ok_or_else(|| fault(Stage::Profile, StoreError::InvalidRecord))?;
    state.cache.day = day;
    state.cache.progress = next;
    let profile = NativeAdventureProfile::from_snapshot(&state.snapshot, now)
        .map_err(|e| fault(Stage::Profile, e))?;
    let p = packet(
        1331,
        profile
            .info_body(row.id, false)
            .map_err(|e| fault(Stage::Profile, e))?,
    );
    publish(Stage::Profile, state, &[p]).map_err(|e| fault(Stage::Profile, e))?;
    publish(Stage::ShareProfile, state, &[]).map_err(|e| fault(Stage::ShareProfile, e))?;
    // Original AradAction verifies current character StateJson/Level before
    // producing its overview. A stale selected view has no overview.
    if !crate::ordinary3_card_session::selected_matches_current(&state.snapshot, row)
        .map_err(|e| fault(Stage::AradSave, e))?
    {
        return Ok(true);
    }
    let next = arad_globals(&state.snapshot, now, None).map_err(|e| fault(Stage::AradSave, e))?;
    if next != state.snapshot.globals {
        save(store, state, row, next, Stage::AradSave)?;
    }
    publish(Stage::AradSave, state, &[]).map_err(|e| fault(Stage::AradSave, e))?;
    for p in arad_packets(&state.snapshot, now).map_err(|e| fault(Stage::Arad, e))? {
        publish(Stage::Arad, state, &[p]).map_err(|e| fault(Stage::Arad, e))?;
    }
    Ok(true)
}
