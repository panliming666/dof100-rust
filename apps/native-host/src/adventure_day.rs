//! Source GameServer.Adventure.cs service-day refresh. The ordinary archive
//! currently admits no active expedition timer and
//! no pending auto-grant. NPC favor is a read-only complete projection.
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

mod warm_arad_first_floor;
mod warm_arad_recruit;
mod warm_arad_reward;
mod warm_arad_upgrade;
mod warm_box_shop;
mod warm_gem_shop;
mod warm_growth_capsule;
mod warm_region_view;
pub use warm_arad_first_floor::{
    FirstFloorScope, pending_first_floor_owner, prepare_first_floor_connection_cleanup,
    prepare_first_floor_start, prepare_first_floor_stop, prepare_no_gift_first_floor_fact,
    prepare_no_gift_first_floor_stop,
};
pub use warm_arad_recruit::{WarmAradRecruitScope, warm_arad_recruit};
pub use warm_arad_reward::{WarmAradRewardScope, warm_arad_reward};
pub use warm_arad_upgrade::{WarmAradUpgradeScope, warm_arad_upgrade};
pub use warm_box_shop::{WarmBoxShopScope, ordinary_box_request, warm_box_shop};
pub use warm_gem_shop::{WarmGemShopScope, ordinary_gem_request, warm_gem_shop};
pub use warm_growth_capsule::{WarmCapsuleScope, warm_growth_capsule};
pub(crate) use warm_region_view::{warm_region_overview, warm_region_switch};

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
    next["AradState"] = json!(state.write_native()?);
    next = account_challenges(previous, &next, now)?;
    Ok(if previous != Some(&next) {
        globals(snapshot, next)
    } else {
        snapshot.globals.clone()
    })
}
/// Read-only C1395 for a selected growth character after a challenge or
/// roster change. Never consume pending rewards, replace the live cache,
/// draw a new expedition or persist a projected challenge account on read.
pub(crate) fn growth_owner_overview(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    now: i64,
) -> Result<Vec<EntryPacket>, StoreError> {
    if row.account_id != snapshot.account.id
        || !snapshot
            .characters
            .iter()
            .any(|r| r.id == row.id && r.account_id == row.account_id)
    {
        return Err(StoreError::InvalidRecord);
    }
    let data = normalized_account(account(snapshot), now)?;
    let mut packets = arad_packets(snapshot, now)?;
    packets.push(packet(
        1763,
        ChallengeCatalog::pinned()?.notification1763(&data, false)?,
    ));
    packets.push(EntryPacket {
        class: 1,
        opcode: 1395,
        body: NativeAdventureProfile::from_snapshot(snapshot, now)?.info_body(row.id, true)?,
        compressed: false,
    });
    Ok(packets)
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

/// Pure post-save projection for the narrow ordinary C19 case in which the
/// original Arad overview changes only an already-existing owner's power.
/// This is not an equipment permission check, persistence API, or C1395
/// implementation. Both snapshots must come from the legitimate caller's
/// consecutive physical saves; no account state is initialized here.
pub fn warm_owned_hero_power_change(
    before: &NativeAccountSnapshot,
    after: &NativeAccountSnapshot,
    cache: &AdventureSession,
    now: i64,
) -> Result<Option<Value>, StoreError> {
    warm_owned_hero_projection(before, after, cache, now, false)
}

fn warm_owned_hero_projection(
    before: &NativeAccountSnapshot,
    after: &NativeAccountSnapshot,
    cache: &AdventureSession,
    now: i64,
    allow_unchanged: bool,
) -> Result<Option<Value>, StoreError> {
    let id = cache.owner;
    let Some((prior, current)) = consecutive_owner_rows(before, after, id) else {
        return Ok(None);
    };
    let a = prior.state()?;
    let b = current.state()?;
    if a.get("grow_type") != b.get("grow_type")
        || a.get("equipment") == b.get("equipment")
        || [
            "pending_arad_conquest_mail",
            "pending_adventure_weekly_mail",
            "pending_title_section_mail",
        ]
        .iter()
        .any(|key| current.state_json.contains(*key) || b.get(*key).is_some())
        || warm_owner_overview(before, prior, cache, now)?.is_none()
    {
        return Ok(None);
    }
    // A changed character can also change challenges. This component owns
    // no such change, and returns no projection if one would be needed.
    let catalog = AradCatalog::pinned()?;
    let challenges = ChallengeCatalog::pinned()?;
    let check = challenges.refresh_roster(after, now, catalog)?;
    if check.changed || challenges.has_unclaimed_completed(&check.account)? {
        return Ok(None);
    }
    let previous = account(after).ok_or(StoreError::InvalidRecord)?;
    let saved = AradAccountState::read_native(previous["AradState"].as_str())?;
    // The prior warm-state proof excludes a due campaign, rollover, queue,
    // challenge or login change. Only the existing roster calculation runs
    // for the new character row, without drawing, crediting or publishing.
    let synchronized =
        crate::arad_roster::synchronize_owned(&saved, &after.characters, catalog, now)?;
    let next_state = if allow_unchanged && unchanged_existing_hero(&saved, &synchronized, id) {
        saved
    } else {
        let Some(next_state) = exact_existing_hero_power(&saved, &synchronized, id) else {
            return Ok(None);
        };
        next_state
    };
    let mut next = previous.clone();
    next["AradState"] = json!(next_state.write_native()?);
    if account_challenges(Some(previous), &next, now)? != next {
        return Ok(None);
    }
    Ok(Some(globals(after, next)))
}

/// A source C19 collection member weapon change requires an additional
/// owner profile refresh even when the existing hero's power is unchanged.
/// This describes a pure post-save projection only: no host dispatch,
/// notification, account initialization, equipment authorization or save.
#[derive(Debug, PartialEq)]
pub enum CollectibleWeaponProjection {
    ProfileOnly,
    HeroPowerAndProfile(Value),
}

pub fn warm_owned_collectible_weapon_change(
    before: &NativeAccountSnapshot,
    after: &NativeAccountSnapshot,
    cache: &AdventureSession,
    now: i64,
) -> Result<Option<CollectibleWeaponProjection>, StoreError> {
    let Some((prior, current)) = consecutive_owner_rows(before, after, cache.owner) else {
        return Ok(None);
    };
    if !collectible_weapon_changed(prior, current, now)? {
        return Ok(None);
    }
    let Some(globals) = warm_owned_hero_projection(before, after, cache, now, true)? else {
        return Ok(None);
    };
    let mut projected = after.clone();
    projected.globals = globals;
    // Publication also refreshes source challenges; this component only
    // describes the fully warm case where there is nothing else to update.
    if warm_owner_overview(&projected, current, cache, now)?.is_none() {
        return Ok(None);
    }
    Ok(Some(if projected.globals == after.globals {
        CollectibleWeaponProjection::ProfileOnly
    } else {
        CollectibleWeaponProjection::HeroPowerAndProfile(projected.globals)
    }))
}

fn collectible_weapon_changed(
    prior: &CharacterRecord,
    current: &CharacterRecord,
    now: i64,
) -> Result<bool, StoreError> {
    Ok(crate::adventure::collectible(current)?
        && crate::adventure::collection_weapon(prior, now)?
            != crate::adventure::collection_weapon(current, now)?)
}

fn unchanged_existing_hero(
    old: &AradAccountState,
    synchronized: &AradAccountState,
    owner: u16,
) -> bool {
    owner != 0
        && old
            .roster
            .heroes
            .iter()
            .filter(|hero| hero.id == i32::from(owner))
            .count()
            == 1
        && old == synchronized
}

fn consecutive_owner_rows<'a>(
    before: &'a NativeAccountSnapshot,
    after: &'a NativeAccountSnapshot,
    id: u16,
) -> Option<(&'a CharacterRecord, &'a CharacterRecord)> {
    if before.account.id != after.account.id
        || before.account.created != after.account.created
        || before.account.password_hash != after.account.password_hash
        || before.account.other != after.account.other
        || before.globals != after.globals
        || before.revision.checked_add(1) != Some(after.revision)
        || before.characters.len() != after.characters.len()
        || before
            .characters
            .iter()
            .any(|r| r.account_id != before.account.id)
        || after
            .characters
            .iter()
            .any(|r| r.account_id != after.account.id)
    {
        return None;
    }
    let prior: Vec<_> = before.characters.iter().filter(|r| r.id == id).collect();
    let current: Vec<_> = after.characters.iter().filter(|r| r.id == id).collect();
    let ([prior], [current]) = (prior.as_slice(), current.as_slice()) else {
        return None;
    };
    // The ordinary warehouse/wear operation owns the character transaction.
    // Do not allow a different roster, header, job, or specialization here.
    let mut expected = (**prior).clone();
    expected.state_json.clone_from(&current.state_json);
    if &expected != *current
        || before
            .characters
            .iter()
            .zip(&after.characters)
            .any(|(a, b)| a.id != b.id || (a.id != id && a != b))
    {
        return None;
    }
    Some((*prior, *current))
}

