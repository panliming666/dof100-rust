use dof100_domain::{
    AccountId, CharacterId, NativeRealmKey,
    native_dgn3_ground_ledger::{
        NativeDgn3GroundLedger, NativeDgn3GroundLedgerError as E, NativeDgn3GroundLedgerStamp,
    },
    native_dgn3_ground_roll::{
        NativeDgn3GroundFacts, NativeDgn3GroundRollCandidate, plan_native_dgn3_ground_roll,
    },
    native_early_story3145::{
        ActorObservation, CurrentRoomObservation, DUNGEON, FIRST_MAP, MAZE, QUEST, room, route,
    },
    native_early_story3145_run::{
        AdmissionObservation, CombatObservation, EarlyStoryRunObservation, LoadObservation,
        MoveObservation,
    },
    native_story::{RoomPhase, StoryEntry},
};
use std::num::NonZeroU64;

fn nz(v: u64) -> NonZeroU64 {
    NonZeroU64::new(v).unwrap()
}
fn realm() -> NativeRealmKey {
    NativeRealmKey::new(nz(1))
}
fn run(stamp: u64) -> EarlyStoryRunObservation {
    EarlyStoryRunObservation::start(AdmissionObservation {
        entry: StoryEntry {
            account: AccountId::new(1).unwrap(),
            character: CharacterId::new(3).unwrap(),
            stamp: nz(stamp),
        },
        quest: QUEST,
        dungeon: DUNGEON,
        maze: MAZE,
        first_map: FIRST_MAP,
        original_admission_confirmed: true,
    })
    .unwrap()
}
fn load(run: &mut EarlyStoryRunObservation) {
    run.observe_load(LoadObservation {
        visit: run.visit(),
        original_load_confirmed: true,
    })
    .unwrap();
}
fn hop(run: &mut EarlyStoryRunObservation, to_map: u32) {
    run.observe_move(MoveObservation {
        from: run.visit(),
        to_map,
        original_move_confirmed: true,
    })
    .unwrap();
}
fn death(run: &EarlyStoryRunObservation, placement: u16) -> CombatObservation {
    let template = room(QUEST, DUNGEON, MAZE, run.visit().map)
        .unwrap()
        .actors
        .iter()
        .find(|a| a.placement == placement)
        .unwrap()
        .template;
    CombatObservation {
        visit: run.visit(),
        placement,
        template,
        original_death_confirmed: true,
    }
}
fn roll(event: CombatObservation, tape: &[u64]) -> NativeDgn3GroundRollCandidate {
    let entry = event.visit.entry;
    let current = CurrentRoomObservation {
        entry,
        quest: QUEST,
        dungeon: DUNGEON,
        maze: MAZE,
        map: event.visit.map,
        phase: RoomPhase::Loaded,
        selected: true,
        ordinary_story: true,
        active_eligible_quest: true,
        completed_quest: false,
    };
    let src = ActorObservation {
        entry,
        map: event.visit.map,
        placement: event.placement,
        template: event.template,
    };
    let facts = NativeDgn3GroundFacts {
        entry: Some(entry),
        job: Some(9),
        raw_grow: Some(0),
        character_level: Some(2),
        difficulty: Some(0),
        party_members: Some(1),
        world_rate_percent: Some(100),
        equipment_rate_percent: Some(100),
        first_death_observed: Some(true),
        ordinary_story_drop_enabled: Some(true),
        settlement_started: Some(false),
        settlement_published: Some(false),
        activity_drops_active: Some(false),
        mod_drops_active: Some(false),
        special_run_active: Some(false),
        opal_active: Some(false),
        growth_contract_active: Some(false),
    };
    let p = plan_native_dgn3_ground_roll(current, src, facts, tape).unwrap();
    assert_eq!(p.source(), src);
    assert_eq!(p.current(), current);
    assert_eq!(p.facts(), facts);
    p
}
const MISS: [u64; 9] = [986, 60, 50, 850, 830, 830, 830, 830, 830];
#[test]
fn zero_drop_death_replay_and_global_original_keys_survive_revisit() {
    let mut run = run(9);
    let initial = NativeDgn3GroundLedger::from_admitted_run(realm(), &run).unwrap();
    assert!(initial.observe_current_room(initial.stamp(), &run).is_err());
    load(&mut run);
    assert!(NativeDgn3GroundLedger::from_admitted_run(realm(), &run).is_err());
    let event = death(&run, 402);
    let no_drop = roll(event, &MISS);
    let first = initial
        .plan_death(initial.stamp(), &run, event, Some(&no_drop))
        .unwrap();
    assert_eq!(first.before(), &initial);
    assert!(first.changes_observation());
    assert!(first.appended().is_empty());
    assert_eq!(first.after().observed_death_count(), 1);
    assert_eq!(first.after().stamp().revision, 1);
    assert!(initial.all_rows().is_empty());
    run = first.next_run().clone();
    let ledger = first.after();
    let duplicate = ledger
        .plan_death(ledger.stamp(), &run, death(&run, 402), None)
        .unwrap();
    assert!(!duplicate.changes_observation());
    assert!(duplicate.appended().is_empty());
    assert_eq!(duplicate.next_run(), &run);
    assert_eq!(
        ledger
            .plan_death(ledger.stamp(), &run, death(&run, 402), Some(&no_drop))
            .err(),
        Some(E::RollOnReplay)
    );
    let event = death(&run, 403);
    let all = roll(event, &[0; 14]);
    let second = ledger
        .plan_death(ledger.stamp(), &run, event, Some(&all))
        .unwrap();
    assert_eq!(second.appended().len(), 9);
    assert_eq!(second.appended().first().unwrap().key(), 202000);
    assert_eq!(second.appended().first().unwrap().scene(), 2000);
    assert_eq!(second.appended().last().unwrap().key(), 202008);
    assert_eq!(second.after().observed_death_count(), 2);
    let first_rows = second.appended().to_vec();
    run = second.next_run().clone();
    let ledger = second.after();
    assert_eq!(
        ledger.observe_current_room(ledger.stamp(), &run).unwrap(),
        first_rows
    );
    hop(&mut run, 76122);
    assert!(ledger.observe_current_room(ledger.stamp(), &run).is_err());
    load(&mut run);
    assert!(
        ledger
            .observe_current_room(ledger.stamp(), &run)
            .unwrap()
            .is_empty()
    );
    let next_event = death(&run, 406);
    let gold = roll(next_event, &[0, 13, 60, 50, 850, 830, 830, 830, 830, 830]);
    let third = ledger
        .plan_death(ledger.stamp(), &run, next_event, Some(&gold))
        .unwrap();
    assert_eq!(third.appended().len(), 1);
    assert_eq!(third.appended()[0].key(), 202009);
    assert_eq!(third.appended()[0].scene(), 2009);
    let ledger = third.after();
    run = third.next_run().clone();
    assert_eq!(
        ledger.observe_current_room(ledger.stamp(), &run).unwrap(),
        third.appended()
    );
    hop(&mut run, 76121);
    load(&mut run);
    assert_eq!(
        ledger.observe_current_room(ledger.stamp(), &run).unwrap(),
        first_rows
    );
    assert_eq!(ledger.all_rows().len(), 10);
    assert!(
        ledger
            .plan_death(ledger.stamp(), &run, event, None)
            .is_err()
    ); // prior visit
    assert!(
        !ledger
            .plan_death(ledger.stamp(), &run, death(&run, 403), None)
            .unwrap()
            .changes_observation()
    );
}
#[test]
fn foreign_scope_stale_actor_mismatched_roll_and_unaccounted_death_rejected() {
    let mut actual = run(9);
    let ledger = NativeDgn3GroundLedger::from_admitted_run(realm(), &actual).unwrap();
    let first = death(&actual, 402);
    let roll0 = roll(first, &MISS);
    assert!(
        ledger
            .plan_death(ledger.stamp(), &actual, first, Some(&roll0))
            .is_err()
    );
    load(&mut actual);
    let first = death(&actual, 402);
    let other = death(&actual, 403);
    let other_roll = roll(other, &MISS);
    assert_eq!(
        ledger
            .plan_death(ledger.stamp(), &actual, first, Some(&other_roll))
            .err(),
        Some(E::SourceRollMismatch)
    );
    assert_eq!(
        ledger
            .plan_death(ledger.stamp(), &actual, first, None)
            .err(),
        Some(E::MissingRoll)
    );
    let mut foreign = run(10);
    load(&mut foreign);
    assert_eq!(
        ledger
            .plan_death(ledger.stamp(), &foreign, death(&foreign, 402), Some(&roll0))
            .err(),
        Some(E::WrongScope)
    );
    let foreign_roll = roll(death(&foreign, 402), &MISS);
    assert_eq!(
        ledger
            .plan_death(ledger.stamp(), &actual, first, Some(&foreign_roll))
            .err(),
        Some(E::SourceRollMismatch)
    );
    let wrong = NativeDgn3GroundLedgerStamp {
        realm: NativeRealmKey::new(nz(2)),
        ..ledger.stamp()
    };
    assert_eq!(
        ledger.plan_death(wrong, &actual, first, Some(&roll0)).err(),
        Some(E::WrongScope)
    );
    let valid = ledger
        .plan_death(ledger.stamp(), &actual, first, Some(&roll0))
        .unwrap();
    let live = valid.after();
    actual = valid.next_run().clone();
    assert_eq!(
        live.plan_death(ledger.stamp(), &actual, other, Some(&other_roll))
            .err(),
        Some(E::WrongScope)
    );
    actual.observe_combat(other).unwrap(); // observed elsewhere without corresponding ledger append
    assert_eq!(
        live.plan_death(live.stamp(), &actual, death(&actual, 404), None)
            .err(),
        Some(E::InconsistentRun)
    );
    assert_eq!(live.observed_death_count(), 1);
    assert!(live.all_rows().is_empty());
}
#[test]
fn full_source_route_maximum_never_duplicates_global_record_ids() {
    let mut run = run(7);
    let mut ledger = NativeDgn3GroundLedger::from_admitted_run(realm(), &run).unwrap();
    let mut count = 0;
    for room in route(QUEST, DUNGEON, MAZE).unwrap() {
        if run.visit().map != room.map {
            hop(&mut run, room.map);
        }
        load(&mut run);
        for actor in room.actors.iter().filter(|a| a.hostile) {
            let event = death(&run, actor.placement);
            let tape = if actor.boss { vec![0; 16] } else { vec![0; 14] };
            let candidate = roll(event, &tape);
            let pending = ledger
                .plan_death(ledger.stamp(), &run, event, Some(&candidate))
                .unwrap();
            count += 1;
            ledger = pending.after().clone();
            run = pending.next_run().clone();
        }
    }
    assert_eq!(count, 28);
    assert_eq!(ledger.observed_death_count(), 28);
    assert_eq!(ledger.stamp().revision, 28);
    assert_eq!(ledger.all_rows().len(), 253);
    for (i, row) in ledger.all_rows().iter().enumerate() {
        assert_eq!(row.scene(), 2000 + i as u16);
        assert_eq!(row.key(), 202000 + i as u32);
    }
    assert_eq!(
        ledger
            .observe_current_room(ledger.stamp(), &run)
            .unwrap()
            .len(),
        10
    );
}

