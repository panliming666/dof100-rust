use dof100_domain::{
    AccountId, CharacterId, ItemId,
    native_birth_item_ledger::{BirthEquipmentPosition as Position, NativeBirthItemLedger},
    native_fresh_role::{NativeFreshRoleProfile, plan_native_fresh_role},
    native_starter_move::StarterMoveScope,
    native_starter_repair::{
        StarterRepairError as E, StarterRepairObservation, StarterRepairRequest, StarterRepairRow,
        StarterRepairScene as Scene, StarterRepairScope, StarterRepairTarget as Target,
        plan_starter_repair, starter_repair_price,
    },
};
use std::{collections::BTreeSet, num::NonZeroU64};

fn profile(job: u8, branch: u8) -> NativeFreshRoleProfile {
    plan_native_fresh_role(job, branch, 0).unwrap()
}
fn scope() -> StarterRepairScope {
    StarterRepairScope {
        role_revision: 11,
        assets: StarterMoveScope {
            owner: AccountId::new(1).unwrap(),
            character: CharacterId::new(2).unwrap(),
            revision: 7,
        },
    }
}
fn rows(profile: &NativeFreshRoleProfile) -> Vec<StarterRepairRow> {
    NativeBirthItemLedger::from_starter(profile.starter_equipment())
        .unwrap()
        .instances()
        .iter()
        .map(|r| StarterRepairRow {
            local_id: r.local_id,
            item: r.item,
            position: r.position,
            quantity: r.quantity,
            durability: Some(r.current_durability),
            reinforcement: Some(0),
            locked: r.locked,
        })
        .collect()
}
fn one(row: StarterRepairRow) -> Target {
    Target::One {
        local_id: row.local_id,
        item: row.item,
        position: row.position,
    }
}
fn request(target: Target, quick: bool) -> StarterRepairRequest {
    StarterRepairRequest {
        scope: scope(),
        target,
        quick,
    }
}
fn observation<'a>(
    p: &'a NativeFreshRoleProfile,
    r: &'a [StarterRepairRow],
    scene: Scene,
    gold: u64,
) -> StarterRepairObservation<'a> {
    StarterRepairObservation {
        scope: scope(),
        profile: p,
        scene,
        gold,
        rows: r,
    }
}

#[test]
fn exact_original_rounding_normal_and_quick_numeric_vectors() {
    // 101030782 [price640, grade1, max45]; 400200176 [120,1,18].
    for (current, normal, quick) in [
        (0, 32, 48),
        (1, 32, 47),
        (22, 17, 25),
        (44, 1, 1),
        (45, 0, 0),
    ] {
        for reinforcement in [0, 1, 107] {
            assert_eq!(
                starter_repair_price(101030782, current, reinforcement, false),
                Ok(normal)
            );
            assert_eq!(
                starter_repair_price(101030782, current, reinforcement, true),
                Ok(quick)
            );
        }
    }
    assert_eq!(starter_repair_price(400200176, 17, 0, false), Ok(0));
    assert_eq!(starter_repair_price(400200176, 17, 0, true), Ok(1));
    assert_eq!(starter_repair_price(401040091, 0, 107, true), Ok(55));
    assert_eq!(
        starter_repair_price(101030782, 46, 0, false),
        Err(E::InvalidDurability)
    );
    assert_eq!(
        starter_repair_price(101030782, 0, 108, false),
        Err(E::InvalidReinforcement)
    );
    assert_eq!(
        starter_repair_price(400330062, 0, 0, false),
        Err(E::UnknownTemplate)
    );
}

#[test]
fn all_77_careers_use_the_61_known_templates_and_bounded_costs() {
    let mut templates = BTreeSet::new();
    let mut careers = 0;
    for job in 0..16 {
        for branch in 0..=5 {
            let Ok(p) = plan_native_fresh_role(job, branch, 0) else {
                continue;
            };
            if p.career().branch() != branch {
                continue;
            }
            careers += 1;
            let mut r = rows(&p);
            for row in &mut r {
                templates.insert(row.item);
                row.durability = Some(0);
            }
            let obs = observation(&p, &r, Scene::Town, 10000);
            let plan = plan_starter_repair(&obs, request(Target::All, false)).unwrap();
            assert_eq!(plan.changes().len(), 6);
            assert_eq!(plan.scope(), scope());
            assert!(plan.total() > 0);
            assert_eq!(plan.gold_after() + plan.total(), plan.gold_before());
            for change in plan.changes() {
                assert_eq!(change.before.durability, Some(0));
                assert_eq!(
                    change.price,
                    starter_repair_price(change.before.item.get() as u32, 0, 0, false).unwrap()
                );
                assert!(change.maximum >= 18 && change.maximum <= 60);
            }
        }
    }
    assert_eq!((careers, templates.len()), (77, 61));
}