fn exact_existing_hero_power(
    old: &AradAccountState,
    synchronized: &AradAccountState,
    owner: u16,
) -> Option<AradAccountState> {
    let owner = i32::from(owner);
    if owner == 0
        || old
            .roster
            .heroes
            .iter()
            .filter(|hero| hero.id == owner)
            .count()
            != 1
        || synchronized
            .roster
            .heroes
            .iter()
            .filter(|hero| hero.id == owner)
            .count()
            != 1
    {
        return None;
    }
    let mut expected = old.clone();
    let old_hero = expected
        .roster
        .heroes
        .iter_mut()
        .find(|hero| hero.id == owner)?;
    let new_hero = synchronized
        .roster
        .heroes
        .iter()
        .find(|hero| hero.id == owner)?;
    if old_hero.base_power == new_hero.base_power {
        return None;
    }
    old_hero.base_power = new_hero.base_power;
    (&expected == synchronized).then_some(expected)
}

#[cfg(test)]
mod warm_hero_power_tests {
    use super::*;
    use crate::arad_state::AradUnit;

    // This fixture has no warm account data, inventory or equipment. It
    // tests only the physical pairing precondition, not C19 qualification.
    #[test]
    fn consecutive_owner_scope_rejects_unrelated_physical_changes() {
        use crate::store::AccountRecord;
        use std::collections::BTreeMap;
        let role = |id, slot| CharacterRecord {
            id,
            account_id: "hero-scope-fixture".into(),
            slot,
            favorite_slot: 0,
            name: "fixture".into(),
            level: 1,
            job: 0,
            state_json: "{}".into(),
            other: BTreeMap::new(),
        };
        let old = NativeAccountSnapshot {
            revision: 5,
            globals: json!({}),
            account: AccountRecord {
                id: "hero-scope-fixture".into(),
                created: 0,
                password_hash: None,
                other: BTreeMap::new(),
            },
            characters: vec![role(1, 0), role(2, 1)],
        };
        let mut next = old.clone();
        next.revision += 1;
        next.characters[0].state_json = json!({"fixture": true}).to_string();
        assert!(consecutive_owner_rows(&old, &next, 1).is_some());
        let mut wrong = next.clone();
        wrong.account.id = "unrelated-fixture".into();
        assert!(consecutive_owner_rows(&old, &wrong, 1).is_none());
        let mut wrong = next.clone();
        wrong.characters[0].account_id = "unrelated-fixture".into();
        assert!(consecutive_owner_rows(&old, &wrong, 1).is_none());
        let mut wrong = next.clone();
        wrong.characters[1].state_json = json!({"unrelated": true}).to_string();
        assert!(consecutive_owner_rows(&old, &wrong, 1).is_none());
        let mut wrong = next.clone();
        wrong.revision += 1;
        assert!(consecutive_owner_rows(&old, &wrong, 1).is_none());
        let mut wrong = next.clone();
        wrong.characters[0].name = "changed".into();
        assert!(consecutive_owner_rows(&old, &wrong, 1).is_none());
        let mut wrong = next.clone();
        wrong.globals = json!({"unrelated": true});
        assert!(consecutive_owner_rows(&old, &wrong, 1).is_none());
        let mut wrong_before = old.clone();
        let mut wrong_after = next.clone();
        wrong_before.characters.push(role(1, 2));
        wrong_after.characters.push(role(1, 2));
        assert!(consecutive_owner_rows(&wrong_before, &wrong_after, 1).is_none());
        assert!(consecutive_owner_rows(&old, &next, 3).is_none());
    }