mod pickup {
    use super::*;
    use dof100_domain::native_dgn3_ground_pickup::{
        NativeDgn3GroundLifecycleObservation as Lifecycle, NativeDgn3PickupDecision as Decision,
        NativeDgn3PickupObservationError as PickupError, NativeDgn3PickupObservationRequest,
        NativeDgn3PreviouslyObservedKind as PriorKind, NativeDgn3PreviouslyObservedPickup,
        observe_native_dgn3_pickup,
    };
    use dof100_domain::native_dgn3_ground_roll::NativeDgn3GroundKind;

    fn rows() -> (EarlyStoryRunObservation, NativeDgn3GroundLedger) {
        let mut run = run(9);
        let ledger = NativeDgn3GroundLedger::from_admitted_run(realm(), &run).unwrap();
        load(&mut run);
        let event = death(&run, 402);
        let all = roll(event, &[0; 14]);
        let pending = ledger
            .plan_death(ledger.stamp(), &run, event, Some(&all))
            .unwrap();
        (pending.next_run().clone(), pending.after().clone())
    }

    fn request(
        run: &EarlyStoryRunObservation,
        ledger: &NativeDgn3GroundLedger,
        key: u32,
    ) -> NativeDgn3PickupObservationRequest {
        NativeDgn3PickupObservationRequest {
            stamp: ledger.stamp(),
            visit: run.visit(),
            key,
        }
    }

