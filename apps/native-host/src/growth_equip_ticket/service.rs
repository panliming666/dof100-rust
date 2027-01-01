use super::{Plan, adventure_usable, plan, rule};
use crate::{
    entry_actor::ActorContext,
    store::{
        CharacterRecord, NativeAccountSnapshot, NativeMysqlStore, PreparedSessionCommand,
        StoreError,
    },
    town_entry::EntryPacket,
};
use std::collections::BTreeSet;

pub struct Context<'a> {
    pub current_owner: bool,
    pub phase: &'a str,
    pub now_millis: i64,
    pub last_use_millis: Option<i64>,
    pub fixed_revision: Option<i64>,
    pub battle_pass_open: bool,
}
#[derive(Clone)]
struct Request {
    opcode: u16,
    slot: u16,
    instance: u32,
    code: i64,
    shape: bool,
    body: Vec<u8>,
}
fn bulk_coupon(held: Option<i64>) -> bool {
    matches!(held, Some(498000002 | 498000003))
}
impl Request {
    fn read(opcode: u16, body: &[u8]) -> Option<Self> {
        let slot = u16::from_le_bytes(body.get(..2)?.try_into().ok()?);
        if opcode == 160 {
            // The growth client opens one fixed coupon without asking it to
            // render the entire server-owned quest catalog. No choice payload.
            return Some(Self {
                opcode,
                slot,
                instance: 0,
                code: 0,
                shape: matches!(&body[2..], [1, 0, 0, 0] | [1, 0, 0, 0, 0, 0]),
                body: vec![],
            });
        }
        if opcode == 507 {
            if body.get(7..11)? != 130u32.to_le_bytes() {
                return None;
            }
            return Some(Self {
                opcode,
                slot,
                instance: 130,
                code: 0,
                shape: body.len() == 19 && body[2..7] == [0; 5] && body[11..19] == [0; 8],
                body: body.to_vec(),
            });
        }
        if opcode != 44 {
            return None;
        }
        let (instance, code, shape) = if body.len() == 10 {
            let code = u32::from_le_bytes(body[6..10].try_into().ok()?);
            (
                u32::from_le_bytes(body[2..6].try_into().ok()?),
                code,
                code != 0,
            )
        } else {
            (
                body.get(3..7)
                    .map_or(0, |raw| u32::from_le_bytes(raw.try_into().unwrap())),
                body.get(7..11)
                    .map_or(0, |raw| u32::from_le_bytes(raw.try_into().unwrap())),
                body.len() >= 15 && body[2] == 0,
            )
        };
        Some(Self {
            opcode,
            slot,
            instance,
            code: i64::from(code),
            shape,
            body: body.to_vec(),
        })
    }
    fn rejection(&self) -> EntryPacket {
        let body = if self.opcode == 160 {
            vec![0, 4, 0]
        } else if self.opcode == 507 {
            let mut body = vec![0, 19, 0];
            body.extend(self.slot.to_le_bytes());
            body.push(0);
            body.extend(130u32.to_le_bytes());
            body
        } else {
            crate::pet_rename::item_use_rejection(&self.body)
        };
        packet(1, self.opcode, body, false)
    }
    fn ack(&self, ticket: i64) -> EntryPacket {
        if self.opcode == 160 {
            let opened = crate::dark_remodel::opened(&crate::dark_remodel::GiftPlan {
                slot: self.slot,
                source: ticket,
                open_count: 1,
                inventory: vec![],
                rewards: vec![],
                new_avatar_slots: vec![],
            });
            return packet(1, 160, opened, false);
        }
        let mut body = vec![1];
        body.extend(self.slot.to_le_bytes());
        body.push(0);
        body.extend(self.instance.to_le_bytes());
        if self.opcode == 44 {
            body.extend((ticket as u32).to_le_bytes());
        }
        packet(1, self.opcode, body, false)
    }
}
fn packet(class: u8, opcode: u16, body: Vec<u8>, compressed: bool) -> EntryPacket {
    EntryPacket {
        class,
        opcode,
        body,
        compressed,
    }
}
pub struct Outcome {
    pub prepared: Option<PreparedSessionCommand>,
    /// Adopt before ACK; failure paths never replace the original session row.
    pub selected: Option<CharacterRecord>,
    /// After adopting Selected, sample the live UTC clock here, before ACK.
    /// Never reuse the pre-SQL eligibility timestamp as LastTicketUse.
    pub used: bool,
    request: Request,
    plan: Option<Plan>,
    silent: bool,
}
fn rejected(request: Request, silent: bool) -> Outcome {
    Outcome {
        prepared: None,
        selected: None,
        used: false,
        request,
        plan: None,
        silent,
    }
}
/// C160 shares C44's Selected/raw/hidden authority. The action130 C507 path
/// deliberately calls fresh FindCharacter after the Town and body guards.
pub fn execute(
    store: &NativeMysqlStore,
    selected: Option<&CharacterRecord>,
    opcode: u16,
    body: &[u8],
    context: &Context<'_>,
) -> Result<Option<Outcome>, StoreError> {
    let Some(request) = Request::read(opcode, body) else {
        return Ok(None);
    };
    let now = context.now_millis.div_euclid(1000);
    if matches!(opcode, 44 | 160) {
        let held = selected
            .map(|row| row.state())
            .transpose()?
            .and_then(|state| {
                crate::period_inventory::effective_inventory(&state, now)
                    .into_iter()
                    .find(|item| item.0 == i32::from(request.slot))
                    .map(|item| item.1)
            });
        if opcode == 160 {
            if !crate::campaign86::k_profile() || !bulk_coupon(held) {
                return Ok(None);
            }
        } else if rule(request.code)?.is_none() && held.map(rule).transpose()?.flatten().is_none() {
            return Ok(None);
        }
    }
    if !context.current_owner || !request.shape || selected.is_none() {
        return Ok(Some(rejected(request, opcode == 507)));
    }
    let selected = selected.unwrap();
    if opcode == 507 && context.phase != "Town" {
        return Ok(Some(rejected(request, false)));
    }
    let mut current_snapshot = None;
    let source_row = if opcode == 507 {
        let snapshot = match store.account_snapshot(&selected.account_id) {
            Ok(snapshot) => snapshot,
            Err(StoreError::Unavailable | StoreError::RevisionConflict) => {
                return Ok(Some(rejected(request, false)));
            }
            Err(error) => return Err(error),
        };
        let Some(row) = snapshot
            .characters
            .iter()
            .find(|row| row.id == selected.id && row.account_id == selected.account_id)
        else {
            return Ok(Some(rejected(request, true)));
        };
        let row = crate::selection_switch::source_selected_runtime(&snapshot, row)?;
        current_snapshot = Some(snapshot);
        row
    } else {
        selected.clone()
    };
    let inventory = crate::period_inventory::effective_inventory(&source_row.state()?, now);
    let held = inventory
        .iter()
        .find(|item| item.0 == i32::from(request.slot));
    let Some(held) = held else {
        return Ok(Some(rejected(request, false)));
    };
    let Some(rule) = rule(held.1)? else {
        return Ok(None);
    };
    if inventory
        .iter()
        .filter(|item| item.0 == i32::from(request.slot))
        .count()
        != 1
        || opcode == 44 && request.code != 0 && request.code != held.1
    {
        return Ok(Some(rejected(request, false)));
    };
    if let Some(product) = rule.adventure.as_ref()
        && (opcode == 44 && !adventure_usable(&source_row, i32::from(request.slot), product, now)?
            || held.2 != 1
            || opcode == 507
                && !adventure_usable(&source_row, i32::from(request.slot), product, now)?)
    {
        return Ok(Some(rejected(request, false)));
    };
    if context.phase != "Town"
        || context
            .last_use_millis
            .is_some_and(|last| i128::from(context.now_millis) - i128::from(last) < 1000)
    {
        return Ok(Some(rejected(request, false)));
    };
    let Some(plan) = plan(&source_row, i32::from(request.slot), held.1, now)? else {
        return Ok(Some(rejected(request, false)));
    };
    let snapshot = if let Some(snapshot) = current_snapshot {
        snapshot
    } else {
        match store.account_snapshot(&source_row.account_id) {
            Ok(snapshot) => snapshot,
            Err(StoreError::Unavailable | StoreError::RevisionConflict) => {
                return Ok(Some(rejected(request, false)));
            }
            Err(error) => return Err(error),
        }
    };
    // CopyPass/ApplyCommittedPassFact precede CommitCharacterState's own
    // rollback catch. A malformed ledger therefore propagates without ACK;
    // its local candidate is never installed if the raw/hidden CAS rejects.
    let globals = super::pass::stage(
        &snapshot.globals,
        &source_row.account_id,
        plan.newly_completed,
        context.battle_pass_open,
        now,
    )?;
    let saved = (|| {
        if matches!(opcode, 44 | 160)
            && (crate::selection_session::fixed_view_revision(&snapshot, &source_row.account_id)?
                != context.fixed_revision
                || !crate::ordinary3_card_session::selected_matches_current(
                    &snapshot,
                    &source_row,
                )?)
        {
            return Err(StoreError::RevisionConflict);
        };
        let before = snapshot
            .characters
            .iter()
            .find(|row| row.id == source_row.id && row.account_id == source_row.account_id)
            .ok_or(StoreError::RevisionConflict)?;
        let physical =
            crate::selection_switch::source_selected_physical(&snapshot, &plan.character)?;
        let mut physical =
            crate::selection_switch::commit_projection(&snapshot, before, &physical, now)?;
        physical.state_json = crate::source_state_json::state(&physical.state()?)?;
        store.save_native_world_no_cera_delta_stage(&snapshot, &physical, &globals, true)
    })();
    let prepared = match saved {
        Ok(saved) => saved,
        Err(StoreError::Unavailable | StoreError::RevisionConflict | StoreError::InvalidRecord) => {
            return Ok(Some(rejected(request, false)));
        }
        Err(error) => return Err(error),
    };
    let adopted =
        crate::selection_switch::source_selected_runtime(&prepared.snapshot, &prepared.character)?;
    Ok(Some(Outcome {
        prepared: Some(prepared),
        selected: Some(adopted),
        used: true,
        request,
        plan: Some(plan),
        silent: false,
    }))
}

