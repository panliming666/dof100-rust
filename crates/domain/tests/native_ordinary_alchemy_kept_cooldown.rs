//! Detached fixed-source cooldown observation, not a potion-use path.
use std::collections::BTreeMap;

// Explicit representations of the original JSON shape categories. These
// fixtures are not persisted and do not read or change a character.
#[derive(Clone, Debug, Eq, PartialEq)]
enum Entry {
    Null,
    Integer(i64),
    Text,
    Fraction,
    Object,
}

#[derive(Clone, Debug, Eq, PartialEq)]
enum Saved {
    Null,
    Object(BTreeMap<i32, Entry>),
    Array,
}

fn object(entries: impl IntoIterator<Item = (i32, Entry)>) -> Saved {
    Saved::Object(entries.into_iter().collect())
}

fn observed_deadline(saved: &Saved, key: i32, delay_ms: i64, now_ms: i64) -> Option<i64> {
    let entry = match saved {
        Saved::Null => None,
        Saved::Object(values) => values.get(&key),
        Saved::Array => return None,
    };
    match entry {
        None | Some(Entry::Null) => {}
        Some(Entry::Integer(until)) if *until <= now_ms => {}
        _ => return None,
    }
    // The observed source dates are normal UTC milliseconds, not a way
    // to configure or change a server clock.
    now_ms.checked_add(delay_ms)
}

#[test]
fn ordinary_alchemy_kept_cooldown_detached_source_boundaries() {
    let now = 1_800_000_000_000i64;
    let (mut accepted, mut rejected, mut isolated) = (0, 0, 0);
    for (_item, key, delay, other) in [
        (2_600_020, 354, 1_200_000, 88),
        (2_600_027, 88, 600_000, 354),
    ] {
        for (saved, ok) in [
            (Saved::Null, true),
            (object([]), true),
            (object([(key, Entry::Null)]), true),
            (object([(key, Entry::Integer(now - 1))]), true),
            (object([(key, Entry::Integer(now))]), true),
            (object([(key, Entry::Integer(now + 1))]), false),
            (object([(key, Entry::Text)]), false),
            (object([(key, Entry::Fraction)]), false),
            (object([(key, Entry::Object)]), false),
            (Saved::Array, false),
        ] {
            let before = saved.clone();
            assert_eq!(
                observed_deadline(&saved, key, delay, now),
                ok.then_some(now + delay)
            );
            assert_eq!(saved, before);
            if ok {
                accepted += 1;
            } else {
                rejected += 1;
            }
        }
        let independent = object([(other, Entry::Integer(now + 1_200_000))]);
        let before = independent.clone();
        assert_eq!(
            observed_deadline(&independent, key, delay, now),
            Some(now + delay)
        );
        assert_eq!(independent, before);
        isolated += 1;
    }
    assert_eq!((accepted, rejected, isolated), (10, 10, 2));
    println!(
        "NATIVE_ORDINARY_ALCHEMY_KEPT_COOLDOWN_PASS templates=2 accepted=10 rejected=10 isolated=2 durations-ms=1200000,600000 writes=0"
    );
}