    #[test]
    fn pickup_source_rows_only_and_lifecycle_is_descriptive() {
        let (run, ledger) = rows();
        let before = ledger.clone();
        let req = request(&run, &ledger, 202000);
        let gold = observe_native_dgn3_pickup(&ledger, &run, req, Lifecycle::Unpicked).unwrap();
        assert_eq!(gold.request(), req);
        assert_eq!(gold.record(), ledger.all_rows()[0]);
        assert_eq!(gold.record().item().kind(), NativeDgn3GroundKind::Gold);
        assert_eq!(gold.record().item().item(), 0);
        assert_eq!(gold.record().item().count(), 26);
        assert_eq!(gold.decision(), Decision::FirstGoldIntent);

        let prior = NativeDgn3PreviouslyObservedPickup {
            identity: gold.source(),
            record: gold.record(),
            kind: PriorKind::Gold,
        };
        let replay = observe_native_dgn3_pickup(
            &ledger,
            &run,
            req,
            Lifecycle::PreviouslyObservedPicked(prior),
        )
        .unwrap();
        assert_eq!(replay.decision(), Decision::ObservedGoldReplay);
        assert_eq!(replay.record(), gold.record());

        let req = request(&run, &ledger, 202001);
        let item = observe_native_dgn3_pickup(&ledger, &run, req, Lifecycle::Unpicked).unwrap();
        assert_eq!(
            item.record().item().kind(),
            NativeDgn3GroundKind::OrdinaryStack
        );
        assert_eq!(item.record().item().count(), 1);
        assert_eq!(item.decision(), Decision::FirstOrdinaryBagIntent);
        // A synthetic descriptive slot, not the actual allocation of this
        // DGN3 item. The real independent original C43 oracle uses slot121 for
        // item3221 in map16408, not this source-generated stack.
        let item_prior = NativeDgn3PreviouslyObservedPickup {
            identity: item.source(),
            record: item.record(),
            kind: PriorKind::OrdinaryBag { saved_slot: 121 },
        };
        assert_eq!(
            observe_native_dgn3_pickup(
                &ledger,
                &run,
                req,
                Lifecycle::PreviouslyObservedPicked(item_prior),
            )
            .unwrap()
            .decision(),
            Decision::ObservedOrdinaryBagReplay { saved_slot: 121 }
        );
        for key in [770001, 770002, 0, 202009] {
            assert_eq!(
                observe_native_dgn3_pickup(
                    &ledger,
                    &run,
                    request(&run, &ledger, key),
                    Lifecycle::Unpicked,
                ),
                Err(PickupError::UnknownGroundKey)
            );
        }
        assert_eq!(
            observe_native_dgn3_pickup(&ledger, &run, req, Lifecycle::Unknown),
            Err(PickupError::LifecycleUnknown)
        );
        assert_eq!(
            observe_native_dgn3_pickup(&ledger, &run, req, Lifecycle::OutcomeUnknown),
            Err(PickupError::OutcomeUnknown)
        );
        assert_eq!(ledger, before);
        // No fictional picked mutation: a repeated descriptive first intent
        // remains an intent, never an actual pickup or receipt.
        assert_eq!(
            observe_native_dgn3_pickup(&ledger, &run, req, Lifecycle::Unpicked).unwrap(),
            item
        );
    }