/// Each getter runs only after its preceding frame has been accepted. The
/// caller sets TicketProjectionCharacter only after this returns true.
pub fn publish<'a>(
    outcome: Outcome,
    actor: impl FnMut(
        &NativeAccountSnapshot,
        &CharacterRecord,
        i64,
    ) -> Result<ActorContext<'a>, StoreError>,
    environment: &crate::quests::QuestEnvironment<'_>,
    clock: impl FnMut() -> Result<i64, StoreError>,
    mut send: impl FnMut(EntryPacket) -> Result<(), StoreError>,
) -> Result<bool, StoreError> {
    let Some(plan) = outcome.plan else {
        if !outcome.silent {
            send(outcome.request.rejection())?;
        }
        return Ok(false);
    };
    let row = outcome.selected.as_ref().ok_or(StoreError::InvalidRecord)?;
    let snapshot: &NativeAccountSnapshot = &outcome
        .prepared
        .as_ref()
        .ok_or(StoreError::InvalidRecord)?
        .snapshot;
    send(outcome.request.ack(plan.rule.item))?;
    let item = if plan.remaining > 0 {
        plan.rule.item as u32
    } else {
        u32::MAX
    };
    // This original UpdateItem14 call passes neither unsealed nor durability
    // dictionaries. Craft is still applied by the ordinary transport codec.
    let mut delta_state = row.state()?;
    if let Some(state) = delta_state.as_object_mut() {
        state.shift_remove("unsealed");
        state.shift_remove("durability");
    }
    let body = crate::ordinary3_pickup::item_update(
        &delta_state,
        i32::from(outcome.request.slot),
        i64::from(item),
        plan.remaining,
        0,
    )?;
    send(packet(0, 14, body, false))?;
    publish_projection(
        snapshot,
        row,
        if plan.rule.slot_bit == 0 {
            &[]
        } else {
            &plan.rule.quests
        },
        actor,
        environment,
        clock,
        send,
    )
}