#[test]
fn c23_all_excludes_normal_bag_and_preserves_lock_even_for_free_damage() {
    let p = profile(0, 2);
    let mut r = rows(&p);
    // Native C23 all includes worn and quick-slot equipment only.
    r[0].position = Position::Bag(9);
    r[0].durability = Some(0);
    r[1].position = Position::Bag(3);
    r[1].durability = Some(0);
    r[3].durability = Some(17); // 400200176, maximum 18; normal cost rounds zero.
    r[3].locked = true;
    let obs = observation(&p, &r, Scene::Town, 100);
    let plan = plan_starter_repair(&obs, request(Target::All, false)).unwrap();
    assert_eq!(plan.changes().len(), 2);
    assert_eq!(plan.changes()[0].canonical_key, 3);
    assert_eq!(plan.changes()[1].canonical_key, 65550);
    assert_eq!(plan.changes()[1].price, 0);
    assert_eq!(plan.changes()[1].maximum, 18);
    assert_eq!(plan.changes()[1].before, r[3]);
    let single = plan_starter_repair(&obs, request(one(r[0]), false)).unwrap();
    assert_eq!(single.changes()[0].canonical_key, 9);
    let free = plan_starter_repair(
        &observation(&p, &r, Scene::Town, 0),
        request(one(r[3]), false),
    )
    .unwrap();
    assert_eq!(free.total(), 0);
    assert_eq!(free.changes().len(), 1);
    let full = plan_starter_repair(&obs, request(one(r[2]), false)).unwrap();
    assert_eq!(full.total(), 0);
    assert!(full.changes().is_empty());
}

#[test]
fn bad_scene_unknown_state_identity_stale_and_insufficient_gold_never_plan_partial() {
    let p = profile(0, 0);
    let mut r = rows(&p);
    r[0].durability = Some(0);
    let fighting = Scene::Dungeon {
        dungeon: 7115,
        map: 53127,
        alive: true,
        settlement_published: false,
    };
    let clear = Scene::Dungeon {
        dungeon: 7115,
        map: 53130,
        alive: true,
        settlement_published: true,
    };
    assert_eq!(
        plan_starter_repair(
            &observation(&p, &r, fighting, 100),
            request(Target::All, false)
        ),
        Err(E::InvalidScene)
    );
    assert_eq!(
        plan_starter_repair(
            &observation(&p, &r, fighting, 100),
            request(Target::All, true)
        )
        .unwrap()
        .total(),
        48
    );
    assert_eq!(
        plan_starter_repair(
            &observation(&p, &r, clear, 100),
            request(Target::All, false)
        )
        .unwrap()
        .total(),
        32
    );
    for scene in [
        Scene::Other,
        Scene::Dungeon {
            dungeon: 0,
            map: 1,
            alive: true,
            settlement_published: true,
        },
        Scene::Dungeon {
            dungeon: 1,
            map: 1,
            alive: false,
            settlement_published: true,
        },
    ] {
        assert_eq!(
            plan_starter_repair(&observation(&p, &r, scene, 100), request(Target::All, true)),
            Err(E::InvalidScene)
        );
    }
    assert_eq!(
        plan_starter_repair(
            &observation(&p, &r, Scene::Town, 31),
            request(Target::All, false)
        ),
        Err(E::InsufficientGold)
    );
    assert_eq!(
        plan_starter_repair(
            &observation(&p, &r, Scene::Town, i32::MAX as u64 + 1),
            request(Target::All, false)
        ),
        Err(E::InvalidGold)
    );
    let mut req = request(Target::All, false);
    req.scope.role_revision += 1;
    assert_eq!(
        plan_starter_repair(&observation(&p, &r, Scene::Town, 100), req),
        Err(E::WrongScope)
    );
    let mut req = request(Target::All, false);
    req.scope.assets.owner = AccountId::new(3).unwrap();
    assert_eq!(
        plan_starter_repair(&observation(&p, &r, Scene::Town, 100), req),
        Err(E::WrongScope)
    );
    let bad = Target::One {
        local_id: NonZeroU64::MIN,
        item: r[0].item,
        position: Position::Bag(9),
    };
    assert_eq!(
        plan_starter_repair(&observation(&p, &r, Scene::Town, 100), request(bad, false)),
        Err(E::TargetChanged)
    );
    let original = r.clone();
    r[1].durability = None;
    assert_eq!(
        plan_starter_repair(
            &observation(&p, &r, Scene::Town, 100),
            request(Target::All, false)
        ),
        Err(E::UnknownDurability)
    );
    r = original.clone();
    r[1].reinforcement = None;
    assert_eq!(
        plan_starter_repair(
            &observation(&p, &r, Scene::Town, 100),
            request(Target::All, false)
        ),
        Err(E::UnknownReinforcement)
    );
    r = original.clone();
    r[1].position = r[0].position;
    assert_eq!(
        plan_starter_repair(
            &observation(&p, &r, Scene::Town, 100),
            request(Target::All, false)
        ),
        Err(E::DuplicatePosition)
    );
    r = original.clone();
    r[1].local_id = r[0].local_id;
    assert_eq!(
        plan_starter_repair(
            &observation(&p, &r, Scene::Town, 100),
            request(Target::All, false)
        ),
        Err(E::DuplicateIdentity)
    );
    r = original.clone();
    r[1].item = ItemId::new(400330062).unwrap();
    assert_eq!(
        plan_starter_repair(
            &observation(&p, &r, Scene::Town, 100),
            request(Target::All, false)
        ),
        Err(E::UnknownTemplate)
    );
    assert_eq!(
        plan_starter_repair(
            &observation(&p, &original[..5], Scene::Town, 100),
            request(Target::All, false)
        ),
        Err(E::IncompleteObservation)
    );
    for (i, row) in r.iter_mut().enumerate() {
        *row = original[i];
        row.position = Position::Bag(9 + i as u16);
    }
    assert_eq!(
        plan_starter_repair(
            &observation(&p, &r, Scene::Town, 100),
            request(Target::All, false)
        ),
        Err(E::NoTargets)
    );
}
