//! Targeted integration against the reviewed private package, no live session.
use dof100_domain::{
    content_stage::ContentStage::{Level86, Level90},
    native_stage_starter_product_spec::ReceiptPresence,
};
use dof100_native_host::stage_resources::*;
use std::{collections::BTreeSet, path::PathBuf};
fn load() -> StageResources {
    let path = PathBuf::from(
        std::env::var_os("DNF100_STAGE_RESOURCES").expect("private stage resource directory"),
    );
    StageResources::load(&path).unwrap()
}
#[test]
#[ignore = "requires private derived stage data"]
fn exact_entries_and_quest_alternatives() {
    let d = load();
    assert_eq!(d.coverage(Level86), (130, 139));
    assert_eq!(d.coverage(Level90), (141, 150));
    let done = BTreeSet::from([3161, 3167]);
    let active = BTreeSet::from([3164]);
    let mut c = EntryContext {
        town: 40,
        area: 7,
        worldmap: 185,
        dungeon: 10,
        mode: Mode::Ordinary,
        difficulty: 0,
        level: 17,
        party_size: 1,
        completed: &done,
        active: &active,
        account: Level86,
        release: Level90,
    };
    assert!(d.resolve(&c).is_some());
    c.worldmap = 3;
    assert!(d.resolve(&c).is_none());
    c.worldmap = 185;
    c.dungeon = 11;
    assert!(d.resolve(&c).is_none());
    c.mode = Mode::Quest;
    assert!(d.resolve(&c).is_some());
    c.area = 3;
    assert!(d.resolve(&c).is_none());
    c.area = 7;
    c.level = 16;
    assert!(d.resolve(&c).is_none());
    c.level = 17;
    let empty = BTreeSet::new();
    c.active = &empty;
    assert!(d.resolve(&c).is_none());
}
#[test]
#[ignore = "requires private derived stage data"]
fn pillar_cost_and_unique_death() {
    let d = load();
    assert_eq!(d.hell.epic_count(85), 138);
    assert_eq!(d.hell.epic_count(90), 110);
    let done = BTreeSet::from([3697, 4539, 3779, 2002, 3944, 2900, 10108]);
    let mut c = EntryContext {
        town: 14,
        area: 2,
        worldmap: 19,
        dungeon: 101,
        mode: Mode::HellParty,
        difficulty: 0,
        level: 86,
        party_size: 1,
        completed: &done,
        active: &BTreeSet::new(),
        account: Level86,
        release: Level90,
    };
    assert!(d.encounter(&c, 1, &[(3330, 23)], &mut |_| 0).is_none());
    let mut e = d.encounter(&c, 0, &[(3330, 24)], &mut |_| 0).unwrap();
    assert_eq!(e.ticket, (3330, 24));
    assert_eq!(e.tier, 1);
    assert_eq!(e.waves.len(), 2);
    assert!(e.death(Kill::Other, &mut |_| 0).is_none());
    assert!(
        e.death(
            Kill::Pillar {
                wave_index: 0,
                remaining_after: 0
            },
            &mut |_| 0
        )
        .is_none()
    );
    assert!(
        e.death(
            Kill::Pillar {
                wave_index: 1,
                remaining_after: 1
            },
            &mut |_| 0
        )
        .is_none()
    );
    let last = || Kill::Pillar {
        wave_index: 1,
        remaining_after: 0,
    };
    assert_eq!(e.death(last(), &mut |_| 0).unwrap().len(), 8);
    assert!(e.death(last(), &mut |_| 0).is_none());
    let mut zero = d.encounter(&c, 2, &[(10161613, 1)], &mut |_| 0).unwrap();
    assert_eq!(zero.ticket, (10161613, 1));
    let kill = Kill::Pillar {
        wave_index: zero.waves.len() - 1,
        remaining_after: 0,
    };
    assert!(zero.death(kill, &mut |_| 0).unwrap().is_empty());
    c.town = 30;
    c.worldmap = 39;
    c.dungeon = 310;
    assert!(d.resolve(&c).is_none());
    c.account = Level90;
    c.level = 90;
    c.release = Level86;
    assert!(d.resolve(&c).is_none());
    c.release = Level90;
    assert_eq!(
        d.encounter(&c, 1, &[(3330, 28)], &mut |_| 0)
            .unwrap()
            .ticket,
        (3330, 28)
    );
    c.town = 31;
    assert!(d.resolve(&c).is_none());
    c.town = 22;
    c.worldmap = 32;
    c.dungeon = 7533;
    c.mode = Mode::TimeRift;
    c.difficulty = 2;
    let no_region = BTreeSet::from([3779, 10108]);
    c.completed = &no_region;
    assert!(d.resolve(&c).is_none());
    let regional = BTreeSet::from([3779, 2002]);
    c.completed = &regional;
    assert!(d.resolve(&c).is_some());
    assert!(d.encounter(&c, 1, &[(10161613, 1)], &mut |_| 0).is_none());
    let mut r = d.encounter(&c, 1, &[(3330, 28)], &mut |_| 0).unwrap();
    assert!(r.waves.is_empty());
    assert!(r.death(last(), &mut |_| 0).is_none());
    assert!(r.death(Kill::RiftBoss, &mut |n| n - 1).unwrap().is_empty());
    assert!(r.death(Kill::RiftBoss, &mut |_| 0).is_none());
}
#[test]
#[ignore = "requires private derived stage data"]
fn starter_tree_job_and_expiry() {
    let s = load().starter;
    assert_eq!(s.item_count(), 489);
    assert!(
        s.quest_reward(3145, ReceiptPresence::ConfirmedPresent)
            .is_none()
    );
    assert!(s.quest_reward(3145, ReceiptPresence::Unknown).is_none());
    let gift = s
        .quest_reward(3145, ReceiptPresence::ConfirmedAbsent)
        .unwrap();
    assert_eq!(gift.expires_at, None);
    let now = 1_800_000_000;
    let root = s.open(&gift, 0, Choice::Open, now, &mut |_| 0).unwrap();
    assert_eq!(root.grants.len(), 15);
    assert!(root.grants.iter().all(|x| x.count == 1));
    let child = |id| root.grants.iter().find(|x| x.id == id).unwrap();
    let rent = child(498000107);
    assert_eq!(
        rent.expires_at,
        Some(now + 86400 - (now + 7200) % 86400 + 15 * 86400)
    );
    assert!(
        s.open(rent, 0, Choice::Open, rent.expires_at.unwrap(), &mut |_| 0)
            .is_none()
    );
    let boxes = s
        .open(rent, 0, Choice::Open, now + 86400, &mut |_| 0)
        .unwrap();
    assert_eq!(boxes.grants.len(), 4);
    let mut count = 0;
    for b in boxes.grants {
        assert_eq!(b.expires_at, rent.expires_at.map(|x| x + 86400));
        let choice = if b.id == 498000109 {
            for (job, category) in [0, 3, 4, 7, 8, 5, 10, 2, 6, 14, 15, 1, 11, 12, 9, 13]
                .into_iter()
                .enumerate()
            {
                let weapon = s.open(
                    &b,
                    job as u8,
                    Choice::One([category, 0], 0),
                    now + 86401,
                    &mut |_| 0,
                );
                assert!(weapon.is_some(), "job {job}, category {category}");
            }
            assert!(
                s.open(&b, 2, Choice::One([0, 0], 0), now + 86401, &mut |_| 0)
                    .is_none()
            );
            Choice::One([0, 0], 0)
        } else {
            Choice::Category([0, 0])
        };
        let items = s.open(&b, 0, choice, now + 86401, &mut |_| 0).unwrap();
        count += items.grants.len();
        for i in items.grants {
            assert_eq!(i.expires_at, Some(now + 86401 + 30 * 86400));
            assert_eq!(
                serde_json::from_slice::<Grant>(&serde_json::to_vec(&i).unwrap()).unwrap(),
                i
            );
        }
    }
    assert_eq!(count, 11);
    assert_eq!(
        s.open(
            child(498000101),
            0,
            Choice::Category([0, 0]),
            now,
            &mut |_| 0
        )
        .unwrap()
        .grants
        .len(),
        8
    );
    let hammer = s
        .open(child(498000103), 0, Choice::Open, now, &mut |_| 0)
        .unwrap();
    let random = hammer.grants.iter().find(|x| x.id == 498000108).unwrap();
    let opened = s
        .open(random, 0, Choice::Open, now, &mut |n| n - 1)
        .unwrap();
    assert_eq!(opened.material, Some((10007367, 1)));
    assert_eq!(opened.grants.len(), 2);
}