/// Shared original ProjectCompletionTicketsAsync, after each caller's own
/// durable ACK and item delta. Preserve lazy getter and send-failure prefixes.
pub(crate) fn publish_projection<'a>(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    quests: &[u32],
    mut actor: impl FnMut(
        &NativeAccountSnapshot,
        &CharacterRecord,
        i64,
    ) -> Result<ActorContext<'a>, StoreError>,
    environment: &crate::quests::QuestEnvironment<'_>,
    mut clock: impl FnMut() -> Result<i64, StoreError>,
    mut send: impl FnMut(EntryPacket) -> Result<(), StoreError>,
) -> Result<bool, StoreError> {
    let now = clock()?;
    let scene = actor(snapshot, row, now)?;
    send(packet(
        0,
        2,
        crate::entry_actor::scene_actor(row, &scene, now)?,
        false,
    ))?;
    let now = clock()?;
    let detailed = actor(snapshot, row, now)?;
    send(packet(
        0,
        2,
        crate::entry_actor::detailed_actor(row, &detailed, true, now)?,
        false,
    ))?;
    for body in crate::medal_rune::worn_updates(row)? {
        send(packet(0, 14, body, false))?;
    }
    let now = clock()?;
    let skills = actor(snapshot, row, now)?;
    send(packet(
        0,
        19,
        crate::skills::skill19_body(
            row,
            crate::skills::NativeTpCatalog::pinned()?,
            skills.skill_contract,
        )?,
        false,
    ))?;
    // Slot tickets preserve a pre-existing awakening. Reuse the common ACK
    // encoder; no awakening route is granted or advanced by this operation.
    let grow = crate::completion_projection::grow(row)?;
    let stage = grow >> 4;
    let completed = crate::quests::ids(&row.state()?, "completed_quests")?;
    let terminal = dof100_domain::native_awakening_source_metadata::raw_awakening_profile(
        row.job,
        grow & 15,
        stage,
    )
    .ok()
    .and_then(|profile| profile.routes)
    .into_iter()
    .flatten()
    .filter_map(|route| route.last().copied())
    .find(|quest| completed.contains(quest))
    .unwrap_or(0);
    if terminal != 0 && (1..=3).contains(&stage) {
        send(packet(
            1,
            34,
            crate::completion_projection::awakening_ack(
                row,
                terminal,
                stage,
                skills.skill_contract,
            )?,
            false,
        ))?;
    }
    let mut seen = BTreeSet::new();
    for &quest in quests {
        if seen.insert(quest) && quest != terminal && completed.contains(&quest) {
            let mut body = vec![1];
            body.extend((quest as u16).to_le_bytes());
            body.extend([0; 8]);
            send(packet(1, 34, body, false))?;
        }
    }
    let catalog = crate::quests::NativeQuestCatalog::pinned()?;
    let runtime = crate::selection_switch::source_selected_runtime(snapshot, row)?;
    send(packet(
        0,
        561,
        crate::quest_progress::NativeQuestProgressView::new(
            &runtime,
            catalog,
            crate::quest_progress::NativeQuestProgressCatalog::pinned()?,
            clock()?,
        )?
        .active561()?,
        false,
    ))?;
    send(packet(0, 342, catalog.completed342_body(row)?, true))?;
    send(packet(
        0,
        21,
        catalog
            .entry_view(&runtime, environment)?
            .available_quest21()
            .to_vec(),
        false,
    ))?;
    Ok(true)
}

