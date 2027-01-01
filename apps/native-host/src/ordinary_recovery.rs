//! Original ordinary C44 validated bag use. Recovery consumes its held stack;
//! Alice perfume only acknowledges the existing holding and updates its own
//! runtime cooldown. Neither path fabricates HP, quest or APC effects.
use crate::{
    store::{
        CharacterRecord, NativeAccountSnapshot, NativeMysqlStore, PreparedSessionCommand,
        StoreError,
    },
    town_entry::EntryPacket,
};
use dof100_domain::native_alice_perfume_rule::{
    ALICE_PERFUME, ObservedPerfumeHolding, PerfumeObservation, PerfumeRole, PerfumeWindow,
    observe_alice_perfume,
};
use serde_json::Value;
use std::collections::BTreeMap;

#[derive(Clone, Copy)]
pub(crate) struct Request {
    slot: u16,
    instance: u32,
    item: u32,
}
/// The original accepted C42 clears PotionReadyAt when returning to Town.
/// This map holds only the original ordinary potion groups and perfume key.
/// No rejected response or unrelated phase transition may reset it.
pub(crate) fn clear_after_ordinary_exit(
    ready: &mut BTreeMap<i64, i64>,
    phase: &str,
    packets: &[EntryPacket],
) {
    if phase == "Town"
        && packets
            .iter()
            .any(|p| p.class == 1 && p.opcode == 42 && p.body.first() == Some(&1))
    {
        ready.clear();
    }
}
fn rule(item: u32) -> Option<(u8, i64)> {
    match item {
        8474 => Some((1, 0)),
        1107 => Some((6, 0)),
        1113 => Some((6, 1)),
        8 => Some((1, 2)),
        // Fixed ExpertSupplies.Pvf ordinary alchemy medicines only. All four
        // have the original 10-second, nonpersistent, no-title rule. The
        // existing use path neither creates a product nor server HP/MP.
        1110 => Some((36, 0)),
        1111 => Some((46, 0)),
        1116 => Some((36, 1)),
        1117 => Some((46, 1)),
        // Permanent ordinary Remy from the fixed source declaration. This
        // only admits use of the same already-held stack, never acquisition.
        2660671 => {
            use dof100_domain::native_regular_potion_metadata::{
                PotionSourceDeclaration, potion_source_declaration,
            };
            match potion_source_declaration(item)? {
                PotionSourceDeclaration::Regular(row)
                    if row.minimum_level == 1
                        && row.delay_ms == 10000
                        && row.timer_key == 2
                        && !row.keep
                        && row.title == 0
                        && row.second_title == 0 =>
                {
                    Some((1, 2))
                }
                _ => None,
            }
        }
        // Source-guaranteed ordinary gold-shop snake skewer, already
        // available through the level_gold_shop purchase path. No new
        // acquisition, persistent buff, title or special action.
        10305900 => {
            use dof100_domain::native_regular_potion_metadata::{
                PotionSourceDeclaration, potion_source_declaration,
            };
            match potion_source_declaration(item)? {
                PotionSourceDeclaration::Regular(row)
                    if row.minimum_level == 1
                        && row.delay_ms == 10000
                        && row.timer_key == 10
                        && !row.keep
                        && row.title == 0
                        && row.second_title == 0 =>
                {
                    Some((1, 10))
                }
                _ => None,
            }
        }
        _ => None,
    }
}
// Exact ordinary Seria gold-shop consumables with no RegularPotions or
// ExpertSupplies declaration. C# UseBagConsumable calls RemoveBagItems
// with potion=null for these four rows. Never treat arbitrary missing
// declarations as generic-use authority.
pub(crate) fn seria_plain(item: u32) -> bool {
    matches!(item, 1106 | 1112 | 1108 | 1114)
        && dof100_domain::native_regular_potion_metadata::potion_source_declaration(item).is_none()
}

