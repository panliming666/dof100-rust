//! Independent source card boundaries. The caller owns the shared command/
//! world gate and auction cache gate; each publication adopts surviving state
//! before touching transport. This core never combines assets, mail and confirm.
use crate::{
    ordinary3_cards::{self, CardAssetAction, CardClaimContext},
    ordinary3_combat::{DrawKind, LootRandom, TrustedLootRandom},
    ordinary3_session::{OrdinarySessionState, initialize_auction_cache},
    store::{JourneyDocument, NativeMysqlStore, StoreError},
    town_entry::EntryPacket,
};
use serde_json::Value;

#[derive(Clone, Copy, Debug)]
pub struct CardClock {
    pub unix_seconds: i64,
    pub ticks: i64,
}
impl CardClock {
    pub fn from_unix_millis(millis: u64) -> Result<Self, StoreError> {
        Ok(Self {
            unix_seconds: i64::try_from(millis / 1000).map_err(|_| StoreError::InvalidRecord)?,
            ticks: crate::room_session::entered_at_ticks(millis)?,
        })
    }
}
#[derive(Clone, Copy, Debug)]
pub enum CardCommandAction {
    Claim,
    Choice,
    Automatic { poll_ticks: i64 },
    ExitFree,
    ResumeMail,
}
pub struct CardCommandContext<'a> {
    pub action: CardCommandAction,
    pub body: &'a [u8],
    pub current_owner: bool,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CardStage {
    Guard,
    AssetSave,
    ReserveSave,
    FlagsAdopted,
    MailLoad,
    MailDocument,
    MailConfirm,
    MailAlarm,
    CorePacket,
    OwnersPublished,
}
#[derive(Clone, Copy, Debug)]
pub struct CardServiceFault {
    pub stage: CardStage,
    pub error: StoreError,
}
pub struct CardPublication {
    pub stage: CardStage,
    pub state: OrdinarySessionState,
    pub packets: Vec<EntryPacket>,
}
pub struct CardSessionResult {
    pub state: OrdinarySessionState,
    pub town_exit_requested: bool,
    pub close_transport: bool,
    pub failure: Option<CardServiceFault>,
    pub caught: Vec<CardServiceFault>,
}
fn fault(stage: CardStage, error: StoreError) -> CardServiceFault {
    CardServiceFault { stage, error }
}
/// Source CAS compares the exact current runtime StateJson for id/account.
/// Value-equivalent whitespace or escaped keys are not interchangeable.
pub fn selected_matches_current(
    snapshot: &crate::store::NativeAccountSnapshot,
    selected: &crate::store::CharacterRecord,
) -> Result<bool, StoreError> {
    let Some(current) = snapshot
        .characters
        .iter()
        .find(|row| row.id == selected.id && row.account_id == selected.account_id)
    else {
        return Ok(false);
    };
    let view = crate::selection_switch::source_selected_runtime(snapshot, current)?;
    Ok(view.state_json == selected.state_json)
}
fn publish<P>(
    result: &mut CardSessionResult,
    stage: CardStage,
    packets: Vec<EntryPacket>,
    publisher: &mut P,
) -> Result<(), CardServiceFault>
where
    P: FnMut(CardPublication) -> Result<(), StoreError>,
{
    publisher(CardPublication {
        stage,
        state: result.state.clone(),
        packets,
    })
    .map_err(|error| fault(stage, error))
}
fn caught(
    result: &mut CardSessionResult,
    stage: CardStage,
    error: StoreError,
) -> Result<(), CardServiceFault> {
    match error {
        StoreError::Unavailable | StoreError::RevisionConflict => {
            result.caught.push(fault(stage, error));
            Ok(())
        }
        error => Err(fault(stage, error)),
    }
}
struct ReplayRandom<'a, R> {
    source: &'a mut R,
    draws: Vec<(DrawKind, i64, i64, i64)>,
    at: usize,
}
impl<R: LootRandom> LootRandom for ReplayRandom<'_, R> {
    fn draw(&mut self, kind: DrawKind, min: i64, max: i64) -> Result<i64, StoreError> {
        let value = if let Some(&(old_kind, old_min, old_max, value)) = self.draws.get(self.at) {
            if (old_kind, old_min, old_max) != (kind, min, max) {
                return Err(StoreError::InvalidRecord);
            }
            value
        } else {
            let value = self.source.draw(kind, min, max)?;
            if value < min || value >= max {
                return Err(StoreError::InvalidRecord);
            }
            self.draws.push((kind, min, max, value));
            value
        };
        self.at += 1;
        Ok(value)
    }
}
pub fn execute<P, C>(
    store: &NativeMysqlStore,
    state: OrdinarySessionState,
    context: &CardCommandContext<'_>,
    clock: C,
    publisher: P,
) -> CardSessionResult
where
    P: FnMut(CardPublication) -> Result<(), StoreError>,
    C: FnMut() -> CardClock,
{
    execute_observed(
        store,
        state,
        context,
        &mut TrustedLootRandom,
        clock,
        publisher,
    )
}
/// Captured source choices enter only through this explicit test/catalog edge.
pub fn execute_observed<P, C, R>(
    store: &NativeMysqlStore,
    state: OrdinarySessionState,
    context: &CardCommandContext<'_>,
    random: &mut R,
    mut clock: C,
    mut publisher: P,
) -> CardSessionResult
where
    P: FnMut(CardPublication) -> Result<(), StoreError>,
    C: FnMut() -> CardClock,
    R: LootRandom,
{
    let mut result = CardSessionResult {
        state,
        town_exit_requested: false,
        close_transport: false,
        failure: None,
        caught: Vec::new(),
    };
    let mut random = ReplayRandom {
        source: random,
        draws: Vec::new(),
        at: 0,
    };
    let completed = if matches!(context.action, CardCommandAction::ResumeMail) {
        deliver(store, &mut result, &mut clock, &mut publisher)
    } else {
        core(
            store,
            &mut result,
            context,
            &mut random,
            &mut clock,
            &mut publisher,
        )
    };
    if let Err(error) = completed {
        result.close_transport = true;
        result.failure = Some(error);
    }
    result
}
fn core<P, C, R>(
    store: &NativeMysqlStore,
    result: &mut CardSessionResult,
    context: &CardCommandContext<'_>,
    random: &mut ReplayRandom<'_, R>,
    clock: &mut C,
    publisher: &mut P,
) -> Result<(), CardServiceFault>
where
    P: FnMut(CardPublication) -> Result<(), StoreError>,
    C: FnMut() -> CardClock,
    R: LootRandom,
{
    let original = result.state.clone();
    let action = match context.action {
        CardCommandAction::Claim => CardAssetAction::Claim,
        CardCommandAction::Choice => CardAssetAction::Choice,
        CardCommandAction::Automatic { poll_ticks } => CardAssetAction::Automatic(poll_ticks),
        CardCommandAction::ExitFree => CardAssetAction::Exit,
        CardCommandAction::ResumeMail => unreachable!(),
    };
    if !original
        .snapshot
        .characters
        .iter()
        .any(|r| r.id == original.character.id && r.account_id == original.character.account_id)
    {
        return Err(fault(CardStage::Guard, StoreError::InvalidRecord));
    }
    if original.snapshot.account.id != original.character.account_id {
        return Err(fault(CardStage::Guard, StoreError::InvalidRecord));
    }
    let plan = |asset, reserve, at: CardClock, random: &mut ReplayRandom<'_, R>| {
        random.at = 0;
        ordinary3_cards::plan_assets(
            &original.snapshot,
            &original.character,
            context.body,
            &CardClaimContext {
                runtime: &original.runtime,
                cards: &original.runtime.cards,
                current_owner: context.current_owner,
                now: at.unix_seconds,
                now_ticks: at.ticks,
                mailbox: None,
                persisted_mailbox: None,
                asset_store_ok: asset,
                reserve_store_ok: reserve,
                mail_store_ok: false,
                confirm_store_ok: false,
            },
            action,
            random,
        )
        .map_err(|e| fault(CardStage::Guard, e))
    };
    let first = plan(false, false, clock(), random)?;
    let matches =
        if first.grant.asset_candidate.is_some() || first.grant.reserve_candidate.is_some() {
            selected_matches_current(&original.snapshot, &original.character)
                .map_err(|e| fault(CardStage::Guard, e))?
        } else {
            true
        };
    let mut asset_ok = false;
    let mut reserve_ok = false;
    if let Some(candidate) = first.grant.asset_candidate.as_ref() {
        if matches {
            match store.save_native_world_stage(
                &result.state.snapshot,
                &candidate.character,
                &candidate.globals,
                true,
            ) {
                Ok(saved) => {
                    result.state.snapshot = saved.snapshot;
                    asset_ok = true;
                }
                Err(error) => caught(result, CardStage::AssetSave, error)?,
            }
        } else {
            result
                .caught
                .push(fault(CardStage::AssetSave, StoreError::RevisionConflict));
        }
    }
    if !asset_ok && let Some(candidate) = first.grant.reserve_candidate.as_ref() {
        if matches {
            match store.save_native_world_stage(
                &result.state.snapshot,
                &candidate.character,
                &candidate.globals,
                true,
            ) {
                Ok(saved) => {
                    result.state.snapshot = saved.snapshot;
                    reserve_ok = true;
                }
                Err(error) => caught(result, CardStage::ReserveSave, error)?,
            }
        } else {
            result
                .caught
                .push(fault(CardStage::ReserveSave, StoreError::RevisionConflict));
        }
    }
    let plan = plan(asset_ok, reserve_ok, clock(), random)?;
    let published = plan
        .grant
        .cards
        .round
        .as_ref()
        .map(|r| (r.published_free.clone(), r.published_paid.clone()));
    let mut runtime = plan.grant.runtime;
    if let Some(round) = runtime.cards.round.as_mut() {
        if let Some(before) = original.runtime.cards.round.as_ref() {
            round.published_free = before.published_free.clone();
            round.published_paid = before.published_paid.clone();
        } else {
            round.published_free.clear();
            round.published_paid.clear();
        }
    }
    result.state.character = plan.grant.character;
    result.state.runtime = runtime;
    publish(result, CardStage::FlagsAdopted, Vec::new(), publisher)?;
    // ClaimFreeCard delivers only when it actually reaches the successful
    // grant/replay branch, not on a repeated already chosen tile.
    let newly_free =
        !original.runtime.cards.free_card_claimed && result.state.runtime.cards.free_card_claimed;
    if newly_free {
        deliver(store, result, clock, publisher)?;
    }
    for packet in plan.grant.packets {
        let owners = packet.class == 1 && packet.opcode == 71 && packet.body.first() == Some(&1);
        let exit = packet.class == 1
            && packet.opcode == 72
            && packet.body.get(..2) == Some([1, 1].as_slice());
        if owners && let Some(round) = result.state.runtime.cards.round.as_mut() {
            round.begin_owner_publication(result.state.character.id);
        }
        publish(result, CardStage::CorePacket, vec![packet], publisher)?;
        if owners {
            if let (Some(round), Some((free, paid))) = (
                result.state.runtime.cards.round.as_mut(),
                published.as_ref(),
            ) {
                round.published_free = free.clone();
                round.published_paid = paid.clone();
            }
            publish(result, CardStage::OwnersPublished, Vec::new(), publisher)?;
        }
        if exit {
            result.town_exit_requested = plan.town_exit_requested;
        }
    }
    Ok(())
}
fn deliver<P, C>(
    store: &NativeMysqlStore,
    result: &mut CardSessionResult,
    clock: &mut C,
    publisher: &mut P,
) -> Result<(), CardServiceFault>
where
    P: FnMut(CardPublication) -> Result<(), StoreError>,
    C: FnMut() -> CardClock,
{
    let row = result.state.character.clone();
    if row.account_id != result.state.snapshot.account.id
        || !row.state_json.contains("pending_story_card_mail")
    {
        return Ok(());
    }
    initialize_auction_cache(store, &mut result.state)
        .map_err(|e| fault(CardStage::MailLoad, e))?;
    publish(result, CardStage::MailLoad, Vec::new(), publisher)?;
    let state = row.state().map_err(|e| fault(CardStage::MailConfirm, e))?;
    if !selected_matches_current(&result.state.snapshot, &row)
        .map_err(|e| fault(CardStage::MailConfirm, e))?
    {
        return Ok(());
    }
    let Some(queue) = state
        .get("pending_story_card_mail")
        .and_then(Value::as_object)
    else {
        return Ok(());
    };
    let mut confirmed = Vec::new();
    let mut sent = false;
    for (key, item) in queue {
        let cached = result
            .state
            .auction
            .as_ref()
            .ok_or_else(|| fault(CardStage::MailLoad, StoreError::InvalidRecord))?;
        let document = cached
            .document
            .as_ref()
            .ok_or_else(|| fault(CardStage::MailLoad, StoreError::InvalidRecord))?;
        let Some(attempt) =
            ordinary3_cards::mail_entry(&row, key, item, document, clock().unix_seconds)
                .map_err(|e| fault(CardStage::MailDocument, e))?
        else {
            continue;
        };
        if let Some(candidate) = attempt.document {
            match store.commit_auction_document(cached, candidate) {
                Ok(saved) => {
                    result.state.auction = Some(saved);
                    sent = true;
                }
                Err(error) => {
                    let revision = cached.revision;
                    result.state.auction = Some(JourneyDocument {
                        revision,
                        document: Some(attempt.failed_cache),
                    });
                    caught(result, CardStage::MailDocument, error)?;
                    publish(result, CardStage::MailDocument, Vec::new(), publisher)?;
                    break;
                }
            }
            publish(result, CardStage::MailDocument, Vec::new(), publisher)?;
        }
        confirmed.push((key.clone(), attempt.marker));
    }
    if !confirmed.is_empty() {
        let mut next = state;
        let pending = next
            .get_mut("pending_story_card_mail")
            .and_then(Value::as_object_mut)
            .ok_or_else(|| fault(CardStage::MailConfirm, StoreError::InvalidRecord))?;
        for (key, _) in &confirmed {
            pending.remove(key);
        }
        if pending.is_empty() {
            next.as_object_mut()
                .ok_or_else(|| fault(CardStage::MailConfirm, StoreError::InvalidRecord))?
                .remove("pending_story_card_mail");
        }
        let candidate = crate::ordinary3_pickup::commit_candidate(
            &result.state.snapshot,
            &row,
            next,
            clock().unix_seconds,
        )
        .map_err(|e| fault(CardStage::MailConfirm, e))?;
        match store.save_native_world_stage(
            &result.state.snapshot,
            &candidate,
            &result.state.snapshot.globals,
            true,
        ) {
            Ok(saved) => {
                result.state.snapshot = saved.snapshot;
                result.state.character = crate::selection_switch::source_selected_runtime(
                    &result.state.snapshot,
                    &saved.character,
                )
                .map_err(|e| fault(CardStage::MailConfirm, e))?;
                result.state.runtime.accepted_quests = crate::quests::accepted_ids(
                    &result
                        .state
                        .character
                        .state()
                        .map_err(|e| fault(CardStage::MailConfirm, e))?,
                )
                .map_err(|e| fault(CardStage::MailConfirm, e))?;
                let markers = result
                    .state
                    .auction
                    .as_mut()
                    .and_then(|a| a.document.as_mut())
                    .and_then(|v| v.get_mut("StoryCardDeliveries"))
                    .and_then(Value::as_array_mut)
                    .ok_or_else(|| fault(CardStage::MailConfirm, StoreError::InvalidRecord))?;
                markers.retain(|v| {
                    !confirmed
                        .iter()
                        .any(|(_, marker)| v.as_str() == Some(marker))
                });
            }
            Err(error) => caught(result, CardStage::MailConfirm, error)?,
        }
        publish(result, CardStage::MailConfirm, Vec::new(), publisher)?;
    }
    if sent {
        let document = result
            .state
            .auction
            .as_ref()
            .and_then(|a| a.document.as_ref())
            .ok_or_else(|| fault(CardStage::MailAlarm, StoreError::InvalidRecord))?;
        let packet = ordinary3_cards::unread_mail(document, &row, clock().unix_seconds)
            .map_err(|e| fault(CardStage::MailAlarm, e))?;
        publish(result, CardStage::MailAlarm, vec![packet], publisher)?;
    }
    Ok(())
}