#[cfg(test)]
#[test]
fn starter86_bulk_coupon_fixed_booster_keeps_action130_and_quest_projection() {
    for id in [498000002i64, 498000003] {
        assert!(bulk_coupon(Some(id)));
        for body in [&[86, 0, 1, 0, 0, 0][..], &[86, 0, 1, 0, 0, 0, 0, 0]] {
            let req = Request::read(160, body).unwrap();
            assert!(req.shape);
            let ack = req.ack(id);
            assert_eq!((ack.class, ack.opcode, ack.body.len()), (1, 160, 18));
            assert_eq!(&ack.body[2..6], &(id as u32).to_le_bytes());
            assert_eq!(&ack.body[6..], &[86, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
            if crate::campaign86::k_profile() {
                let row = crate::ordinary_hell::tests::fixture(serde_json::json!([[86, id, 1]]))
                    .characters
                    .remove(0);
                let old = crate::quests::ids(&row.state().unwrap(), "completed_quests").unwrap();
                let expected = crate::starter86::coupon(&row, id, &old).unwrap();
                let spent = plan(&row, i32::from(req.slot), id, 1_800_000_000)
                    .unwrap()
                    .unwrap();
                let done =
                    crate::quests::ids(&spent.character.state().unwrap(), "completed_quests")
                        .unwrap();
                assert!(!expected.is_empty());
                assert_eq!(spent.newly_completed as usize, expected.len());
                assert!(expected.iter().all(|q| done.contains(q)));
                assert_eq!(spent.remaining, 0);
                assert!(
                    plan(&spent.character, i32::from(req.slot), id, 1_800_000_000)
                        .unwrap()
                        .is_none()
                );
            }
        }
        let mut action = [0u8; 19];
        action[0] = 86;
        action[7] = 130;
        let req = Request::read(507, &action).unwrap();
        assert!(req.shape);
        assert_eq!(req.ack(id).body, [1, 86, 0, 0, 130, 0, 0, 0]);
    }
    for held in [None, Some(498000004), Some(498000005), Some(31)] {
        assert!(!bulk_coupon(held));
    }
    for body in [
        &[86, 0][..],
        &[86, 0, 0, 0, 0, 0],
        &[86, 0, 2, 0, 0, 0],
        &[86, 0, 1, 0, 0, 0, 1, 0],
        &[86, 0, 1, 0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0],
    ] {
        let req = Request::read(160, body).unwrap();
        assert!(!req.shape);
        let rejection = req.rejection();
        assert_eq!((rejection.class, rejection.opcode), (1, 160));
        assert_eq!(rejection.body, [0, 4, 0]);
    }
}