    #[test]
    fn collectible_weapon_projection_requires_the_actual_effective_member_weapon() {
        use std::collections::BTreeMap;
        let now = 1_800_000_000i64;
        // Pure historical display records only; no actual role, grant or
        // specialization transaction is constructed.
        let make = |level, job, grow, item, end| CharacterRecord {
            id: 1,
            account_id: "collection-projection-fixture".into(),
            slot: 0,
            favorite_slot: 0,
            name: "Local".into(),
            level,
            job,
            state_json: json!({
                "grow_type": grow,
                "equipment": [[11, item]],
                "equipment_craft": {"65547": {"Item": item, "GrowthUntil": end}}
            })
            .to_string(),
            other: BTreeMap::new(),
        };
        let prior = make(90, 0, 0x21, 10, now + 1);
        let current = make(90, 0, 0x21, 11, now + 1);
        assert!(collectible_weapon_changed(&prior, &current, now).unwrap());
        assert!(!collectible_weapon_changed(&prior, &prior, now).unwrap());
        assert!(collectible_weapon_changed(&prior, &make(90, 0, 0x21, 10, now), now).unwrap());
        assert!(
            !collectible_weapon_changed(
                &make(90, 0, 0x21, 10, now),
                &make(90, 0, 0x21, 11, now),
                now
            )
            .unwrap()
        );
        for rejected in [
            make(89, 0, 0x21, 11, now + 1),
            make(90, 0, 0x11, 11, now + 1),
            make(90, 1, 0x25, 11, now + 1),
            make(90, 0, 0x20, 11, now + 1),
        ] {
            assert!(!collectible_weapon_changed(&prior, &rejected, now).unwrap());
        }
        assert!(
            collectible_weapon_changed(
                &make(90, 9, 0x20, 10, now + 1),
                &make(90, 9, 0x20, 11, now + 1),
                now
            )
            .unwrap()
        );
    }