#[cfg(test)]
mod synthetic_card_publication_test {
    use super::*;
    use crate::{
        adventure_session::{AdventureProgress, AdventureSession},
        room_loading::RoomRuntime,
        store::{AccountRecord, CharacterRecord, NativeAccountSnapshot},
    };
    use serde_json::json;
    use std::collections::BTreeMap;

    fn synthetic_result() -> CardSessionResult {
        let character = CharacterRecord {
            id: 1,
            account_id: "synthetic".into(),
            slot: 0,
            name: "Synthetic".into(),
            level: 1,
            job: 0,
            state_json: json!({"synthetic_marker": 7}).to_string(),
            favorite_slot: 0,
            other: BTreeMap::new(),
        };
        CardSessionResult {
            state: OrdinarySessionState {
                snapshot: NativeAccountSnapshot {
                    revision: 2,
                    globals: json!({}),
                    account: AccountRecord {
                        id: "synthetic".into(),
                        created: 0,
                        password_hash: None,
                        other: BTreeMap::new(),
                    },
                    characters: vec![character.clone()],
                },
                character,
                runtime: RoomRuntime::default(),
                adventure: AdventureSession {
                    challenge_award_pending: false,
                    last_challenge_state: String::new(),
                    owner: 1,
                    day: 0,
                    progress: AdventureProgress {
                        level: 0,
                        experience: 0,
                        next: 0,
                        capsule: 0,
                        points: 0,
                        point_units: 0,
                        glory: 0,
                        coins: 0,
                        materials: json!({}),
                    },
                    challenges: vec![],
                    mastery_level: 0,
                    last_mastery_experience: 0,
                },
                auction: None,
                journey_shown: None,
            },
            town_exit_requested: false,
            close_transport: false,
            failure: None,
            caught: vec![],
        }
    }