#[test]
#[ignore = "requires private derived stage data"]
fn walk_every_registered_tuple_and_legacy_pool() {
    let data = load();
    // Synthetic maximal prerequisites only for checking joins, never written to a character.
    let all = (1..=65535).collect::<BTreeSet<u32>>();
    let mut matched = 0;
    let mut missing = BTreeSet::new();
    let mut linked = BTreeSet::new();
    let mut rooms = BTreeSet::new();
    for r in data.routes() {
        let (Some(town), Some(area)) = (r.town_id, r.area_id) else {
            missing.insert(r.dungeon_id);
            continue;
        };
        let stage = if r.stage == 86 { Level86 } else { Level90 };
        let c = EntryContext {
            town,
            area,
            worldmap: r.worldmap_id,
            dungeon: r.dungeon_id,
            mode: r.mode,
            difficulty: r.designated_difficulty.first().copied().unwrap_or(0),
            account: stage,
            release: stage,
            level: r.stage,
            party_size: 1,
            active: &all,
            completed: &all,
        };
        assert!(data.resolve(&c).is_some(), "route {r:?}");
        matched += 1;
        linked.insert(r.dungeon_id);
        if c.dungeon == 316 {
            assert_eq!(r.required_item(), Some((10158964, 2, 1)));
        }
        if !data
            .hell
            .rooms()
            .iter()
            .any(|h| h.dungeon_id == c.dungeon && h.mode == c.mode)
        {
            continue;
        }
        let mut e = data
            .encounter(&c, 1, &[(3330, 999)], &mut |_| 0)
            .expect("legacy plan");
        let kill = if c.mode == Mode::TimeRift {
            Kill::RiftBoss
        } else {
            Kill::Pillar {
                wave_index: e.waves.len() - 1,
                remaining_after: 0,
            }
        };
        assert_eq!(e.death(kill, &mut |_| 0).unwrap().len(), 8);
        rooms.insert(c.dungeon);
    }
    // Worldmap 3 is obsolete, but its nine dungeons have live routes on 185.
    missing.retain(|id| !linked.contains(id));
    assert_eq!(linked.len(), 141);
    assert_eq!(matched, 263);
    assert_eq!(
        missing,
        BTreeSet::from([60, 166, 167, 168, 169, 170, 171, 172, 1003])
    );
    assert_eq!(rooms.len(), 15);
}