    #[test]
    fn existing_hero_power_only() {
        let mut old = AradAccountState::default();
        old.roster.heroes = vec![
            AradUnit {
                id: 1,
                grade: 5,
                base_power: 10,
                ..AradUnit::default()
            },
            AradUnit {
                id: 2,
                grade: 5,
                base_power: 20,
                ..AradUnit::default()
            },
        ];
        let mut changed = old.clone();
        changed.roster.heroes[0].base_power = 15;
        assert_eq!(
            exact_existing_hero_power(&old, &changed, 1),
            Some(changed.clone())
        );
        assert_eq!(exact_existing_hero_power(&old, &old, 1), None);
        assert!(unchanged_existing_hero(&old, &old, 1));
        assert!(!unchanged_existing_hero(&old, &old, 0));
        assert!(!unchanged_existing_hero(&old, &old, 3));
        assert!(!unchanged_existing_hero(&old, &changed, 1));
        assert_eq!(exact_existing_hero_power(&old, &changed, 2), None);
        let mut other = changed.clone();
        other.roster.heroes[1].base_power += 1;
        assert_eq!(exact_existing_hero_power(&old, &other, 1), None);
        let mut extra = changed.clone();
        extra.roster.capsules += 1;
        assert_eq!(exact_existing_hero_power(&old, &extra, 1), None);
        let mut duplicate = changed.clone();
        duplicate
            .roster
            .heroes
            .push(changed.roster.heroes[0].clone());
        assert_eq!(exact_existing_hero_power(&old, &duplicate, 1), None);
        assert!(!unchanged_existing_hero(&duplicate, &duplicate, 1));
        let mut missing = old.clone();
        missing.roster.heroes.remove(0);
        assert_eq!(exact_existing_hero_power(&missing, &changed, 1), None);
        assert_eq!(old.roster.heroes[0].base_power, 10);
    }
}