    #[test]
    fn failed_publication_preserves_adopted_state() {
        let mut result = synthetic_result();
        let mut observed = vec![];
        let mut publisher = |event: CardPublication| {
            observed.push((
                event.stage,
                event.state.snapshot.revision,
                event.state.character.state_json,
            ));
            if event.stage == CardStage::CorePacket {
                Err(StoreError::Unavailable)
            } else {
                Ok(())
            }
        };
        publish(&mut result, CardStage::AssetSave, vec![], &mut publisher).unwrap();
        let next = json!({"synthetic_marker": 8}).to_string();
        result.state.character.state_json = next.clone();
        result.state.snapshot.characters[0].state_json = next.clone();
        result.state.snapshot.revision = 3;
        let failed =
            publish(&mut result, CardStage::CorePacket, vec![], &mut publisher).unwrap_err();

        assert_eq!(failed.stage, CardStage::CorePacket);
        assert_eq!(failed.error, StoreError::Unavailable);
        assert_eq!(
            observed,
            vec![
                (
                    CardStage::AssetSave,
                    2,
                    json!({"synthetic_marker": 7}).to_string()
                ),
                (CardStage::CorePacket, 3, next.clone()),
            ]
        );
        assert_eq!(result.state.snapshot.revision, 3);
        assert_eq!(result.state.character.state_json, next);
        assert_eq!(
            result.state.character.state_json,
            result.state.snapshot.characters[0].state_json
        );
    }

