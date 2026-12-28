//! Detached plan tests over verified original ordinary grade-one metadata.
//! This module has no release build, role/store reference, random generator,
//! game dispatch, grant, receipt writer, or authorization mutation.
use crate::avatar_disjoint_grade_one_catalog::{
    Catalog, DRAW_COUNT, EMBLEM_BAG_RANGE, OUTER_WEIGHT, ordinary_material,
};
use std::collections::BTreeSet;

#[derive(Clone, Copy)]
struct ExistingSourceFacts {
    same_current_owner: Option<bool>,
    ordinary_town: Option<bool>,
    activity_closed: Option<bool>,
    source_title_noop: Option<bool>,
    source_pass_noop: Option<bool>,
    level: u8,
    job: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct ExistingAvatar {
    slot: u16,
    last_slot: u16,
    item: u32,
    period: u8,
    count: u8,
    ability: u16,
    raw_fields: usize,
    unique_current_slot: Option<bool>,
    unworn: Option<bool>,
    unlocked: Option<bool>,
    tint_consistent: Option<bool>,
    no_socket_data: Option<bool>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct ExistingBagRow {
    slot: u16,
    item: u32,
    count: i64,
}

// Observations only. An actual future caller would need four independent
// pairs from its trusted server RNG; this test module never draws or grants.
// The original outer group contains exactly one weight-100 child.
#[derive(Clone, Copy)]
struct DetachedObservation {
    outer: u32,
    inner: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Placement {
    slot: u16,
    item: u32,
    added: i64,
}

#[derive(Debug, PartialEq, Eq)]
struct DetachedPlan {
    consumed: ExistingAvatar,
    bag: Vec<ExistingBagRow>,
    placements: Vec<Placement>,
}

fn plan(
    facts: ExistingSourceFacts,
    avatar: ExistingAvatar,
    bag: &[ExistingBagRow],
    locked: &BTreeSet<u16>,
    observations: [DetachedObservation; DRAW_COUNT],
) -> Option<DetachedPlan> {
    if facts.same_current_owner != Some(true)
        || facts.ordinary_town != Some(true)
        || facts.activity_closed != Some(true)
        || facts.source_title_noop != Some(true)
        || facts.source_pass_noop != Some(true)
        || !(1..=9).contains(&facts.level)
        || avatar.slot > avatar.last_slot
        || avatar.period != 3
        || avatar.count != 1
        || avatar.ability != 0
        || avatar.raw_fields != 6
        || avatar.unique_current_slot != Some(true)
        || avatar.unworn != Some(true)
        || avatar.unlocked != Some(true)
        || avatar.tint_consistent != Some(true)
        || avatar.no_socket_data != Some(true)
        || ordinary_material(facts.job, avatar.item)
            .ok()
            .flatten()
            .is_none()
    {
        return None;
    }
    let catalogue = Catalog::pinned().ok()?;
    let mut occupied = BTreeSet::new();
    if bag.iter().any(|entry| {
        !occupied.insert(entry.slot)
            || entry.item == 0
            || entry.item == u32::MAX
            || !(1..=i64::from(i32::MAX)).contains(&entry.count)
    }) {
        return None;
    }
    // Original dictionary insertion order: preserve the first appearance
    // even when later independent observations aggregate the same template.
    let mut gains: Vec<(u32, i64)> = Vec::new();
    for observation in observations {
        if observation.outer >= OUTER_WEIGHT {
            return None;
        }
        let item = catalogue.row_at(observation.inner)?.item;
        if let Some(gain) = gains.iter_mut().find(|entry| entry.0 == item) {
            gain.1 += 1;
        } else {
            gains.push((item, 1));
        }
    }
    let mut detached = bag.to_vec();
    let mut placements = Vec::new();
    for (item, count) in gains {
        let cap = catalogue
            .ordered_rows()
            .iter()
            .find(|row| row.item == item)?
            .capacity;
        let slot = if let Some(found) = detached.iter_mut().find(|entry| {
            entry.item == item
                && EMBLEM_BAG_RANGE.contains(&entry.slot)
                && entry.count <= cap - count
                && !locked.contains(&entry.slot)
        }) {
            found.count += count;
            found.slot
        } else {
            let slot = EMBLEM_BAG_RANGE
                .clone()
                .find(|slot| !occupied.contains(slot) && !locked.contains(slot))?;
            occupied.insert(slot);
            detached.push(ExistingBagRow { slot, item, count });
            slot
        };
        placements.push(Placement {
            slot,
            item,
            added: count,
        });
    }
    Some(DetachedPlan {
        consumed: avatar,
        bag: detached,
        placements,
    })
}

fn valid() -> (ExistingSourceFacts, ExistingAvatar) {
    (
        ExistingSourceFacts {
            same_current_owner: Some(true),
            ordinary_town: Some(true),
            activity_closed: Some(true),
            source_title_noop: Some(true),
            source_pass_noop: Some(true),
            level: 1,
            job: 0,
        },
        ExistingAvatar {
            slot: 0,
            last_slot: 20,
            item: 39000,
            period: 3,
            count: 1,
            ability: 0,
            raw_fields: 6,
            unique_current_slot: Some(true),
            unworn: Some(true),
            unlocked: Some(true),
            tint_consistent: Some(true),
            no_socket_data: Some(true),
        },
    )
}

fn observations(indices: [usize; DRAW_COUNT]) -> [DetachedObservation; DRAW_COUNT] {
    indices.map(|inner| DetachedObservation { outer: 0, inner })
}

#[test]
fn detached_original_four_observations_preserve_first_order_and_existing_rows() {
    let (facts, avatar) = valid();
    let cat = Catalog::pinned().unwrap();
    let first = cat.row_at(1).unwrap().item;
    let second = cat.row_at(0).unwrap().item;
    let bag = [
        ExistingBagRow {
            slot: 300,
            item: first,
            count: 2,
        },
        ExistingBagRow {
            slot: 289,
            item: first,
            count: 5,
        },
        ExistingBagRow {
            slot: 65,
            item: second,
            count: 1,
        },
    ];
    let initial = bag;
    let locked = BTreeSet::from([290]);
    let next = plan(facts, avatar, &bag, &locked, observations([1, 0, 1, 0])).unwrap();
    assert_eq!(next.consumed, avatar);
    assert_eq!(
        next.placements,
        [
            Placement {
                slot: 300,
                item: first,
                added: 2
            },
            Placement {
                slot: 291,
                item: second,
                added: 2
            },
        ]
    );
    assert_eq!(next.bag[0].count, 4);
    assert_eq!(next.bag[1..3], bag[1..]);
    assert_eq!(
        next.bag[3],
        ExistingBagRow {
            slot: 291,
            item: second,
            count: 2
        }
    );
    assert_eq!(bag, initial);
}

#[test]
fn detached_full_locked_overflow_or_late_failure_never_change_input() {
    let (facts, avatar) = valid();
    let cat = Catalog::pinned().unwrap();
    let fill = cat.row_at(2).unwrap().item;
    let first = cat.row_at(1).unwrap().item;
    let capped = cat.row_at(0).unwrap().item;
    let mut bag: Vec<_> = EMBLEM_BAG_RANGE
        .clone()
        .map(|slot| ExistingBagRow {
            slot,
            item: fill,
            count: 1,
        })
        .collect();
    bag[0].item = first;
    bag[1].item = capped;
    bag[1].count = i64::from(i32::MAX);
    let initial = bag.clone();
    assert!(
        plan(
            facts,
            avatar,
            &bag,
            &BTreeSet::new(),
            observations([1, 1, 0, 0])
        )
        .is_none()
    );
    assert_eq!(bag, initial);
    let locked = BTreeSet::from([289]);
    assert!(plan(facts, avatar, &bag, &locked, observations([1; DRAW_COUNT])).is_none());
    assert_eq!(bag, initial);
}

#[test]
fn detached_unknown_ownership_or_source_effect_facts_fail_closed() {
    let (facts, avatar) = valid();
    let draws = observations([0; DRAW_COUNT]);
    let locks = BTreeSet::new();
    for rejected in [
        ExistingSourceFacts {
            same_current_owner: None,
            ..facts
        },
        ExistingSourceFacts {
            ordinary_town: None,
            ..facts
        },
        ExistingSourceFacts { level: 10, ..facts },
        ExistingSourceFacts {
            activity_closed: Some(false),
            ..facts
        },
        ExistingSourceFacts {
            source_title_noop: None,
            ..facts
        },
        ExistingSourceFacts {
            source_pass_noop: Some(false),
            ..facts
        },
    ] {
        assert!(plan(rejected, avatar, &[], &locks, draws).is_none());
    }
    for rejected in [
        ExistingAvatar {
            item: 39020,
            ..avatar
        },
        ExistingAvatar {
            ability: 1,
            ..avatar
        },
        ExistingAvatar { slot: 21, ..avatar },
        ExistingAvatar { count: 2, ..avatar },
        ExistingAvatar {
            period: 2,
            ..avatar
        },
        ExistingAvatar {
            raw_fields: 7,
            ..avatar
        },
        ExistingAvatar {
            unique_current_slot: None,
            ..avatar
        },
        ExistingAvatar {
            unworn: Some(false),
            ..avatar
        },
        ExistingAvatar {
            unlocked: Some(false),
            ..avatar
        },
        ExistingAvatar {
            tint_consistent: None,
            ..avatar
        },
        ExistingAvatar {
            no_socket_data: Some(false),
            ..avatar
        },
    ] {
        assert!(plan(facts, rejected, &[], &locks, draws).is_none());
    }
    let mut bad = draws;
    bad[2].outer = OUTER_WEIGHT;
    assert!(plan(facts, avatar, &[], &locks, bad).is_none());
    bad = draws;
    bad[2].inner = cat_count();
    assert!(plan(facts, avatar, &[], &locks, bad).is_none());
}

fn cat_count() -> usize {
    Catalog::pinned().unwrap().ordered_rows().len()
}

#[test]
fn original_complete_detached_receipt_writer_no_extra_references() {
    use crate::{repair_catalog, store::CharacterRecord, tutorial_flags};
    use serde_json::json;
    // The original source-only proof uses the same detached existing rows
    // and three receipt shapes for each actual source pool template. Neither
    // this test nor the source test removes an avatar or commits a role.
    let now = 1_798_300_800;
    let cat = Catalog::pinned().unwrap();
    let (facts, avatar) = valid();
    let mut verified = 0;
    let mut rejected = 0;
    for (index, meta) in cat.ordered_rows().iter().enumerate() {
        let item = i64::from(meta.item);
        assert_eq!(repair_catalog::max_durability(meta.item).unwrap(), 0);
        for scenario in 0..3 {
            let mut before = json!({
                "inventory":[[65,8474,2]],
                "avatar_inventory":[[0,39000,3,0,1,0]],
                "title_actions":{"6532":1},
                "unit_marker":true
            });
            if scenario != 0 {
                before["inventory"]
                    .as_array_mut()
                    .unwrap()
                    .push(json!([289, item, 2]));
            }
            if scenario == 2 {
                before["inventory_locks"] = json!({"289":true});
            }
            let row = CharacterRecord {
                id: 1,
                account_id: "detached-ordinary".into(),
                slot: 0,
                name: "detached".into(),
                level: 1,
                job: 0,
                state_json: before.to_string(),
                favorite_slot: 0,
                other: Default::default(),
            };
            let original = row.clone();
            let bag = tutorial_flags::inventory(&before, now);
            assert_eq!(bag[0], (65, 8474, 2));
            assert_eq!(bag.len(), if scenario == 0 { 1 } else { 2 });
            let typed = bag
                .iter()
                .map(|&(slot, item, count)| ExistingBagRow {
                    slot: u16::try_from(slot).unwrap(),
                    item: u32::try_from(item).unwrap(),
                    count,
                })
                .collect::<Vec<_>>();
            let locks = if scenario == 2 {
                BTreeSet::from([289])
            } else {
                BTreeSet::new()
            };
            let planned = plan(
                facts,
                avatar,
                &typed,
                &locks,
                observations([index; DRAW_COUNT]),
            )
            .unwrap();
            let mut wanted = bag.clone();
            match scenario {
                0 => wanted.push((289, item, 4)),
                1 => wanted[1].2 += 4,
                _ => wanted.push((290, item, 4)),
            }
            let items = planned
                .bag
                .iter()
                .map(|entry| (i32::from(entry.slot), i64::from(entry.item), entry.count))
                .collect::<Vec<_>>();
            assert_eq!(items, wanted);
            let writer = |incoming| (incoming == item).then_some(0);
            let after =
                tutorial_flags::write_received_untimed(&row, before.clone(), &items, now, writer)
                    .unwrap()
                    .unwrap();
            let mut expected = before.clone();
            expected["inventory"] = json!(wanted);
            assert_eq!(after.state().unwrap(), expected);
            assert_eq!(
                tutorial_flags::inventory(&after.state().unwrap(), now),
                wanted
            );
            let mut physical = row.clone();
            physical.state_json = after.state_json.clone();
            assert_eq!(after, physical);
            assert_eq!(row, original);
            // The actual old/new craft-state and inventory readers expose
            // one changed slot, not a full/private publisher or live message.
            let old_craft = crate::craft::NativeCraftView::read(&before).unwrap();
            let new_craft = crate::craft::NativeCraftView::read(&after.state().unwrap()).unwrap();
            assert!(old_craft.states.is_empty() && new_craft.states.is_empty());
            let slots = bag
                .iter()
                .chain(&wanted)
                .map(|entry| entry.0)
                .collect::<BTreeSet<_>>();
            let changed = slots
                .into_iter()
                .filter(|slot| {
                    bag.iter().find(|entry| entry.0 == *slot)
                        != wanted.iter().find(|entry| entry.0 == *slot)
                        || new_craft.changed_from(&old_craft, *slot)
                })
                .collect::<Vec<_>>();
            assert_eq!(changed, [if scenario == 2 { 290 } else { 289 }]);
            verified += 1;
            if scenario == 0 {
                let mut duplicate = items;
                duplicate.push(*duplicate.last().unwrap());
                assert!(
                    tutorial_flags::write_received_untimed(
                        &row,
                        before.clone(),
                        &duplicate,
                        now,
                        writer,
                    )
                    .unwrap()
                    .is_none()
                );
                assert_eq!(row, original);
                rejected += 1;
            }
        }
    }
    assert_eq!(verified, 120);
    assert_eq!(rejected, 40);
}