/// The warm, already initialized owner UI only. A source C1395 can also
/// flush mail, refresh login/challenges, initialize and advance Arad, or
/// claim an award. Those paths are deliberately not admitted here.
pub fn warm_owner_overview(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    cache: &AdventureSession,
    now: i64,
) -> Result<Option<Vec<EntryPacket>>, StoreError> {
    warm_owner_overview_inner(snapshot, row, cache, now, false)
}

fn warm_owner_overview_coin_operations(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    cache: &AdventureSession,
    now: i64,
) -> Result<Option<Vec<EntryPacket>>, StoreError> {
    warm_owner_overview_inner(snapshot, row, cache, now, true)
}

fn warm_owner_overview_inner(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    cache: &AdventureSession,
    now: i64,
    allow_coin_milestones: bool,
) -> Result<Option<Vec<EntryPacket>>, StoreError> {
    let today = crate::journey::service_day(now)?;
    let Some(physical) = snapshot.characters.iter().find(|r| r.id == row.id) else {
        return Ok(None);
    };
    if row.account_id != snapshot.account.id
        || physical.account_id != row.account_id
        || physical.level != row.level
        || cache.owner != row.id
        || cache.day != today
        || !crate::ordinary3_card_session::selected_matches_current(snapshot, row)?
    {
        return Ok(None);
    }
    // Source checks these raw queue names before opening the page. Also reject
    // their parsed presence, so escaped legacy keys cannot bypass the guard.
    for key in [
        "pending_arad_conquest_mail",
        "pending_adventure_weekly_mail",
        "pending_title_section_mail",
    ] {
        if physical.state_json.contains(key)
            || row.state_json.contains(key)
            || physical.state()?.get(key).is_some()
            || row.state()?.get(key).is_some()
        {
            return Ok(None);
        }
    }
    let Some(previous) = account(snapshot) else {
        return Ok(None);
    };
    let data = normalized_account(Some(previous), now)?;
    if data["LoginDay"].as_i64() != Some(i64::from(today)) {
        return Ok(None);
    }
    let arad = AradAccountState::read_native(data["AradState"].as_str())?;
    // Campaign day is the source's separate Unix service-day index. Verify
    // both periods before running its pure planner, which would otherwise draw.
    let campaign_day =
        i32::try_from(now.checked_add(7200).ok_or(StoreError::InvalidRecord)? / 86400)
            .map_err(|_| StoreError::InvalidRecord)?;
    if arad.campaign.day != campaign_day
        || arad.campaign.week != campaign_day / 7
        || !arad.campaign.runs.is_empty()
        || arad.campaign.rest_until.values().any(|&end| end > 0)
        || arad_globals(snapshot, now, None)? != snapshot.globals
    {
        return Ok(None);
    }
    let catalog = ChallengeCatalog::pinned()?;
    let plan = catalog.refresh_roster(snapshot, now, AradCatalog::pinned()?)?;
    let pending = if allow_coin_milestones {
        catalog.has_unclaimed_outside_coin_milestones(&plan.account)?
    } else {
        catalog.has_unclaimed_completed(&plan.account)?
    };
    if plan.changed || pending {
        return Ok(None);
    }
    let challenge = catalog.notification1763(&data, false)?;
    let next = AdventureSession::from_snapshot(snapshot, row.id, now)?;
    if next.progress != cache.progress
        || next.challenges != cache.challenges
        || next.mastery_level != cache.mastery_level
        || next.last_mastery_experience != cache.last_mastery_experience
        || challenge != cache.challenges
    {
        return Ok(None);
    }
    let mut packets = arad_packets(snapshot, now)?;
    // opening:true replaces the complete owner challenge page even if no
    // challenge changed. The unchanged HUD means no extra material or level
    // publication; reply:true opens the actual client panel.
    packets.push(packet(1763, challenge));
    let profile = NativeAdventureProfile::from_snapshot(snapshot, now)?;
    packets.push(EntryPacket {
        class: 1,
        opcode: 1395,
        body: profile.info_body(row.id, true)?,
        compressed: false,
    });
    Ok(Some(packets))
}

