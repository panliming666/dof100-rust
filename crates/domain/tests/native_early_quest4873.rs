use dof100_domain::{AccountId, CharacterId, native_early_quest4873::*};

fn scope() -> QuestScope {
    QuestScope {
        owner: AccountId::new(1).unwrap(),
        character: CharacterId::new(2).unwrap(),
        revision: 5,
    }
}

fn snapshot<'a>(accepted: &'a [u16], completed: &'a [u16]) -> QuestSnapshot<'a> {
    QuestSnapshot {
        scope: scope(),
        selected: true,
        ordinary_eligible: true,
        level: 2,
        accepted,
        completed,
        ready: false,
    }
}

fn destination() -> DestinationObservation {
    DestinationObservation {
        scope: scope(),
        town_phase: true,
        town: 38,
        area: 0,
        destination_npc: 1,
    }
}

#[test]
fn exact_original_new_offer_and_source_metadata() {
    assert_eq!(
        (QUEST, PREVIOUS, HIDE_ON_COMPLETE, MIN_LEVEL),
        (4873, 3145, 3156, 1)
    );
    assert_eq!(
        (
            ORIGIN_NPC,
            DESTINATION_NPC,
            DESTINATION_TOWN,
            DESTINATION_AREA
        ),
        (1247, 1, 38, 0)
    );
    assert_eq!(
        offer(snapshot(&[], &[]), scope()),
        Err(QuestError::MissingPrevious)
    );
    assert_eq!(
        offer(snapshot(&[], &[3145]), scope()),
        Ok(Offer::EligibleNew)
    );
    assert_eq!(
        offer(snapshot(&[], &[3145, 3156]), scope()),
        Err(QuestError::Hidden)
    );
    assert_eq!(
        offer(snapshot(&[], &[3145, 4873]), scope()),
        Err(QuestError::Completed)
    );
    assert_eq!(
        offer(
            QuestSnapshot {
                level: 0,
                ..snapshot(&[], &[3145])
            },
            scope()
        ),
        Err(QuestError::IneligibleCharacter)
    );
    assert_eq!(
        offer(snapshot(&[4873], &[3145]), scope()),
        Ok(Offer::AlreadyAccepted)
    );
}

#[test]
fn accepted_meeting_is_read_only_and_ready_replay_does_not_plan_another_write() {
    let active = snapshot(&[4873], &[3145]);
    assert_eq!(meeting(active, destination()), Ok(Meeting::MayRecordReady));
    assert!(!active.ready);
    assert_eq!(active.accepted, [4873]);
    assert_eq!(active.completed, [3145]);
    assert_eq!(
        meeting(
            QuestSnapshot {
                ready: true,
                ..active
            },
            destination()
        ),
        Ok(Meeting::AlreadyReady)
    );
    assert_eq!(
        meeting(snapshot(&[], &[3145]), destination()),
        Err(QuestError::NotAccepted)
    );
    assert_eq!(
        meeting(snapshot(&[4873], &[3145, 4873]), destination()),
        Err(QuestError::Completed)
    );
    assert_eq!(
        meeting(
            QuestSnapshot {
                ready: true,
                ..snapshot(&[], &[3145])
            },
            destination()
        ),
        Err(QuestError::InvalidSnapshot)
    );
    // Existing accepted entries are explicitly preserved by the original
    // source even when the new-offer hidden condition becomes true.
    let already = snapshot(&[4873], &[3145, 3156]);
    assert_eq!(offer(already, scope()), Ok(Offer::AlreadyAccepted));
    assert_eq!(meeting(already, destination()), Ok(Meeting::MayRecordReady));
}

#[test]
fn wrong_identity_location_and_current_state_fail_closed() {
    let active = snapshot(&[4873], &[3145]);
    let correct = destination();
    for foreign in [
        QuestScope {
            owner: AccountId::new(9).unwrap(),
            ..scope()
        },
        QuestScope {
            character: CharacterId::new(9).unwrap(),
            ..scope()
        },
        QuestScope {
            revision: 6,
            ..scope()
        },
    ] {
        assert_eq!(offer(active, foreign), Err(QuestError::WrongScope));
        assert_eq!(
            meeting(
                active,
                DestinationObservation {
                    scope: foreign,
                    ..correct
                }
            ),
            Err(QuestError::WrongScope)
        );
    }
    for wrong in [
        DestinationObservation {
            town_phase: false,
            ..correct
        },
        DestinationObservation {
            town: 39,
            ..correct
        },
        DestinationObservation { area: 1, ..correct },
        DestinationObservation {
            destination_npc: ORIGIN_NPC,
            ..correct
        },
    ] {
        assert_eq!(meeting(active, wrong), Err(QuestError::WrongDestination));
    }
    for wrong in [
        QuestSnapshot {
            selected: false,
            ..active
        },
        QuestSnapshot {
            ordinary_eligible: false,
            ..active
        },
    ] {
        assert_eq!(
            meeting(wrong, correct),
            Err(QuestError::IneligibleCharacter)
        );
    }
}
