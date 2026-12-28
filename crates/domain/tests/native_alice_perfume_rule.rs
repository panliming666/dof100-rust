use dof100_domain::{
    AccountId, CharacterId,
    native_alice_perfume_rule::{
        ALICE_PERFUME, ALICE_PERFUME_TIMER_KEY, ObservedPerfumeHolding, PerfumeObservation,
        PerfumeRole, PerfumeWindow, observe_alice_perfume,
    },
};
use std::collections::BTreeMap;

fn role(account: u64, character: u64) -> PerfumeRole {
    PerfumeRole {
        account: AccountId::new(account).unwrap(),
        character: CharacterId::new(character).unwrap(),
    }
}

fn sample() -> PerfumeObservation {
    // Independent pure facts only. These values never construct a production
    // role, possession, quest completion, dungeon or authorization.
    let role = role(1, 1);
    PerfumeObservation {
        selected: Some(role),
        current_owner: Some(true),
        dungeon_role: Some(role),
        ordinary_dungeon: Some(true),
        alive: Some(true),
        settlement_started: Some(false),
        held: Some(ObservedPerfumeHolding {
            role,
            item: ALICE_PERFUME,
            count: 1,
            allowed_bag_position: Some(true),
            locked_in_bag: Some(false),
        }),
        monotonic_tick: Some(10_000),
    }
}

#[test]
fn exact_individual_timer_and_readonly_boundary() {
    let sample = sample();
    let mut timers = BTreeMap::from([(0, 100_000), (1, 100_000), (2, 100_000)]);
    let initial = timers.clone();
    let expected = Some(PerfumeWindow {
        timer_key: -10_162_711,
        ready_at: 11_500,
    });
    assert_eq!(observe_alice_perfume(sample, &timers), expected);
    assert_eq!(timers, initial);
    // Source rejects only a future individual deadline. Equality permits.
    timers.insert(ALICE_PERFUME_TIMER_KEY, 10_001);
    let blocked = timers.clone();
    assert_eq!(observe_alice_perfume(sample, &timers), None);
    assert_eq!(timers, blocked);
    for ready in [9_999, 10_000] {
        timers.insert(ALICE_PERFUME_TIMER_KEY, ready);
        let before = timers.clone();
        assert_eq!(observe_alice_perfume(sample, &timers), expected);
        assert_eq!(timers, before);
    }
    let mut multiple = sample;
    multiple.held.as_mut().unwrap().count = 3;
    assert_eq!(observe_alice_perfume(multiple, &timers), expected);
    assert_eq!(multiple.held.unwrap().count, 3);
}

#[test]
fn no_owner_entry_holding_or_cooldown_facts_may_be_invented() {
    let source = sample();
    let timers = BTreeMap::new();
    for observation in [
        PerfumeObservation {
            selected: None,
            ..source
        },
        PerfumeObservation {
            current_owner: None,
            ..source
        },
        PerfumeObservation {
            current_owner: Some(false),
            ..source
        },
        PerfumeObservation {
            dungeon_role: None,
            ..source
        },
        PerfumeObservation {
            dungeon_role: Some(role(1, 2)),
            ..source
        },
        PerfumeObservation {
            dungeon_role: Some(role(2, 1)),
            ..source
        },
        PerfumeObservation {
            ordinary_dungeon: None,
            ..source
        },
        PerfumeObservation {
            ordinary_dungeon: Some(false),
            ..source
        },
        PerfumeObservation {
            alive: None,
            ..source
        },
        PerfumeObservation {
            alive: Some(false),
            ..source
        },
        PerfumeObservation {
            settlement_started: None,
            ..source
        },
        PerfumeObservation {
            settlement_started: Some(true),
            ..source
        },
        PerfumeObservation {
            held: None,
            ..source
        },
        PerfumeObservation {
            monotonic_tick: None,
            ..source
        },
        PerfumeObservation {
            monotonic_tick: Some(-1),
            ..source
        },
        PerfumeObservation {
            monotonic_tick: Some(i64::MAX),
            ..source
        },
    ] {
        assert_eq!(observe_alice_perfume(observation, &timers), None);
    }
    let held = source.held.unwrap();
    for holding in [
        ObservedPerfumeHolding {
            role: role(1, 2),
            ..held
        },
        ObservedPerfumeHolding {
            role: role(2, 1),
            ..held
        },
        ObservedPerfumeHolding {
            item: 1107,
            ..held
        },
        ObservedPerfumeHolding {
            count: 0,
            ..held
        },
        ObservedPerfumeHolding {
            count: -1,
            ..held
        },
        ObservedPerfumeHolding {
            allowed_bag_position: None,
            ..held
        },
        ObservedPerfumeHolding {
            allowed_bag_position: Some(false),
            ..held
        },
        ObservedPerfumeHolding {
            locked_in_bag: None,
            ..held
        },
        ObservedPerfumeHolding {
            locked_in_bag: Some(true),
            ..held
        },
    ] {
        assert_eq!(
            observe_alice_perfume(
                PerfumeObservation {
                    held: Some(holding),
                    ..source
                },
                &timers
            ),
            None
        );
    }
    assert!(timers.is_empty());
}
