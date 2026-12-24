use dof100_domain::{
    AccountId, Character, CharacterId, Inventory, InventoryRules, ItemId, NativeBagState,
    NativeStack, SeriaOffer, SeriaRoom,
};
use dof100_server::{
    ActiveQuest561Service, CommittedSeria21, ErrorCode, NativeCollectionQuestState,
    NativeCollectionService, Seria21Context, Seria21Phase, Seria21Service, TrustedActiveQuest561,
    TrustedActiveQuest561Materials,
};
use dof100_storage::{
    CharacterNativeBagRepository, CharacterRepository, CharacterVersion, MemoryCharacterRepository,
    VersionedCharacter,
};
use dof100_wire::{ACTIVE_QUEST561_KEY, ActiveQuest561, ActiveQuest561Row, Seria21Request};
use std::{collections::BTreeMap, num::NonZeroU64};

fn owner(n: u64) -> AccountId {
    AccountId::new(n).unwrap()
}
fn id(n: u64) -> CharacterId {
    CharacterId::new(n).unwrap()
}
fn item(n: u32) -> ItemId {
    ItemId::new(u64::from(n)).unwrap()
}
fn rules() -> InventoryRules {
    InventoryRules::new(
        128,
        SeriaOffer::ITEMS
            .into_iter()
            .map(|n| (item(n), SeriaOffer::lookup(n).unwrap().stack_limit))
            .chain([3037, 3150, 3155].map(|n| (item(n), i32::MAX as u64))),
    )
    .unwrap()
}
fn version(row: &VersionedCharacter) -> CharacterVersion {
    CharacterVersion {
        owner: row.state.owner(),
        id: row.state.id(),
        revision: row.revision,
    }
}
fn setup(
    gold: u64,
    rows: &[(u16, u32, u64)],
    locks: &[u16],
) -> (MemoryCharacterRepository, VersionedCharacter) {
    let stacks: Vec<_> = rows
        .iter()
        .map(|&(slot, template, quantity)| NativeStack {
            slot,
            item: item(template),
            quantity,
        })
        .collect();
    let mut counts = BTreeMap::<ItemId, u64>::new();
    for stack in &stacks {
        *counts.entry(stack.item).or_default() += stack.quantity;
    }
    let mut role = Character::restore_with_inventory(
        id(1),
        owner(1),
        "合成搜集购买".into(),
        60,
        gold,
        Inventory::from_counts(&rules(), counts).unwrap(),
    )
    .unwrap();
    role.initialize_native_bag(
        NativeBagState::restore(0, stacks, locks.iter().copied(), [], NonZeroU64::MIN).unwrap(),
    )
    .unwrap();
    let store = MemoryCharacterRepository::default();
    let row = store.create(role).unwrap();
    (store, row)
}
fn buy(
    store: &MemoryCharacterRepository,
    before: &VersionedCharacter,
    item: u32,
) -> CommittedSeria21 {
    Seria21Service::new(store, &rules())
        .buy_trusted(
            owner(1),
            Seria21Context {
                selected: Some(version(before)),
                current_player: true,
                phase: Seria21Phase::Town,
                room: SeriaRoom {
                    npc: 2,
                    shop: 15,
                    town: 38,
                    area: 1,
                    special_run: 0,
                    special_party: 0,
                    raid_channel: false,
                },
            },
            Seria21Request { item, quantity: 1 },
        )
        .unwrap()
}
fn evidence(version: CharacterVersion) -> TrustedActiveQuest561<'static> {
    TrustedActiveQuest561 {
        version,
        complete: true,
        accepted: &[3209, 649],
        effective_accepted: &[649, 3209],
        effective_completed: &[674, 3208],
    }
}

#[test]
fn actual_crystal_exchange_fills_one_objective_and_creates_another_missing_mask() {
    let (store, before) = setup(
        150000,
        &[(363, 3033, 999), (366, 3036, 1000), (367, 3037, 104)],
        &[],
    );
    let collection = NativeCollectionService::new(&store);
    let v = version(&before);
    let prior = NativeCollectionQuestState {
        version: v,
        accepted: &[649, 3209],
        effective_completed: &[674, 3208],
    };
    assert_eq!(
        collection
            .inspect_trusted(owner(1), v, prior, 649)
            .unwrap()
            .missing_mask,
        2
    );
    assert_eq!(
        collection
            .inspect_trusted(owner(1), v, prior, 3209)
            .unwrap()
            .missing_mask,
        0
    );
    let committed = buy(&store, &before, 3033);
    let e = evidence(version(committed.character()));
    let service = ActiveQuest561Service::new(&store);
    let list = service
        .plan_after_seria_trusted(owner(1), &committed, Some(e))
        .unwrap()
        .unwrap();
    assert_eq!(
        list.rows(),
        &[
            ActiveQuest561Row {
                quest: 649,
                progress: 0
            },
            ActiveQuest561Row {
                quest: 3209,
                progress: 1
            },
        ]
    );
    assert_eq!(
        ActiveQuest561::decode(ACTIVE_QUEST561_KEY, &list.encode()),
        Ok(list.clone())
    );
    assert_eq!(
        service.plan_after_seria_trusted(owner(1), &committed, Some(e)),
        Ok(Some(list))
    );
    assert_eq!(&store.load(owner(1), id(1)).unwrap(), committed.character());
}