    #[test]
    fn prior_world_material_pickup_observation_is_not_the_current_bag_count_or_slot() {
        use dof100_domain::{ItemId, NativeBagState, NativeStack};

        let (run, ledger) = rows();
        let ledger_before = ledger.clone();
        // Original DGN3 world roll source explicitly contains material3030;
        // this is not the separate C# map16408 item3221 cargo oracle.
        let source = ledger
            .all_rows()
            .iter()
            .copied()
            .find(|row| row.item().item() == 3030)
            .unwrap();
        assert_eq!(source.item().kind(), NativeDgn3GroundKind::StoryMaterial);
        assert_eq!(source.item().count(), 1);
        let req = request(&run, &ledger, source.key());
        let first = observe_native_dgn3_pickup(&ledger, &run, req, Lifecycle::Unpicked).unwrap();
        assert_eq!(first.record(), source);
        assert_eq!(first.decision(), Decision::FirstOrdinaryBagIntent);
        // An independently supplied *historical descriptive* recipient slot.
        // Neither first nor replay grants anything or establishes present bag state.
        let prior = NativeDgn3PreviouslyObservedPickup {
            identity: first.source(),
            record: source,
            kind: PriorKind::OrdinaryBag { saved_slot: 121 },
        };
        let replay = observe_native_dgn3_pickup(
            &ledger,
            &run,
            req,
            Lifecycle::PreviouslyObservedPicked(prior),
        )
        .unwrap();
        assert_eq!(
            replay.decision(),
            Decision::ObservedOrdinaryBagReplay { saved_slot: 121 }
        );
        assert_eq!(replay.record().item().count(), 1);

        fn stack(slot: u16, item: u64, quantity: u64) -> NativeStack {
            NativeStack {
                slot,
                item: ItemId::new(item).unwrap(),
                quantity,
            }
        }
        fn bag(rows: Vec<NativeStack>, locks: &[u16]) -> NativeBagState {
            NativeBagState::restore(0, rows, locks.iter().copied(), [], NonZeroU64::MIN).unwrap()
        }
        // These are separate legal synthetic current-material observations,
        // not actual results of a drop, movement, or return-to-town operation.
        let present = bag(vec![stack(121, 3030, 37)], &[]);
        let split = bag(vec![stack(121, 3030, 3), stack(124, 3030, 34)], &[]);
        let moved = bag(vec![stack(124, 3030, 37)], &[]);
        let changed_template = bag(vec![stack(121, 3028, 9), stack(124, 3030, 37)], &[]);
        let now_locked = bag(vec![stack(121, 3030, 37)], &[121]);
        for observed in [&present, &split, &moved, &changed_template, &now_locked] {
            let unchanged = (*observed).clone();
            // Every observation still has a total of 37 ordinary material.
            // The exact slot count and lock, not this aggregate or old drop
            // count, are needed for a future legal cargo source check.
            assert_eq!(
                observed
                    .stacks()
                    .iter()
                    .filter(|row| row.item.get() == 3030)
                    .map(|row| row.quantity)
                    .sum::<u64>(),
                37
            );
            assert_eq!(observed, &unchanged);
        }
        assert_eq!(present.slot_identity(121).unwrap().quantity, 37);
        assert_eq!(split.slot_identity(121).unwrap().quantity, 3);
        assert_eq!(split.slot_identity(124).unwrap().quantity, 34);
        assert!(moved.slot_identity(121).is_none());
        assert_eq!(moved.slot_identity(124).unwrap().quantity, 37);
        assert_eq!(
            changed_template.slot_identity(121).unwrap().item.get(),
            3028
        );
        assert_eq!(now_locked.slot_identity(121).unwrap().quantity, 37);
        assert!(now_locked.locked_slots().any(|slot| slot == 121));
        // Same old observation remains only a historical description; it
        // cannot be used to decide a deposit, resync, actual current ownership,
        // or an actual new pickup. All source and bag evidence is immutable.
        assert_eq!(
            observe_native_dgn3_pickup(
                &ledger,
                &run,
                req,
                Lifecycle::PreviouslyObservedPicked(prior),
            )
            .unwrap(),
            replay
        );
        assert_eq!(ledger, ledger_before);
    }