    #[test]
    fn recoverable_failures_record_only_their_stage() {
        let mut result = synthetic_result();
        caught(
            &mut result,
            CardStage::MailDocument,
            StoreError::Unavailable,
        )
        .unwrap();
        caught(
            &mut result,
            CardStage::MailConfirm,
            StoreError::RevisionConflict,
        )
        .unwrap();
        assert_eq!(result.caught.len(), 2);
        assert_eq!(result.caught[0].stage, CardStage::MailDocument);
        assert_eq!(result.caught[0].error, StoreError::Unavailable);
        assert_eq!(result.caught[1].stage, CardStage::MailConfirm);
        assert_eq!(result.caught[1].error, StoreError::RevisionConflict);

        let fatal =
            caught(&mut result, CardStage::MailAlarm, StoreError::InvalidRecord).unwrap_err();
        assert_eq!(fatal.stage, CardStage::MailAlarm);
        assert_eq!(fatal.error, StoreError::InvalidRecord);
        assert_eq!(result.caught.len(), 2);
        assert_eq!(result.state.snapshot.revision, 2);
        assert_eq!(
            result.state.character.state_json,
            json!({"synthetic_marker": 7}).to_string()
        );
    }
}

#[cfg(test)]
mod synthetic_card_timing_test {
    use super::CardClock;
    use crate::store::StoreError;

    #[test]
    fn card_clock_keeps_seconds_and_precise_ticks_separate() {
        let start = CardClock::from_unix_millis(0).unwrap();
        let later = CardClock::from_unix_millis(1_501).unwrap();
        assert_eq!(start.unix_seconds, 0);
        assert_eq!(later.unix_seconds, 1);
        assert_eq!(later.ticks - start.ticks, 15_010_000);

        let following = CardClock::from_unix_millis(1_502).unwrap();
        assert_eq!(following.unix_seconds, later.unix_seconds);
        assert_eq!(following.ticks - later.ticks, 10_000);
    }

    #[test]
    fn card_clock_rejects_overflowing_tick_conversion() {
        assert!(matches!(
            CardClock::from_unix_millis(u64::MAX),
            Err(StoreError::InvalidRecord)
        ));
        assert!(matches!(
            CardClock::from_unix_millis(i64::MAX as u64),
            Err(StoreError::InvalidRecord)
        ));
    }
}
