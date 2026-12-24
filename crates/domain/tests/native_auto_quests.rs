use dof100_domain::{
    AccountId, CharacterId,
    native_auto_quests::{
        AcceptEvidence, AutoQuestError, AutoQuestSnapshot, DAILY_GROUP, EntryEvidence, districts,
        is_auto_mission, plan_entry,
    },
    native_clear_quests::definitions,
};
use std::num::NonZeroU64;

fn entry(dungeon: u32) -> EntryEvidence {
    EntryEvidence {
        owner: AccountId::new(1).unwrap(),
        character: CharacterId::new(2).unwrap(),
        event: NonZeroU64::new(3).unwrap(),
        dungeon,
        difficulty: 0,
        admitted: true,
    }
}

fn proof(quest: u16) -> AcceptEvidence {
    AcceptEvidence {
        quest,
        can_accept: true,
        blade_allowed: true,
    }
}

fn snapshot(eligibility: &[AcceptEvidence]) -> AutoQuestSnapshot<'_> {
    let e = entry(1);
    AutoQuestSnapshot {
        owner: e.owner,
        character: e.character,
        event: e.event,
        active: &[],
        effective_completed: &[],
        eligibility,
        processed_entries: &[],
    }
}

#[test]
fn exact_catalog_intersection_and_all_district_order() {
    let expected = [
        (13031, 7, 40, 46),
        (13033, 8, 61, 7146),
        (13036, 8, 144, 9616),
        (13037, 7, 156, 7148),
        (13040, 6, 161, 7149),
        (13041, 16, 80, 291100424),
        (13044, 10, 86, 291100422),
        (13047, 17, 70, 100000195),
        (13050, 11, 101, 291100435),
        (13053, 9, 190, 7154),
        (13056, 23, 310, 5339),
        (6115, 53, 291100268, 291100371),
        (10019, 4, 9599, 9602),
        (2683, 11, 9595, 9606),
        (13200, 1, 9595, 9595),
        (2902, 2, 5061, 5062),
        (6117, 1, 7322, 7322),
        (8926, 1, 400000046, 400000046),
        (8746, 123, 100000231, 100000550),
    ];
    assert_eq!(districts().len(), 19);
    for (d, (quest, len, first, last)) in districts().iter().zip(expected) {
        assert_eq!(
            (
                d.quest,
                d.dungeons.len(),
                d.dungeons[0],
                *d.dungeons.last().unwrap()
            ),
            (quest, len, first, last)
        );
    }
    let ids: Vec<_> = definitions()
        .iter()
        .filter(|d| is_auto_mission(d.quest))
        .map(|d| d.quest)
        .collect();
    let expected_ids: Vec<_> = (9000..=9144).chain(5612..=5617).collect();
    assert_eq!(ids, expected_ids);
    assert!(!is_auto_mission(8999));
    assert!(!is_auto_mission(9145));
}

#[test]
fn every_proven_district_dungeon_selects_only_exact_candidates() {
    let proofs: Vec<_> = districts()
        .iter()
        .map(|d| proof(d.quest))
        .chain(DAILY_GROUP.iter().copied().map(proof))
        .collect();
    for d in districts() {
        for &dungeon in d.dungeons {
            let expected: Vec<_> = districts()
                .iter()
                .filter(|v| v.dungeons.contains(&dungeon))
                .map(|v| v.quest)
                .collect();
            let plan = plan_entry(snapshot(&proofs), entry(dungeon)).unwrap();
            assert_eq!(plan.candidates, expected);
        }
    }
}

#[test]
fn every_proven_clear_auto_mission_and_no_probability_assumption() {
    for def in definitions()
        .iter()
        .filter(|def| is_auto_mission(def.quest))
    {
        for &(dungeon, min) in def.dungeons {
            let ps = [proof(def.quest)];
            let e = EntryEvidence {
                difficulty: min.max(0),
                ..entry(dungeon)
            };
            assert_eq!(
                plan_entry(snapshot(&ps), e).unwrap().candidates,
                vec![def.quest]
            );
        }
    }
}