    #[test]
    fn pickup_prior_record_kind_and_scope_must_match() {
        let (run, ledger) = rows();
        let req = request(&run, &ledger, 202000);
        let gold = observe_native_dgn3_pickup(&ledger, &run, req, Lifecycle::Unpicked).unwrap();
        let prior = NativeDgn3PreviouslyObservedPickup {
            identity: gold.source(),
            record: gold.record(),
            kind: PriorKind::Gold,
        };
        let sibling = NativeDgn3PreviouslyObservedPickup {
            record: ledger.all_rows()[1],
            ..prior
        };
        let wrong_realm = NativeDgn3PreviouslyObservedPickup {
            identity: dof100_domain::native_dgn3_ground_pickup::NativeDgn3PickupSourceIdentity {
                realm: NativeRealmKey::new(nz(2)),
                ..prior.identity
            },
            ..prior
        };
        let wrong_kind = NativeDgn3PreviouslyObservedPickup {
            kind: PriorKind::OrdinaryBag { saved_slot: 121 },
            ..prior
        };
        for wrong in [sibling, wrong_realm, wrong_kind] {
            assert_eq!(
                observe_native_dgn3_pickup(
                    &ledger,
                    &run,
                    req,
                    Lifecycle::PreviouslyObservedPicked(wrong),
                ),
                Err(PickupError::PriorObservationMismatch)
            );
        }
        let req = request(&run, &ledger, 202001);
        let item = observe_native_dgn3_pickup(&ledger, &run, req, Lifecycle::Unpicked).unwrap();
        for wrong in [
            PriorKind::Gold,
            PriorKind::OrdinaryBag {
                saved_slot: u16::MAX,
            },
        ] {
            let wrong = NativeDgn3PreviouslyObservedPickup {
                identity: item.source(),
                record: item.record(),
                kind: wrong,
            };
            assert_eq!(
                observe_native_dgn3_pickup(
                    &ledger,
                    &run,
                    req,
                    Lifecycle::PreviouslyObservedPicked(wrong),
                ),
                Err(PickupError::PriorObservationMismatch)
            );
        }
    }