// Exact original NPC5/shop5 ordinary held items. Source-only #473
// actually purchased and used all twelve, with no timer, title or other
// effect. The ordinary 6011 and other missing declarations stay excluded.
pub(crate) fn level_gold_plain(item: u32) -> bool {
    matches!(
        item,
        6001 | 6002 | 6003 | 6004 | 6005 | 6006 | 6007 | 6008 | 6009 | 6010 | 6012 | 6013
    ) && dof100_domain::native_regular_potion_metadata::potion_source_declaration(item).is_none()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum UseRule {
    Timed { minimum_level: u8, group: i64 },
    SeriaPlain,
    LevelGoldPlain,
}
pub(crate) fn jar_recovery(item: u32) -> bool {
    matches!(item, 490703929 | 2660672) && crate::campaign86::k_profile()
}
fn use_rule(item: u32) -> Option<UseRule> {
    // The jar's blessing uses its own 30s timer, the toy shares Remy's
    // 10s timer. Native PVF applies healing/status effects after the ACK.
    if jar_recovery(item) {
        return Some(UseRule::Timed {
            minimum_level: 1,
            group: if item == 490703929 { 60 } else { 2 },
        });
    }
    if let Some((minimum_level, group)) = rule(item) {
        return Some(UseRule::Timed {
            minimum_level,
            group,
        });
    }
    if seria_plain(item) {
        return Some(UseRule::SeriaPlain);
    }
    level_gold_plain(item).then_some(UseRule::LevelGoldPlain)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum UseDeadline {
    Untimed,
    Timed { group: i64, until: i64 },
}
fn use_deadline(rule: UseRule, ready: &BTreeMap<i64, i64>, tick: i64) -> Option<UseDeadline> {
    match rule {
        UseRule::SeriaPlain | UseRule::LevelGoldPlain => Some(UseDeadline::Untimed),
        UseRule::Timed { group, .. } => Some(UseDeadline::Timed {
            group,
            until: next_ordinary_deadline(ready, group, tick)?,
        }),
    }
}
impl UseDeadline {
    fn commit<T>(
        self,
        ready: &mut BTreeMap<i64, i64>,
        save: impl FnOnce() -> Result<T, StoreError>,
    ) -> Result<T, StoreError> {
        match self {
            Self::Untimed => save(),
            Self::Timed { group, until } => {
                commit_with_ordinary_deadline(ready, group, until, save)
            }
        }
    }
}

fn parse_existing_main_use(body: &[u8]) -> Option<Request> {
    let (slot_at, instance_at, item_at) = match body.len() {
        10 => (0, 2, 6),
        15 if body[2] == 0 => (0, 3, 7),
        _ => return None,
    };
    let request = Request {
        slot: u16::from_le_bytes(body.get(slot_at..slot_at + 2)?.try_into().ok()?),
        instance: u32::from_le_bytes(body.get(instance_at..instance_at + 4)?.try_into().ok()?),
        item: u32::from_le_bytes(body.get(item_at..item_at + 4)?.try_into().ok()?),
    };
    Some(request)
}
pub(crate) fn parse(body: &[u8]) -> Option<Request> {
    let request = parse_existing_main_use(body)?;
    use_rule(request.item)?;
    Some(request)
}
pub(crate) fn parse_perfume(body: &[u8]) -> Option<Request> {
    let request = parse_existing_main_use(body)?;
    (request.item == ALICE_PERFUME).then_some(request)
}
fn packet(class: u8, opcode: u16, body: Vec<u8>) -> EntryPacket {
    EntryPacket {
        class,
        opcode,
        body,
        compressed: false,
    }
}
fn plan(
    row: &CharacterRecord,
    r: Request,
    now: i64,
) -> Result<Option<(CharacterRecord, i64)>, StoreError> {
    let Some(use_rule) = use_rule(r.item) else {
        return Ok(None);
    };
    if matches!(use_rule, UseRule::Timed { minimum_level, .. } if row.level < minimum_level) {
        return Ok(None);
    }
    let before = row.state()?;
    let mut state = before.clone();
    let mut bag = crate::tutorial_flags::inventory(&state, now);
    let slot = i32::from(r.slot);
    if bag.iter().filter(|v| v.0 == slot).count() != 1 {
        return Ok(None);
    }
    let Some(at) = bag
        .iter()
        .position(|v| v.0 == slot && v.1 == i64::from(r.item))
    else {
        return Ok(None);
    };
    let stack = bag[at];
    if !crate::main_bag_moves::ordinary_recovery_consumption_safe(&state, stack) {
        return Ok(None);
    }
    let remaining = stack.2 - 1;
    if remaining == 0 {
        bag.remove(at);
        if !crate::tutorial_flags::clear_position(&mut state, &before, slot, false, now) {
            return Ok(None);
        }
    } else {
        bag[at].2 = remaining;
    }
    let next = crate::period_inventory::write_effective_inventory(&state, &bag, now)?;
    // Do not rewrite unrelated raw period records or opaque attributes in
    // this narrow ordinary scope. Source canonical inventory order is kept.
    let other = |mut value: Value| {
        if let Some(root) = value.as_object_mut() {
            root.remove("inventory");
        }
        value
    };
    if other(before.clone()) != other(next.clone()) {
        return Ok(None);
    }
    // Reject if the source-effective writer would change unrelated raw rows.
    let raw: Vec<Value> = before["inventory"].as_array().map_or_else(Vec::new, |v| {
        v.iter()
            .filter(|r| r.get(0).and_then(Value::as_i64) != Some(i64::from(slot)))
            .cloned()
            .collect()
    });
    let next_raw: Vec<Value> = next["inventory"].as_array().map_or_else(Vec::new, |v| {
        v.iter()
            .filter(|r| r.get(0).and_then(Value::as_i64) != Some(i64::from(slot)))
            .cloned()
            .collect()
    });
    let mut raw = raw;
    let mut next_raw = next_raw;
    raw.sort_by_key(|v| v.get(0).and_then(Value::as_i64));
    next_raw.sort_by_key(|v| v.get(0).and_then(Value::as_i64));
    if raw != next_raw {
        return Ok(None);
    }
    let mut row = row.clone();
    row.state_json = next.to_string();
    Ok(Some((row, remaining)))
}
pub(crate) struct Context {
    pub current: bool,
    pub legal: bool,
    pub now: i64,
    pub tick: i64,
    pub fixed_revision: Option<i64>,
}
pub(crate) struct Outcome {
    pub prepared: Option<PreparedSessionCommand>,
    pub packets: Vec<EntryPacket>,
}
fn denied(r: Request) -> Outcome {
    Outcome {
        prepared: None,
        packets: vec![packet(1, 44, {
            let mut fail = vec![0, 20, 0, 0];
            fail.extend(r.instance.to_le_bytes());
            fail.extend(r.item.to_le_bytes());
            fail
        })],
    }
}

/// Current selected native identity is compared directly with the existing
/// session binding. There is no synthetic domain-ID mapping or authorization.
pub(crate) struct PerfumeContext<'a> {
    pub current: bool,
    pub dungeon_role: Option<PerfumeRole<&'a str, u16>>,
    pub ordinary_dungeon: bool,
    pub alive: bool,
    pub settlement_started: bool,
    pub now: i64,
    pub tick: i64,
    pub fixed_revision: Option<i64>,
}

fn plan_perfume(
    snapshot: &NativeAccountSnapshot,
    selected: &CharacterRecord,
    r: Request,
    c: &PerfumeContext<'_>,
    ready: &BTreeMap<i64, i64>,
) -> Result<Option<(PerfumeWindow, Vec<EntryPacket>)>, StoreError> {
    if r.item != ALICE_PERFUME
        || !c.current
        || !c.ordinary_dungeon
        || !c.alive
        || c.settlement_started
        || selected.id == 0
        || selected.account_id.is_empty()
        || snapshot.account.id != selected.account_id
    {
        return Ok(None);
    }
    // A real initialized Version1 zero balance has no source view revision
    // (ViewRevision returns null). None alone is not proof of that state:
    // a missing or blocked pool is never admitted. The existing exact
    // fixed_view_revision equality below still validates the version,
    // revision and all twelve counts, including nonzero revisions.
    if c.fixed_revision.is_none()
        && (snapshot
            .globals
            .get("AccountFixedMaterials")
            .and_then(Value::as_object)
            .and_then(|pools| pools.get(&selected.account_id))
            .is_none()
            || crate::legacy_fixed::blocked(&snapshot.globals, &selected.account_id)
            || snapshot
                .globals
                .get("AccountFixedMaterialBlocks")
                .is_some_and(|value| !value.is_null() && !value.is_object()))
    {
        return Ok(None);
    }
    let role = PerfumeRole {
        account: selected.account_id.as_str(),
        character: selected.id,
    };
    if c.dungeon_role != Some(role) {
        return Ok(None);
    }
    let mut owned = snapshot
        .characters
        .iter()
        .filter(|v| v.id == selected.id && v.account_id == selected.account_id);
    let Some(physical) = owned.next() else {
        return Ok(None);
    };
    let runtime = if selected.state_json == physical.state_json {
        crate::selection_switch::source_selected_runtime(snapshot, selected)?
    } else {
        selected.clone()
    };
    if owned.next().is_some()
        || crate::selection_switch::source_selected_physical(snapshot, &runtime)? != *physical
        || crate::selection_session::fixed_view_revision(snapshot, &selected.account_id)?
            != c.fixed_revision
    {
        return Ok(None);
    }
    let state = physical.state()?;
    let slot = i32::from(r.slot);
    let mut effective = crate::tutorial_flags::inventory(&state, c.now)
        .into_iter()
        .filter(|v| v.0 == slot);
    let Some(stack) = effective.next() else {
        return Ok(None);
    };
    if effective.next().is_some()
        || !crate::main_bag_moves::ordinary_perfume_holding_safe(&state, stack)
    {
        return Ok(None);
    }
    let Some(window) = observe_alice_perfume(
        PerfumeObservation {
            selected: Some(role),
            current_owner: Some(c.current),
            dungeon_role: c.dungeon_role,
            ordinary_dungeon: Some(c.ordinary_dungeon),
            alive: Some(c.alive),
            settlement_started: Some(c.settlement_started),
            held: Some(ObservedPerfumeHolding {
                role,
                item: r.item,
                count: stack.2,
                allowed_bag_position: Some(true),
                locked_in_bag: Some(false),
            }),
            monotonic_tick: Some(c.tick),
        },
        ready,
    ) else {
        return Ok(None);
    };
    // Original held-count refresh only. No inventory plan or durable save.
    let body = crate::ordinary3_pickup::item_update(&state, slot, i64::from(r.item), stack.2, 0)?;
    let mut ack = vec![1];
    ack.extend(r.slot.to_le_bytes());
    ack.push(0);
    ack.extend(r.instance.to_le_bytes());
    ack.extend(r.item.to_le_bytes());
    Ok(Some((
        window,
        vec![packet(1, 44, ack), packet(0, 14, body)],
    )))
}

pub(crate) fn execute_perfume(
    store: &NativeMysqlStore,
    selected: Option<&CharacterRecord>,
    r: Request,
    c: PerfumeContext<'_>,
    ready: &mut BTreeMap<i64, i64>,
) -> Result<Outcome, StoreError> {
    let Some(row) =
        selected.filter(|_| c.current && c.ordinary_dungeon && c.alive && !c.settlement_started)
    else {
        return Ok(denied(r));
    };
    let snapshot = store.account_snapshot(&row.account_id)?;
    match plan_perfume(&snapshot, row, r, &c, ready) {
        Ok(Some((window, packets))) => {
            ready.insert(window.timer_key, window.ready_at);
            Ok(Outcome {
                prepared: None,
                packets,
            })
        }
        Ok(None) | Err(StoreError::InvalidRecord | StoreError::RevisionConflict) => Ok(denied(r)),
        Err(error) => Err(error),
    }
}
// The existing host passes its own monotonic tick. Never start a group
// deadline for a rejected request or a failing durable character save.
fn next_ordinary_deadline(ready: &BTreeMap<i64, i64>, group: i64, tick: i64) -> Option<i64> {
    if ready.get(&group).is_some_and(|until| *until > tick) {
        return None;
    }
    tick.checked_add(if group == 60 { 30000 } else { 10000 })
}

fn commit_with_ordinary_deadline<T>(
    ready: &mut BTreeMap<i64, i64>,
    group: i64,
    deadline: i64,
    commit: impl FnOnce() -> Result<T, StoreError>,
) -> Result<T, StoreError> {
    let saved = commit()?;
    ready.insert(group, deadline);
    Ok(saved)
}

pub(crate) fn execute(
    store: &NativeMysqlStore,
    selected: Option<&CharacterRecord>,
    r: Request,
    c: Context,
    ready: &mut BTreeMap<i64, i64>,
) -> Result<Outcome, StoreError> {
    let deny = || denied(r);
    let Some(use_rule) = use_rule(r.item) else {
        return Ok(deny());
    };
    let Some(row) = selected.filter(|_| c.current && c.legal) else {
        return Ok(deny());
    };
    let Some(deadline) = use_deadline(use_rule, ready, c.tick) else {
        return Ok(deny());
    };
    let snapshot = store.account_snapshot(&row.account_id)?;
    let Some(physical) = snapshot
        .characters
        .iter()
        .find(|v| v.id == row.id && v.account_id == row.account_id)
    else {
        return Ok(deny());
    };
    let runtime = if row.state_json == physical.state_json {
        crate::selection_switch::source_selected_runtime(&snapshot, row)?
    } else {
        row.clone()
    };
    if crate::selection_switch::source_selected_physical(&snapshot, &runtime)
        .ok()
        .as_ref()
        != Some(physical)
        || crate::selection_session::fixed_view_revision(&snapshot, &row.account_id)?
            != c.fixed_revision
    {
        return Ok(deny());
    }
    let (plan, remaining) = match plan(&runtime, r, c.now) {
        Ok(Some(v)) => v,
        Ok(None) | Err(StoreError::InvalidRecord) => return Ok(deny()),
        Err(e) => return Err(e),
    };
    let next =
        crate::selection_switch::source_selected_physical(&snapshot, &plan).and_then(|next| {
            crate::selection_switch::commit_projection(&snapshot, physical, &next, c.now)
        })?;
    let item = if remaining == 0 {
        i64::from(u32::MAX)
    } else {
        i64::from(r.item)
    };
    let body = crate::ordinary3_pickup::item_update(
        &next.state()?,
        i32::from(r.slot),
        item,
        remaining,
        crate::repair_catalog::max_durability(
            u32::try_from(item).map_err(|_| StoreError::InvalidRecord)?,
        )?,
    )?;
    let saved = match deadline.commit(ready, || {
        store.save_native_character_no_cera_delta_stage(&snapshot, &next)
    }) {
        Ok(v) => v,
        Err(StoreError::Unavailable | StoreError::RevisionConflict | StoreError::InvalidRecord) => {
            return Ok(deny());
        }
        Err(e) => return Err(e),
    };
    let mut ack = vec![1];
    ack.extend(r.slot.to_le_bytes());
    ack.push(0);
    ack.extend(r.instance.to_le_bytes());
    ack.extend(r.item.to_le_bytes());
    Ok(Outcome {
        prepared: Some(saved),
        packets: vec![packet(1, 44, ack), packet(0, 14, body)],
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    fn row(level: u8, state: Value) -> CharacterRecord {
        CharacterRecord {
            id: 1,
            account_id: "unit-fixture".into(),
            slot: 0,
            name: "恢复".into(),
            level,
            job: 0,
            state_json: state.to_string(),
            favorite_slot: 0,
            other: BTreeMap::new(),
        }
    }
    #[test]
    fn existing_perfume_only_observes_same_owned_stack_and_individual_timer() {
        // Detached pure input: represents an existing legal holding, not
        // acquiring a quest item, entering a dungeon, or proving eligibility.
        let initial = row(30, json!({"inventory":[[65, ALICE_PERFUME, 2]],"gold":7}));
        let role = PerfumeRole {
            account: initial.account_id.as_str(),
            character: initial.id,
        };
        let snapshot = NativeAccountSnapshot {
            revision: 4,
            globals: json!({"AccountFixedMaterials":{
                "unit-fixture":{"Version":1,"Revision":3,"Counts":[0,0,0,0,0,0,0,0,0,0,0,0]}
            }}),
            account: crate::store::AccountRecord {
                id: initial.account_id.clone(),
                created: 1,
                password_hash: None,
                other: Default::default(),
            },
            characters: vec![initial.clone()],
        };
        let request = Request {
            slot: 65,
            instance: 1,
            item: ALICE_PERFUME,
        };
        let mut ready = BTreeMap::from([(0, 10000), (1, 20000)]);
        let context = || PerfumeContext {
            current: true,
            dungeon_role: Some(role),
            ordinary_dungeon: true,
            alive: true,
            settlement_started: false,
            now: 1_700_000_000,
            tick: 10,
            fixed_revision: Some(3),
        };
        let (window, replies) = plan_perfume(&snapshot, &initial, request, &context(), &ready)
            .unwrap()
            .unwrap();
        assert_eq!(window.timer_key, i64::from(ALICE_PERFUME).wrapping_neg());
        assert_eq!(window.ready_at, 1510);
        assert_eq!(replies.len(), 2);
        assert_eq!(
            (replies[0].class, replies[0].opcode, replies[0].body[0]),
            (1, 44, 1)
        );
        assert_eq!(
            replies[1].body,
            crate::ordinary3_pickup::item_update(
                &initial.state().unwrap(),
                65,
                i64::from(ALICE_PERFUME),
                2,
                0
            )
            .unwrap()
        );
        // The pure plan itself cannot change either inventory or timers.
        assert_eq!(ready, BTreeMap::from([(0, 10000), (1, 20000)]));
        assert_eq!(snapshot.characters, vec![initial.clone()]);
        // Same detached runtime map only; no real XP, quest or item change.
        ready.insert(window.timer_key, window.ready_at);
        let mut early = context();
        early.tick = 1509;
        assert!(
            plan_perfume(&snapshot, &initial, request, &early, &ready)
                .unwrap()
                .is_none()
        );
        early.tick = 1510;
        let (later, _) = plan_perfume(&snapshot, &initial, request, &early, &ready)
            .unwrap()
            .unwrap();
        assert_eq!(later.ready_at, 3010);
        assert_eq!((ready[&0], ready[&1]), (10000, 20000));
        for modified in [
            PerfumeContext {
                current: false,
                ..context()
            },
            PerfumeContext {
                dungeon_role: None,
                ..context()
            },
            PerfumeContext {
                dungeon_role: Some(PerfumeRole {
                    account: "other",
                    character: initial.id,
                }),
                ..context()
            },
            PerfumeContext {
                ordinary_dungeon: false,
                ..context()
            },
            PerfumeContext {
                alive: false,
                ..context()
            },
            PerfumeContext {
                settlement_started: true,
                ..context()
            },
            PerfumeContext {
                fixed_revision: None,
                ..context()
            },
            PerfumeContext {
                fixed_revision: Some(4),
                ..context()
            },
        ] {
            assert!(
                plan_perfume(&snapshot, &initial, request, &modified, &BTreeMap::new())
                    .unwrap()
                    .is_none()
            );
        }
        for inventory in [
            json!([]),
            json!([[65, 8474, 2]]),
            json!([[65, ALICE_PERFUME, 0]]),
            json!([[65, ALICE_PERFUME, 2], [65, ALICE_PERFUME, 1]]),
        ] {
            let altered = row(30, json!({"inventory":inventory}));
            let mut own = snapshot.clone();
            own.characters[0] = altered.clone();
            assert!(
                plan_perfume(&own, &altered, request, &context(), &BTreeMap::new())
                    .unwrap()
                    .is_none()
            );
        }
        let locked = row(
            30,
            json!({"inventory":[[65, ALICE_PERFUME, 2]],"inventory_locks":{"65":true}}),
        );
        let mut own = snapshot.clone();
        own.characters[0] = locked.clone();
        assert!(
            plan_perfume(&own, &locked, request, &context(), &BTreeMap::new())
                .unwrap()
                .is_none()
        );
        let mut stale = initial.clone();
        stale.name = "stale".into();
        assert!(
            plan_perfume(&snapshot, &stale, request, &context(), &BTreeMap::new())
                .unwrap()
                .is_none()
        );
        assert!(
            plan_perfume(
                &snapshot,
                &initial,
                Request {
                    slot: 177,
                    ..request
                },
                &context(),
                &BTreeMap::new()
            )
            .unwrap()
            .is_none()
        );
    }

    #[test]
    #[ignore = "requires private K/L profile"]
    fn starter86_blessing_and_toy_use_separate_pvf_timers() {
        let blessing = use_rule(490703929).unwrap();
        let toy = use_rule(2660672).unwrap();
        assert_eq!(toy, use_rule(2660671).unwrap());
        let timers = BTreeMap::from([(2, 20000)]);
        assert_eq!(use_deadline(toy, &timers, 10000), None);
        assert_eq!(
            use_deadline(blessing, &timers, 10000),
            Some(UseDeadline::Timed {
                group: 60,
                until: 40000
            })
        );
        for item in [490703929, 2660672] {
            let held = row(4, json!({"inventory":[[65,item,2]]}));
            let req = Request {
                slot: 65,
                instance: 0,
                item,
            };
            assert_eq!(plan(&held, req, 1).unwrap().unwrap().1, 1);
            assert!(
                plan(&held, Request { slot: 66, ..req }, 1)
                    .unwrap()
                    .is_none()
            );
        }
    }
    #[test]
    fn ordinary_recovery_scope_and_groups() {
        assert_eq!(rule(8474), Some((1, 0)));
        assert_eq!(rule(1107), Some((6, 0)));
        assert_eq!(rule(1113), Some((6, 1)));
        assert_eq!(rule(8), Some((1, 2)));
        assert!(rule(0).is_none());
        let r = Request {
            slot: 65,
            instance: 1,
            item: 1107,
        };
        let state = json!({"inventory":[[65,1107,2],[66,1113,1]]});
        let (next, left) = plan(&row(6, state.clone()), r, 1800000000)
            .unwrap()
            .unwrap();
        assert_eq!(left, 1);
        assert_eq!(
            next.state().unwrap()["inventory"],
            json!([[65, 1107, 1], [66, 1113, 1]])
        );
        assert!(
            plan(&row(5, state.clone()), r, 1800000000)
                .unwrap()
                .is_none()
        );
        let mut locked = state.clone();
        locked["inventory_locks"] = json!({"65":true});
        assert!(plan(&row(6, locked), r, 1800000000).unwrap().is_none());
        let mut unknown = state;
        unknown["inventory"][0] = json!([65, 1107, 2, 1]);
        assert!(plan(&row(6, unknown), r, 1800000000).unwrap().is_none());
    }
    // A source-metadata declaration is not use authority. Check every
    // static declaration against the admitted production allow-list without
    // executing gameplay, SQL, a real or synthetic clock, or any reward.
    #[test]
    fn ordinary_recovery_fixed_source_rule_preflight() {
        use dof100_domain::native_regular_potion_metadata::{
            potion_source_separate_action_rows, regular_potion_source_rows,
        };
        let regular = regular_potion_source_rows();
        let separate = potion_source_separate_action_rows();
        let fold = |hash: u64, field: u32| {
            field
                .to_le_bytes()
                .iter()
                .fold(hash, |h, b| (h ^ u64::from(*b)).wrapping_mul(0x100000001b3))
        };
        let mut all_hash = 0xcbf29ce484222325;
        let mut separate_hash = 0xcbf29ce484222325;
        let mut admitted = 0;
        for row in regular {
            for field in [
                row.item,
                row.minimum_level,
                row.delay_ms,
                row.timer_key as u32,
                u32::from(row.keep),
                row.title,
                row.second_title,
            ] {
                all_hash = fold(all_hash, field);
            }
            let expected = matches!(row.item, 8474 | 1107 | 1113 | 8 | 2660671 | 10305900);
            assert_eq!(rule(row.item).is_some(), expected);
            if let Some((min, group)) = rule(row.item) {
                assert_eq!(u32::from(min), row.minimum_level);
                assert_eq!(group, i64::from(row.timer_key));
                assert_eq!(row.delay_ms, 10000);
                assert!(!row.keep);
                assert_eq!((row.title, row.second_title), (0, 0));
                admitted += 1;
            }
        }
        for &item in separate {
            separate_hash = fold(separate_hash, item);
            assert!(rule(item).is_none());
        }
        assert_eq!((regular.len(), separate.len(), admitted), (83, 93, 6));
        assert_eq!(
            (all_hash, separate_hash),
            (0x044067757bf506f1, 0x2e529229cc88b165)
        );
        println!(
            "NATIVE_REGULAR_POTION_RULES_PASS ordinary={admitted} regular={} separate={} aggregate={all_hash:016x}/{separate_hash:016x}",
            regular.len(),
            separate.len()
        );
    }
    #[test]
    fn ordinary_recovery_third_group_preserves_ordinary_stack() {
        let request = Request {
            slot: 69,
            instance: 1,
            item: 8,
        };
        let state = json!({"inventory":[[69,8,2],[65,8474,1],[66,1107,1],[68,1113,1]]});
        let (next, left) = plan(&row(1, state.clone()), request, 1800000000)
            .unwrap()
            .unwrap();
        assert_eq!(left, 1);
        assert_eq!(
            next.state().unwrap()["inventory"],
            json!([[65, 8474, 1], [66, 1107, 1], [68, 1113, 1], [69, 8, 1]])
        );
        let mut locked = state.clone();
        locked["inventory_locks"] = json!({"69":true});
        assert!(
            plan(&row(1, locked), request, 1800000000)
                .unwrap()
                .is_none()
        );
        let mut unknown = state;
        unknown["inventory"][0] = json!([69, 8, 2, 1]);
        assert!(
            plan(&row(1, unknown), request, 1800000000)
                .unwrap()
                .is_none()
        );
    }
    #[test]
    fn existing_permanent_remy_uses_same_ordinary_group_without_other_effects() {
        // Detached existing holding, not cash-shop/mail/event acquisition.
        // Original source generic use has no server HP/MP or title effect.
        let request = Request {
            slot: 69,
            instance: 1,
            item: 2660671,
        };
        assert_eq!(rule(request.item), rule(8));
        let state = json!({"inventory":[[65,8,1],[69,2660671,2],[70,8474,1]],"gold":7});
        let initial = row(1, state.clone());
        let (next, left) = plan(&initial, request, 1800000000).unwrap().unwrap();
        assert_eq!(left, 1);
        let mut expected = state.clone();
        expected["inventory"][1][2] = json!(1);
        assert_eq!(next.state().unwrap(), expected);
        assert_eq!(initial.state().unwrap(), state);
        assert_eq!(
            plan(&next, request, 1800000000)
                .unwrap()
                .unwrap()
                .0
                .state()
                .unwrap()["inventory"],
            json!([[65, 8, 1], [70, 8474, 1]])
        );
        for inventory in [
            json!([[69, 8, 1]]),
            json!([[69, 2660671, 0]]),
            json!([[69, 2660671, 1], [69, 2660671, 2]]),
            json!([[69, 2660671, 1, 1]]),
        ] {
            assert!(
                plan(&row(1, json!({"inventory":inventory})), request, 1800000000)
                    .unwrap()
                    .is_none()
            );
        }
        let mut locked = state.clone();
        locked["inventory_locks"] = json!({"69":true});
        assert!(
            plan(&row(1, locked), request, 1800000000)
                .unwrap()
                .is_none()
        );
        let mut wrong_position = request;
        wrong_position.slot = 177;
        assert!(
            plan(
                &row(1, json!({"inventory":[[177,2660671,1]]})),
                wrong_position,
                1800000000
            )
            .unwrap()
            .is_none()
        );
        assert!(rule(490008888).is_none()); // original event item remains closed
    }

    #[test]
    fn existing_ordinary_alchemy_products_follow_source_hp_mp_groups() {
        use dof100_domain::native_expert_recipe_metadata::original_expert_recipe_metadata;
        // Already-held pure document shapes, not a profession qualification
        // or a newly produced or granted stack. The normal consume planner
        // remains responsible for the same original physical row.
        let products = crate::expert_production::product_metadata().unwrap();
        for (item, level, group, recipe, rank) in [
            (1110, 36, 0, 2600149, 1),
            (1111, 46, 0, 2600151, 2),
            (1116, 36, 1, 2600150, 1),
            (1117, 46, 1, 2600152, 2),
        ] {
            let meta = original_expert_recipe_metadata(recipe).unwrap();
            assert_eq!(
                (meta.profession, meta.rank, meta.product, meta.count),
                (2, rank, item, 1)
            );
            let item_key = item.to_string();
            let original = &products["Products"][item_key.as_str()];
            assert_eq!(original["Start"], 65);
            assert_eq!(original["End"], 120);
            assert_eq!(original["Capacity"], i32::MAX);
            assert_eq!(original["Separate"], false);
            assert_eq!(rule(item), Some((level, group)));
            assert_eq!(
                rule(item).unwrap().1,
                rule(if group == 0 { 8474 } else { 1113 }).unwrap().1
            );
            let request = Request {
                slot: 65,
                instance: 1,
                item,
            };
            let state = json!({"inventory":[[65,item,2],[66,8,1]],"gold":7});
            let existing = row(level, state.clone());
            let (next, left) = plan(&existing, request, 1800000000).unwrap().unwrap();
            let mut expected = state.clone();
            expected["inventory"][0][2] = json!(1);
            assert_eq!(left, 1);
            assert_eq!(next.state().unwrap(), expected);
            assert_eq!(existing.state().unwrap(), state);
            assert!(
                plan(&row(level - 1, state.clone()), request, 1800000000)
                    .unwrap()
                    .is_none()
            );
            let mut locked = state;
            locked["inventory_locks"] = json!({"65":true});
            assert!(
                plan(&row(level, locked), request, 1800000000)
                    .unwrap()
                    .is_none()
            );
            assert!(
                plan(
                    &row(level, json!({"inventory":[[177,item,1]]})),
                    Request {
                        slot: 177,
                        ..request
                    },
                    1800000000
                )
                .unwrap()
                .is_none()
            );
        }
        for summon in [2600029, 2681922, 2600154, 10015717] {
            assert!(rule(summon).is_none());
        }
    }

    #[test]
    fn purchased_snake_skewer_uses_exact_ordinary_group_and_held_stack() {
        // Existing held stock in the source NPC610/shop265 gold-shop
        // positions; acquisition already has its own original store/TCP
        // proof. This is a detached consumption-plan fixture, not a grant.
        let request = Request {
            slot: 65,
            instance: 1,
            item: 10305900,
        };
        assert_eq!(rule(request.item), Some((1, 10)));
        let mut body = request.slot.to_le_bytes().to_vec();
        body.extend(request.instance.to_le_bytes());
        body.extend(request.item.to_le_bytes());
        assert!(parse(&body).is_some());
        let mut full = request.slot.to_le_bytes().to_vec();
        full.push(0);
        full.extend(request.instance.to_le_bytes());
        full.extend(request.item.to_le_bytes());
        full.extend([0; 4]);
        assert!(parse(&full).is_some());
        full[2] = 1;
        assert!(parse(&full).is_none());
        assert!(rule(490008902).is_none()); // separate sustained reward effect stays closed
        let state = json!({
            "inventory":[[65,10305900,1000],[66,8474,1]],
            "gold":20000,"cera":7,"title_actions":{"6579":8}
        });
        let before = row(1, state.clone());
        let (next, left) = plan(&before, request, 1800000000).unwrap().unwrap();
        assert_eq!(left, 999);
        let mut expected = state.clone();
        expected["inventory"][0][2] = json!(999);
        assert_eq!(next.state().unwrap(), expected);
        assert_eq!(before.state().unwrap(), state);
        // No consumption on a stale, duplicate, invalid/over-cap or opaque
        // row; the original persisted record remains unchanged.
        for inventory in [
            json!([]),
            json!([[65, 8474, 1]]),
            json!([[65, 10305900, 0]]),
            json!([[65, 10305900, 1001]]),
            json!([[65, 10305900, 1], [65, 10305900, 1]]),
            json!([[65, 10305900, 1, 1]]),
        ] {
            let held = row(1, json!({"inventory":inventory,"gold":20000}));
            let prior = held.clone();
            assert!(plan(&held, request, 1800000000).unwrap().is_none());
            assert_eq!(held, prior);
        }
        for (slot, extra) in [
            (65, json!({"inventory_locks":{"65":true}})),
            (65, json!({"sort_lock":{"65":false}})),
            (177, json!({})),
            (97, json!({})),
        ] {
            let mut s = extra;
            s["inventory"] = json!([[slot, 10305900, 1]]);
            let held = row(1, s);
            assert!(
                plan(
                    &held,
                    Request {
                        slot: slot as u16,
                        ..request
                    },
                    1800000000
                )
                .unwrap()
                .is_none()
            );
        }
        let expanded = row(
            1,
            json!({"inventory_expansion_stage":1,"inventory":[[97,10305900,2]]}),
        );
        let (next, left) = plan(
            &expanded,
            Request {
                slot: 97,
                ..request
            },
            1800000000,
        )
        .unwrap()
        .unwrap();
        assert_eq!(left, 1);
        assert_eq!(
            next.state().unwrap()["inventory"],
            json!([[97, 10305900, 1]])
        );
        let held = row(
            1,
            json!({"inventory":[[3,10305900,1],[66,8474,1]],"gold":20000}),
        );
        let (next, left) = plan(&held, Request { slot: 3, ..request }, 1800000000)
            .unwrap()
            .unwrap();
        assert_eq!(left, 0);
        assert_eq!(next.state().unwrap()["inventory"], json!([[66, 8474, 1]]));
        assert!(
            plan(&next, Request { slot: 3, ..request }, 1800000000)
                .unwrap()
                .is_none()
        );
    }

    #[test]
    fn new_ordinary_group_deadline_is_committed_only_after_success() {
        // Unit boundary of the exact helper now used by execute. This is
        // not a live SQL failure/clock test; the host clock and real store
        // remain unchanged in production.
        let mut ready = BTreeMap::from([(0, 50000), (2, 60000)]);
        let prior = ready.clone();
        let group = rule(10305900).unwrap().1;
        let tick = 1234;
        let deadline = next_ordinary_deadline(&ready, group, tick).unwrap();
        assert_eq!(deadline, 11234);
        for failure in [
            StoreError::Unavailable,
            StoreError::RevisionConflict,
            StoreError::InvalidRecord,
            StoreError::CommitOutcomeUnknown,
        ] {
            let outcome = commit_with_ordinary_deadline(&mut ready, group, deadline, || {
                Err::<(), _>(failure)
            });
            assert_eq!(outcome, Err(failure));
            assert_eq!(ready, prior);
            assert_eq!(next_ordinary_deadline(&ready, group, tick), Some(deadline));
        }
        let actual = commit_with_ordinary_deadline(&mut ready, group, deadline, || Ok(7)).unwrap();
        assert_eq!(actual, 7);
        assert_eq!(ready, BTreeMap::from([(0, 50000), (2, 60000), (10, 11234)]));
        assert_eq!(next_ordinary_deadline(&ready, group, tick), None);
        assert_eq!(next_ordinary_deadline(&ready, group, deadline - 1), None);
        assert_eq!(next_ordinary_deadline(&ready, group, deadline), Some(21234));
        assert_eq!(next_ordinary_deadline(&ready, group, i64::MAX), None);
    }

    #[test]
    fn seria_plain_held_pair_groups_have_no_potion_timer_or_title() {
        let now = 1800000000;
        let existing_timers = BTreeMap::from([(0, i64::MAX), (1, i64::MAX), (2, i64::MAX)]);
        for item in [1106, 1112, 1108, 1114] {
            assert!(rule(item).is_none());
            assert_eq!(use_rule(item), Some(UseRule::SeriaPlain));
            let req = Request {
                slot: 65,
                instance: 1,
                item,
            };
            let mut body = req.slot.to_le_bytes().to_vec();
            body.extend(req.instance.to_le_bytes());
            body.extend(req.item.to_le_bytes());
            assert!(parse(&body).is_some());
            let mut full = req.slot.to_le_bytes().to_vec();
            full.push(0);
            full.extend(req.instance.to_le_bytes());
            full.extend(req.item.to_le_bytes());
            full.extend([0; 4]);
            assert!(parse(&full).is_some());
            full[2] = 1;
            assert!(parse(&full).is_none());
            let state = json!({
                "inventory":[[65,item,2],[66,8474,1]],
                "gold":500,"cera":7,"title_actions":{"6579":8}
            });
            // Unit-only owner-row projection. Existing Seria source-shop
            // proof establishes the legitimate purchase path separately.
            let existing = row(1, state.clone());
            let (one, remaining) = plan(&existing, req, now).unwrap().unwrap();
            let mut expected = state.clone();
            expected["inventory"][0][2] = json!(1);
            assert_eq!(remaining, 1);
            assert_eq!(one.state().unwrap(), expected);
            assert_eq!(existing.state().unwrap(), state);
            let (none, remaining) = plan(&one, req, now).unwrap().unwrap();
            expected["inventory"] = json!([[66, 8474, 1]]);
            assert_eq!(remaining, 0);
            assert_eq!(none.state().unwrap(), expected);
            assert!(plan(&none, req, now).unwrap().is_none());

            // No clock arithmetic and no shared or invented group even if
            // other actual potion groups are currently on cooldown.
            let deadline = use_deadline(UseRule::SeriaPlain, &existing_timers, i64::MAX).unwrap();
            assert_eq!(deadline, UseDeadline::Untimed);
            let mut ready = existing_timers.clone();
            let failed = deadline.commit(&mut ready, || Err::<(), _>(StoreError::Unavailable));
            assert!(matches!(failed, Err(StoreError::Unavailable)));
            deadline.commit(&mut ready, || Ok(())).unwrap();
            deadline.commit(&mut ready, || Ok(())).unwrap();
            assert_eq!(ready, existing_timers);
        }
        for item in [0, 68, 1109, 1115, 6011, 2600020, 490008902] {
            assert!(use_rule(item).is_none());
        }
        assert_eq!(
            use_rule(1107),
            Some(UseRule::Timed {
                minimum_level: 6,
                group: 0
            })
        );
        assert_eq!(
            use_rule(1113),
            Some(UseRule::Timed {
                minimum_level: 6,
                group: 1
            })
        );
        let timed = use_rule(1107).unwrap();
        assert!(use_deadline(timed, &existing_timers, 100).is_none());
        assert!(use_deadline(timed, &BTreeMap::new(), i64::MAX).is_none());
        let mut ready = BTreeMap::new();
        use_deadline(timed, &ready, 100)
            .unwrap()
            .commit(&mut ready, || Ok(()))
            .unwrap();
        assert_eq!(ready, BTreeMap::from([(0, 10100)]));
    }

    #[test]
    fn seria_plain_held_scope_rejects_invalid_or_locked_rows() {
        let now = 1800000000;
        for item in [1106, 1112, 1108, 1114] {
            let req = Request {
                slot: 65,
                instance: 1,
                item,
            };
            for rows in [
                json!([[65, item, 0]]),
                json!([[65, item, i64::from(i32::MAX) + 1]]),
                json!([[65, item, 1], [65, item, 2]]),
                json!([[65, item, 1, 1]]),
                json!([[65, 8474, 1]]),
                json!([]),
            ] {
                assert!(
                    plan(&row(1, json!({"inventory":rows})), req, now)
                        .unwrap()
                        .is_none()
                );
            }
            for lock in ["equipment_lock", "inventory_locks", "sort_lock"] {
                let mut state = json!({"inventory":[[65,item,1]]});
                state[lock] = json!({"65":false});
                assert!(plan(&row(1, state), req, now).unwrap().is_none());
            }
            for slot in [2, 9, 97, 121, 177, 233, 363] {
                let state = json!({"inventory":[[slot,item,1]]});
                let invalid = Request { slot, ..req };
                assert!(plan(&row(1, state), invalid, now).unwrap().is_none());
            }
            let expanded = row(
                1,
                json!({"inventory_expansion_stage":1,"inventory":[[97,item,2]]}),
            );
            assert_eq!(
                plan(&expanded, Request { slot: 97, ..req }, now)
                    .unwrap()
                    .unwrap()
                    .1,
                1
            );
            let max = row(1, json!({"inventory":[[3,item,i32::MAX]]}));
            assert_eq!(
                plan(&max, Request { slot: 3, ..req }, now)
                    .unwrap()
                    .unwrap()
                    .1,
                i64::from(i32::MAX) - 1
            );
        }
    }

    #[test]
    fn level_gold_plain_twelve_held_items_follow_actual_untimed_source() {
        let now = 1800000000;
        let timers = BTreeMap::from([(0, i64::MAX), (1, i64::MAX), (2, i64::MAX), (10, i64::MAX)]);
        for item in [
            6001, 6002, 6003, 6004, 6005, 6006, 6007, 6008, 6009, 6010, 6012, 6013,
        ] {
            assert!(rule(item).is_none());
            assert!(!seria_plain(item));
            assert_eq!(use_rule(item), Some(UseRule::LevelGoldPlain));
            let req = Request {
                slot: 65,
                instance: 1,
                item,
            };
            let mut compact = req.slot.to_le_bytes().to_vec();
            compact.extend(req.instance.to_le_bytes());
            compact.extend(req.item.to_le_bytes());
            assert!(parse(&compact).is_some());
            let mut full = req.slot.to_le_bytes().to_vec();
            full.push(0);
            full.extend(req.instance.to_le_bytes());
            full.extend(req.item.to_le_bytes());
            full.extend([0; 4]);
            assert!(parse(&full).is_some());
            full[2] = 7;
            assert!(parse(&full).is_none());
            let state = json!({"inventory":[[65,item,2],[66,8474,1]],"gold":500,"title_actions":{"6579":8}});
            let current = row(1, state.clone());
            let (after, remaining) = plan(&current, req, now).unwrap().unwrap();
            assert_eq!(remaining, 1);
            let mut expected = state.clone();
            expected["inventory"][0][2] = json!(1);
            assert_eq!(after.state().unwrap(), expected);
            let (empty, remaining) = plan(&after, req, now).unwrap().unwrap();
            assert_eq!(remaining, 0);
            expected["inventory"] = json!([[66, 8474, 1]]);
            assert_eq!(empty.state().unwrap(), expected);
            assert_eq!(current.state().unwrap(), state);
            assert!(plan(&empty, req, now).unwrap().is_none());
            let deadline = use_deadline(UseRule::LevelGoldPlain, &timers, i64::MAX).unwrap();
            assert_eq!(deadline, UseDeadline::Untimed);
            let mut ready = timers.clone();
            assert!(matches!(
                deadline.commit(&mut ready, || Err::<(), _>(StoreError::Unavailable)),
                Err(StoreError::Unavailable)
            ));
            deadline.commit(&mut ready, || Ok(())).unwrap();
            deadline.commit(&mut ready, || Ok(())).unwrap();
            assert_eq!(ready, timers);
        }
        for item in [5999, 6000, 6011, 6014, 1152, 1194, 490008902] {
            assert!(!level_gold_plain(item));
            assert!(use_rule(item).is_none());
        }
        for item in [1106, 1112, 1108, 1114] {
            assert_eq!(use_rule(item), Some(UseRule::SeriaPlain));
        }
        assert_eq!(
            use_rule(10305900),
            Some(UseRule::Timed {
                minimum_level: 1,
                group: 10
            })
        );
    }

    #[test]
    fn level_gold_plain_twelve_held_items_keep_all_existing_guards() {
        let now = 1800000000;
        for item in [
            6001, 6002, 6003, 6004, 6005, 6006, 6007, 6008, 6009, 6010, 6012, 6013,
        ] {
            let req = Request {
                slot: 65,
                instance: 1,
                item,
            };
            for invalid in [
                json!([]),
                json!([[65, 8474, 1]]),
                json!([[65, item, 0]]),
                json!([[65, item, i64::from(i32::MAX) + 1]]),
                json!([[65, item, 1], [65, item, 1]]),
                json!([[65, item, 1, 1]]),
            ] {
                assert!(
                    plan(&row(1, json!({"inventory":invalid})), req, now)
                        .unwrap()
                        .is_none()
                );
            }
            for lock in ["equipment_lock", "inventory_locks", "sort_lock"] {
                let mut state = json!({"inventory":[[65,item,1]]});
                state[lock] = json!({"65":false});
                assert!(plan(&row(1, state), req, now).unwrap().is_none());
            }
            for slot in [2, 9, 97, 121, 177, 233, 363] {
                let current = row(1, json!({"inventory":[[slot,item,1]]}));
                assert!(
                    plan(&current, Request { slot, ..req }, now)
                        .unwrap()
                        .is_none()
                );
            }
            let expanded = row(
                1,
                json!({"inventory_expansion_stage":1,"inventory":[[97,item,2]]}),
            );
            assert_eq!(
                plan(&expanded, Request { slot: 97, ..req }, now)
                    .unwrap()
                    .unwrap()
                    .1,
                1
            );
            let max = row(1, json!({"inventory":[[3,item,i32::MAX]]}));
            assert_eq!(
                plan(&max, Request { slot: 3, ..req }, now)
                    .unwrap()
                    .unwrap()
                    .1,
                i64::from(i32::MAX) - 1
            );
        }
    }

    #[test]
    fn ordinary_recovery_last_copy_preserves_other_rows() {
        let r = Request {
            slot: 3,
            instance: 1,
            item: 8474,
        };
        let (next, left) = plan(
            &row(1, json!({"inventory":[[3,8474,1],[66,1113,1]]})),
            r,
            1800000000,
        )
        .unwrap()
        .unwrap();
        assert_eq!(left, 0);
        assert_eq!(next.state().unwrap()["inventory"], json!([[66, 1113, 1]]));
    }

    #[test]
    fn perfume_source_null_view_requires_real_valid_initialized_zero_pool() {
        let existing = row(10, json!({"inventory":[[65,ALICE_PERFUME,2]]}));
        let mut snapshot = NativeAccountSnapshot {
            revision: 5,
            globals: json!({"AccountFixedMaterials":{
                "unit-fixture":{"Version":1,"Revision":0,"Counts":[0,0,0,0,0,0,0,0,0,0,0,0]}
            }}),
            account: crate::store::AccountRecord {
                id: existing.account_id.clone(),
                created: 1,
                password_hash: None,
                other: Default::default(),
            },
            characters: vec![existing.clone()],
        };
        let view = PerfumeContext {
            current: true,
            dungeon_role: Some(PerfumeRole {
                account: existing.account_id.as_str(),
                character: existing.id,
            }),
            ordinary_dungeon: true,
            alive: true,
            settlement_started: false,
            now: 1_700_000_000,
            tick: 10,
            fixed_revision: None,
        };
        let req = Request {
            slot: 65,
            instance: 1,
            item: ALICE_PERFUME,
        };
        let pool = snapshot.globals.clone();
        assert_eq!(
            crate::selection_session::fixed_view_revision(&snapshot, &existing.account_id).unwrap(),
            None
        );
        let (window, frames) = plan_perfume(&snapshot, &existing, req, &view, &BTreeMap::new())
            .unwrap()
            .unwrap();
        assert_eq!(frames.len(), 2);
        assert_eq!(window.ready_at, 1510);
        assert_eq!(snapshot.globals, pool);
        assert_eq!(snapshot.characters.len(), 1);
        assert_eq!(snapshot.characters[0], existing);
        for globals in [
            json!({}),
            json!({"AccountFixedMaterials":{}}),
            json!({"AccountFixedMaterials":{"unit-fixture":{"Version":1,"Revision":0,"Counts":[0,0,0,0,0,0,0,0,0,0,0,0]}},"AccountFixedMaterialBlocks":{"unit-fixture":"blocked"}}),
            json!({"AccountFixedMaterials":{"unit-fixture":{"Version":1,"Revision":0,"Counts":[0,0,0,0,0,0,0,0,0,0,0,0]}},"AccountFixedMaterialBlocks":false}),
            json!({"AccountFixedMaterials":{"unit-fixture":{"Version":1,"Revision":1,"Counts":[0,0,0,0,0,0,0,0,0,0,0,0]}}}),
        ] {
            snapshot.globals = globals;
            assert!(
                plan_perfume(&snapshot, &existing, req, &view, &BTreeMap::new())
                    .unwrap()
                    .is_none()
            );
        }
        snapshot.globals = json!({"AccountFixedMaterials":{"unit-fixture":{"Version":2,"Revision":0,"Counts":[0,0,0,0,0,0,0,0,0,0,0,0]}}});
        assert!(matches!(
            plan_perfume(&snapshot, &existing, req, &view, &BTreeMap::new()),
            Err(StoreError::InvalidRecord)
        ));
        snapshot.globals = pool;
        let stale = PerfumeContext {
            fixed_revision: Some(0),
            ..view
        };
        assert!(
            plan_perfume(&snapshot, &existing, req, &stale, &BTreeMap::new())
                .unwrap()
                .is_none()
        );
    }

    #[test]
    fn actual_ordinary_exit_ack_resets_original_recovery_and_perfume_groups_only() {
        let timers = BTreeMap::from([
            (0, 10000),
            (1, 10001),
            (2, 10002),
            (-i64::from(ALICE_PERFUME), 1500),
        ]);
        let mut ready = timers.clone();
        for (phase, frames) in [
            ("Dungeon", vec![packet(1, 42, vec![1])]),
            ("Town", vec![packet(1, 42, vec![0, 20, 0])]),
            ("Town", vec![packet(1, 16, vec![1])]),
            ("Town", vec![packet(0, 42, vec![1])]),
            ("Town", vec![]),
        ] {
            clear_after_ordinary_exit(&mut ready, phase, &frames);
            assert_eq!(ready, timers);
        }
        clear_after_ordinary_exit(&mut ready, "Town", &[packet(1, 42, vec![1])]);
        assert!(ready.is_empty());
    }
}