/// Source ordinary Arad skill edit restricted to the already-initialized
/// owner state. Each command works on a copy and changes only this account.
fn arad_skill_points(body: &[u8], saved: [i32; 4], team_level: i32) -> Option<[i32; 4]> {
    if !matches!(body.len(), 6 | 8) {
        return None;
    }
    let skill = u32::from_le_bytes(body[..4].try_into().ok()?);
    if skill == 4 && u16::from_le_bytes(body[4..6].try_into().ok()?) == 0 {
        return Some([0; 4]);
    }
    if skill >= 4 || body.len() != 8 {
        return None;
    }
    let points = i32::from_le_bytes(body[4..8].try_into().ok()?);
    if !(0..=40).contains(&points) {
        return None;
    }
    let mut next = saved;
    next[skill as usize] = points;
    let total = next.iter().try_fold(0i32, |sum, n| sum.checked_add(*n))?;
    (total <= team_level).then_some(next)
}

/// A dual warm preference edit may change only the exact Arad skill or
/// preset state already supported by the solitary path. Validate the same
/// deterministic candidate before SQL; refuse any normalization, challenge
/// progress, reward, resource or account field difference.
pub(crate) fn warm_shared_preference_safe(
    snapshot: &NativeAccountSnapshot,
    cache: &AdventureSession,
    opcode: u16,
    body: &[u8],
    now: i64,
) -> Result<bool, StoreError> {
    let previous = account(snapshot).ok_or(StoreError::InvalidRecord)?;
    let data = normalized_account(Some(previous), now)?;
    let mut state = AradAccountState::read_native(data["AradState"].as_str())?;
    match opcode {
        1795 => {
            let Some(points) =
                arad_skill_points(body, state.skills, i32::from(cache.progress.level))
            else {
                return Ok(false);
            };
            state.skills = points;
        }
        1798 | 1799 => {
            let Some(edited) =
                crate::arad_roster::preset_edit(&state, opcode, body, AradCatalog::pinned()?)?
            else {
                return Ok(false);
            };
            state = edited;
        }
        _ => return Ok(false),
    }
    let updated = json!(state.write_native()?);
    let mut proposed = data;
    proposed["AradState"] = updated.clone();
    let mut expected = previous.clone();
    expected["AradState"] = updated;
    Ok(account_challenges(Some(previous), &proposed, now)? == expected)
}

pub struct PreparedWarmAradSkillEdit {
    pub snapshot: NativeAccountSnapshot,
    pub notification: EntryPacket,
    pub acknowledgement: EntryPacket,
}

/// Reuse the verified warm owner state to exclude unrelated login, campaign,
/// queue, challenge or reward changes. An unchanged valid edit/reset succeeds
/// without another storage write. The packet is published only after saving.
pub fn warm_arad_skill_edit(
    store: &NativeMysqlStore,
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    cache: &AdventureSession,
    body: &[u8],
    now: i64,
) -> Result<Option<PreparedWarmAradSkillEdit>, StoreError> {
    if warm_owner_overview(snapshot, row, cache, now)?.is_none() {
        return Ok(None);
    }
    let previous = account(snapshot).ok_or(StoreError::InvalidRecord)?;
    let data = normalized_account(Some(previous), now)?;
    let mut state = AradAccountState::read_native(data["AradState"].as_str())?;
    let level = i32::from(cache.progress.level);
    let Some(points) = arad_skill_points(body, state.skills, level) else {
        return Ok(None);
    };
    state.skills = points;
    let mut next_data = data;
    next_data["AradState"] = json!(state.write_native()?);
    next_data = account_challenges(Some(previous), &next_data, now)?;
    let next = globals(snapshot, next_data);
    let physical = snapshot
        .characters
        .iter()
        .find(|r| r.id == row.id && r.account_id == row.account_id)
        .ok_or(StoreError::InvalidRecord)?;
    let notification = packet(
        1878,
        AradOverview {
            state: &state,
            characters: &snapshot.characters,
            team_level: level,
            team_coins: cache.progress.coins,
            today: crate::journey::service_day(now)?,
            region: 0,
        }
        .skills()?,
    );
    let mut body_ack = vec![1];
    body_ack.extend_from_slice(&body[..4]);
    let saved = store.save_ordinary3_adventure(snapshot, physical, &next)?;
    Ok(Some(PreparedWarmAradSkillEdit {
        snapshot: saved.snapshot,
        notification,
        acknowledgement: EntryPacket {
            class: 1,
            opcode: 1795,
            body: body_ack,
            compressed: false,
        },
    }))
}