#[test]
fn actual_gold_purchase_recalculates_wallet_missing_not_prior_balance() {
    let (store, before) = setup(150000, &[(363, 3033, 1000), (366, 3036, 1000)], &[]);
    let committed = buy(&store, &before, 1106);
    assert_eq!(committed.character().state.gold(), 149900);
    let e = TrustedActiveQuest561 {
        accepted: &[649],
        effective_accepted: &[649],
        ..evidence(version(committed.character()))
    };
    let list = ActiveQuest561Service::new(&store)
        .plan_after_seria_trusted(owner(1), &committed, Some(e))
        .unwrap()
        .unwrap();
    assert_eq!(
        list.rows(),
        &[ActiveQuest561Row {
            quest: 649,
            progress: 1
        }]
    );
    assert_eq!(&store.load(owner(1), id(1)).unwrap(), committed.character());
}

#[test]
fn actual_awakening_crystal_purchase_with_trusted_job_and_remaining_lock() {
    for locked in [false, true] {
        let locks = if locked { &[121][..] } else { &[][..] };
        let (store, before) = setup(
            1000,
            &[
                (364, 3034, 999),
                (365, 3035, 1000),
                (367, 3037, 104),
                (121, 3150, 100),
                (122, 3155, 100),
            ],
            locks,
        );
        let committed = buy(&store, &before, 3034);
        let v = version(committed.character());
        let e = TrustedActiveQuest561Materials {
            base: TrustedActiveQuest561 {
                version: v,
                complete: true,
                accepted: &[974, 676],
                effective_accepted: &[676, 974],
                effective_completed: &[3427, 649],
            },
            job: 0,
            grow_type: 1,
        };
        let service = ActiveQuest561Service::new(&store);
        let list = service
            .plan_materials_after_seria_trusted(owner(1), &committed, Some(e))
            .unwrap()
            .unwrap();
        assert_eq!(
            list.rows(),
            &[
                ActiveQuest561Row {
                    quest: 676,
                    progress: 1
                },
                ActiveQuest561Row {
                    quest: 974,
                    progress: if locked { 8 } else { 0 }
                },
            ]
        );
        for bad in [
            TrustedActiveQuest561Materials { job: 1, ..e },
            TrustedActiveQuest561Materials { grow_type: 17, ..e },
            TrustedActiveQuest561Materials {
                base: TrustedActiveQuest561 {
                    effective_completed: &[649],
                    ..e.base
                },
                ..e
            },
            TrustedActiveQuest561Materials {
                base: TrustedActiveQuest561 {
                    accepted: &[974, 981],
                    effective_accepted: &[974, 981],
                    ..e.base
                },
                ..e
            },
        ] {
            assert_eq!(
                service.plan_materials_after_seria_trusted(owner(1), &committed, Some(bad)),
                Err(ErrorCode::EligibilityRequired)
            );
        }
        assert_eq!(
            service.plan_after_seria_trusted(owner(1), &committed, Some(e.base)),
            Err(ErrorCode::Unavailable)
        );
        assert_eq!(&store.load(owner(1), id(1)).unwrap(), committed.character());
    }
}

#[test]
fn no_partial_or_stale_projection_and_empty_raw_list_no_notification() {
    let (store, before) = setup(
        150000,
        &[(363, 3033, 999), (366, 3036, 1000), (367, 3037, 104)],
        &[],
    );
    let committed = buy(&store, &before, 3033);
    let v = version(committed.character());
    let e = evidence(v);
    let service = ActiveQuest561Service::new(&store);
    assert_eq!(
        service.plan_after_seria_trusted(owner(1), &committed, None),
        Err(ErrorCode::Unavailable)
    );
    for bad in [
        TrustedActiveQuest561 {
            complete: false,
            ..e
        },
        TrustedActiveQuest561 {
            effective_accepted: &[649],
            ..e
        },
        TrustedActiveQuest561 {
            accepted: &[649, 9999],
            effective_accepted: &[649, 9999],
            ..e
        },
        TrustedActiveQuest561 {
            accepted: &[649, 649],
            effective_accepted: &[649, 649],
            ..e
        },
    ] {
        assert_eq!(
            service.plan_after_seria_trusted(owner(1), &committed, Some(bad)),
            Err(ErrorCode::Unavailable)
        );
    }
    assert_eq!(
        service.plan_after_seria_trusted(owner(2), &committed, Some(e)),
        Err(ErrorCode::CharacterUnavailable)
    );
    assert_eq!(
        service.plan_after_seria_trusted(owner(1), &committed, Some(evidence(version(&before)))),
        Err(ErrorCode::Conflict)
    );
    let empty = TrustedActiveQuest561 {
        accepted: &[],
        effective_accepted: &[],
        ..e
    };
    assert_eq!(
        service.plan_after_seria_trusted(owner(1), &committed, Some(empty)),
        Ok(None)
    );
    assert_eq!(
        service.plan_materials_after_seria_trusted(
            owner(1),
            &committed,
            Some(TrustedActiveQuest561Materials {
                base: empty,
                job: 0,
                grow_type: 1
            })
        ),
        Ok(None)
    );
    let updated = store.set_native_slot_lock(v, 363, true).unwrap();
    assert_eq!(
        service.plan_after_seria_trusted(owner(1), &committed, Some(e)),
        Err(ErrorCode::Conflict)
    );
    assert_eq!(store.load(owner(1), id(1)).unwrap(), updated);
}