    #[test]
    fn pickup_only_current_loaded_visit_and_same_death_epoch() {
        let (mut run, ledger) = rows();
        let req = request(&run, &ledger, 202000);
        let picked = observe_native_dgn3_pickup(&ledger, &run, req, Lifecycle::Unpicked).unwrap();
        let prior = NativeDgn3PreviouslyObservedPickup {
            identity: picked.source(),
            record: picked.record(),
            kind: PriorKind::Gold,
        };
        hop(&mut run, 76122);
        assert_eq!(
            observe_native_dgn3_pickup(&ledger, &run, req, Lifecycle::Unpicked),
            Err(PickupError::WrongVisit)
        );
        assert_eq!(
            observe_native_dgn3_pickup(
                &ledger,
                &run,
                request(&run, &ledger, req.key),
                Lifecycle::Unpicked,
            ),
            Err(PickupError::Ground(E::InconsistentRun))
        );
        load(&mut run);
        assert_eq!(
            observe_native_dgn3_pickup(
                &ledger,
                &run,
                request(&run, &ledger, req.key),
                Lifecycle::Unpicked,
            ),
            Err(PickupError::UnknownGroundKey)
        );
        hop(&mut run, 76121);
        load(&mut run);
        assert_eq!(
            observe_native_dgn3_pickup(&ledger, &run, req, Lifecycle::Unpicked),
            Err(PickupError::WrongVisit)
        );
        let current = request(&run, &ledger, req.key);
        assert_eq!(
            observe_native_dgn3_pickup(
                &ledger,
                &run,
                current,
                Lifecycle::PreviouslyObservedPicked(prior),
            )
            .unwrap()
            .decision(),
            Decision::ObservedGoldReplay
        );
        let stale = NativeDgn3PickupObservationRequest {
            stamp: NativeDgn3GroundLedgerStamp {
                revision: 0,
                ..current.stamp
            },
            ..current
        };
        assert_eq!(
            observe_native_dgn3_pickup(&ledger, &run, stale, Lifecycle::Unpicked),
            Err(PickupError::Ground(E::WrongScope))
        );
        let mut foreign = super::run(10);
        load(&mut foreign);
        assert_eq!(
            observe_native_dgn3_pickup(
                &ledger,
                &foreign,
                request(&foreign, &ledger, req.key),
                Lifecycle::Unpicked,
            ),
            Err(PickupError::Ground(E::WrongScope))
        );
        assert_eq!(ledger.all_rows().len(), 9);
    }
}