#[cfg(test)]
mod warm_arad_skill_tests {
    use super::*;
    fn edit(skill: u32, points: i32) -> [u8; 8] {
        let mut body = [0; 8];
        body[..4].copy_from_slice(&skill.to_le_bytes());
        body[4..].copy_from_slice(&points.to_le_bytes());
        body
    }
    #[test]
    fn source_skill_set_reset_and_invalid_values() {
        assert_eq!(
            arad_skill_points(&edit(0, 2), [0; 4], 3),
            Some([2, 0, 0, 0])
        );
        assert_eq!(
            arad_skill_points(&edit(1, 1), [2, 0, 0, 0], 3),
            Some([2, 1, 0, 0])
        );
        assert_eq!(arad_skill_points(&edit(1, 2), [2, 0, 0, 0], 3), None);
        assert_eq!(arad_skill_points(&edit(0, -1), [0; 4], 40), None);
        assert_eq!(arad_skill_points(&edit(0, 41), [0; 4], 40), None);
        assert_eq!(arad_skill_points(&edit(5, 0), [0; 4], 40), None);
        assert_eq!(arad_skill_points(&edit(0, 2)[..6], [0; 4], 40), None);
        assert_eq!(arad_skill_points(&edit(4, 1)[..6], [2, 0, 0, 0], 3), None);
        assert_eq!(
            arad_skill_points(&edit(4, 0)[..6], [2, 1, 0, 0], 3),
            Some([0; 4])
        );
        assert_eq!(
            arad_skill_points(&edit(4, 65536), [2, 1, 0, 0], 3),
            Some([0; 4])
        );
    }
}

pub struct PreparedWarmAradPresetEdit {
    pub snapshot: NativeAccountSnapshot,
    pub notification: EntryPacket,
    pub acknowledgement: EntryPacket,
}

/// Like the skill editor, reuse the verified warm owner account and preserve
/// all unrelated storage. The source emits the new preset view before ACK.
pub fn warm_arad_preset_edit(
    store: &NativeMysqlStore,
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    cache: &AdventureSession,
    opcode: u16,
    body: &[u8],
    now: i64,
) -> Result<Option<PreparedWarmAradPresetEdit>, StoreError> {
    if warm_owner_overview(snapshot, row, cache, now)?.is_none() {
        return Ok(None);
    }
    let previous = account(snapshot).ok_or(StoreError::InvalidRecord)?;
    let data = normalized_account(Some(previous), now)?;
    let state = AradAccountState::read_native(data["AradState"].as_str())?;
    let Some(state) =
        crate::arad_roster::preset_edit(&state, opcode, body, AradCatalog::pinned()?)?
    else {
        return Ok(None);
    };
    let mut next_data = data;
    next_data["AradState"] = json!(state.write_native()?);
    next_data = account_challenges(Some(previous), &next_data, now)?;
    let next = globals(snapshot, next_data);
    let physical = snapshot
        .characters
        .iter()
        .find(|r| r.id == row.id && r.account_id == row.account_id)
        .ok_or(StoreError::InvalidRecord)?;
    let notification = packet(
        1879,
        AradOverview {
            state: &state,
            characters: &snapshot.characters,
            team_level: i32::from(cache.progress.level),
            team_coins: cache.progress.coins,
            today: crate::journey::service_day(now)?,
            region: 0,
        }
        .presets()?,
    );
    let saved = store.save_ordinary3_adventure(snapshot, physical, &next)?;
    Ok(Some(PreparedWarmAradPresetEdit {
        snapshot: saved.snapshot,
        notification,
        acknowledgement: EntryPacket {
            class: 1,
            opcode,
            body: vec![1],
            compressed: false,
        },
    }))
}

/// Source NoteAdventureLogin, complete favor list, PublishAdventure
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
    let favor = crate::npc_favor::body(row, now).map_err(|e| fault(Stage::Favor, e))?;
    publish(Stage::Favor, state, &[packet(733, favor)]).map_err(|e| fault(Stage::Favor, e))?;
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