#[test]
fn daily_group_only_7322_and_not_selected() {
    let proofs: Vec<_> = [proof(6115), proof(6117)]
        .into_iter()
        .chain(DAILY_GROUP.iter().copied().map(proof))
        .collect();
    let s = snapshot(&proofs);
    let plan = plan_entry(s, entry(7322)).unwrap();
    assert_eq!(plan.candidates, vec![6115, 6117]);
    assert_eq!(plan.daily_options, DAILY_GROUP);
    for excluded in [
        AutoQuestSnapshot {
            active: &[6051],
            ..s
        },
        AutoQuestSnapshot {
            effective_completed: &[6060],
            ..s
        },
    ] {
        assert!(
            plan_entry(excluded, entry(7322))
                .unwrap()
                .daily_options
                .is_empty()
        );
    }
    assert!(
        plan_entry(s, entry(291100268))
            .unwrap()
            .daily_options
            .is_empty()
    );
    let mut restricted = proofs.clone();
    restricted
        .iter_mut()
        .find(|p| p.quest == 6052)
        .unwrap()
        .blade_allowed = false;
    let plan = plan_entry(snapshot(&restricted), entry(7322)).unwrap();
    assert!(!plan.daily_options.contains(&6052));
    assert_eq!(plan.daily_options.len(), 9);
}

#[test]
fn eligibility_gate_missing_ambiguous_and_active_completed() {
    let e = entry(9595);
    let ps = [proof(2683), proof(13200)];
    let s = snapshot(&ps);
    assert_eq!(plan_entry(s, e).unwrap().candidates, vec![2683, 13200]);
    let known_active = AutoQuestSnapshot {
        active: &[2683],
        ..s
    };
    assert_eq!(plan_entry(known_active, e).unwrap().candidates, vec![13200]);
    let done = AutoQuestSnapshot {
        effective_completed: &[13200],
        ..s
    };
    assert_eq!(plan_entry(done, e).unwrap().candidates, vec![2683]);
    let denied = [
        AcceptEvidence {
            can_accept: false,
            ..ps[0]
        },
        AcceptEvidence {
            blade_allowed: false,
            ..ps[1]
        },
    ];
    assert!(
        plan_entry(snapshot(&denied), e)
            .unwrap()
            .candidates
            .is_empty()
    );
    assert_eq!(
        plan_entry(snapshot(&[ps[0]]), e),
        Err(AutoQuestError::MissingEligibility(13200))
    );
    assert_eq!(
        plan_entry(snapshot(&[ps[0], ps[0], ps[1]]), e),
        Err(AutoQuestError::AmbiguousEligibility(2683))
    );
}

#[test]
fn actual_admission_owner_run_replay_and_unknown_routes_required() {
    let ps = [proof(13031)];
    let s = snapshot(&ps);
    let e = entry(40);
    assert_eq!(
        plan_entry(
            s,
            EntryEvidence {
                admitted: false,
                ..e
            }
        ),
        Err(AutoQuestError::UnverifiedAdmission)
    );
    assert_eq!(
        plan_entry(
            s,
            EntryEvidence {
                difficulty: -1,
                ..e
            }
        ),
        Err(AutoQuestError::UnverifiedAdmission)
    );
    assert_eq!(
        plan_entry(
            s,
            EntryEvidence {
                owner: AccountId::new(9).unwrap(),
                ..e
            }
        ),
        Err(AutoQuestError::WrongCharacter)
    );
    assert_eq!(
        plan_entry(
            s,
            EntryEvidence {
                character: CharacterId::new(9).unwrap(),
                ..e
            }
        ),
        Err(AutoQuestError::WrongCharacter)
    );
    assert_eq!(
        plan_entry(
            s,
            EntryEvidence {
                event: NonZeroU64::new(9).unwrap(),
                ..e
            }
        ),
        Err(AutoQuestError::WrongEntry)
    );
    assert_eq!(
        plan_entry(
            AutoQuestSnapshot {
                processed_entries: &[e.event],
                ..s
            },
            e
        ),
        Err(AutoQuestError::RepeatedEntry)
    );
    for d in [5097, 5098, 1, u32::MAX] {
        assert_eq!(
            plan_entry(s, entry(d)),
            Err(AutoQuestError::UnsupportedDungeon)
        );
    }
}
