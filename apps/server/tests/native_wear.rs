use dof100_domain::{
    AccountId, Character, CharacterId, EquipmentInstance, ExpectedNativeSlot, Inventory,
    InventoryRules, ItemId, NativeBagState, NativeStack, NativeTitleInstance, NativeWearError,
    NativeWearState, SeriaOffer, TITLE_ACTOR_SLOT, TITLE_ITEM, TitleBagPosition,
    TitleExchangeRequest, VerifiedTitleEligibility,
};
#[cfg(unix)]
use dof100_domain::{
    FatigueDay, FatigueState, QuestCatalog, QuestDefinition, QuestId, QuestSignal, QuestStep,
    VerifiedQuestEvent,
};
use dof100_server::{ErrorCode, NativeWearContext, NativeWearService};
use dof100_storage::{
    CharacterNativeWearRepository, CharacterRepository, CharacterVersion,
    MemoryCharacterRepository, NativeWearTransactionError, StoreError, TitleExchangeReceipt,
    VersionedCharacter,
};
use std::{
    collections::BTreeMap,
    num::NonZeroU64,
    sync::{Arc, Barrier},
    thread,
};

fn nz(n: u64) -> NonZeroU64 {
    NonZeroU64::new(n).unwrap()
}
fn owner(n: u64) -> AccountId {
    AccountId::new(n).unwrap()
}
fn id(n: u64) -> CharacterId {
    CharacterId::new(n).unwrap()
}
fn item(n: u32) -> ItemId {
    ItemId::new(u64::from(n)).unwrap()
}
fn stack(slot: u16, n: u32, quantity: u64) -> NativeStack {
    NativeStack {
        slot,
        item: item(n),
        quantity,
    }
}
fn instance(slot: u16, n: u64) -> EquipmentInstance {
    EquipmentInstance { slot, id: nz(n) }
}
fn title(n: u64) -> NativeTitleInstance {
    NativeTitleInstance {
        item: item(TITLE_ITEM),
        instance: nz(n),
    }
}
fn rules(capacity: u32) -> InventoryRules {
    InventoryRules::new(
        capacity,
        SeriaOffer::ITEMS
            .into_iter()
            .map(|n| (item(n), SeriaOffer::lookup(n).unwrap().stack_limit)),
    )
    .unwrap()
}
fn state(
    n: u64,
    stacks: Vec<NativeStack>,
    locks: Vec<u16>,
    instances: Vec<EquipmentInstance>,
    layout: (u64, u16),
    wear: Option<NativeWearState>,
    rules: &InventoryRules,
) -> Character {
    let (next, extra) = layout;
    let mut counts = BTreeMap::<ItemId, u64>::new();
    for s in &stacks {
        *counts.entry(s.item).or_default() += s.quantity;
    }
    let mut state = Character::restore_with_inventory(
        id(n),
        owner(1),
        "合成称号".into(),
        1,
        99,
        Inventory::from_counts(rules, counts).unwrap(),
    )
    .unwrap();
    state
        .initialize_native_bag(
            NativeBagState::restore(extra, stacks, locks, instances, nz(next)).unwrap(),
        )
        .unwrap();
    if let Some(wear) = wear {
        state.initialize_native_wear(wear).unwrap();
    }
    state
}
fn k(row: &VersionedCharacter) -> CharacterVersion {
    CharacterVersion {
        owner: row.state.owner(),
        id: row.state.id(),
        revision: row.revision,
    }
}
fn ctx(row: &VersionedCharacter) -> NativeWearContext {
    NativeWearContext {
        owner: row.state.owner(),
        character: row.state.id(),
    }
}
fn req(row: &VersionedCharacter, slot: u16, count: u32) -> TitleExchangeRequest {
    TitleExchangeRequest {
        bag: TitleBagPosition::Explicit(ExpectedNativeSlot {
            slot,
            identity: row.state.native_bag().unwrap().slot_identity(slot),
        }),
        actor_slot: TITLE_ACTOR_SLOT,
        expected_worn: row.state.native_wear().and_then(NativeWearState::title),
        count,
    }
}
fn auto(row: &VersionedCharacter) -> TitleExchangeRequest {
    TitleExchangeRequest {
        bag: TitleBagPosition::AutoUnequip,
        actor_slot: TITLE_ACTOR_SLOT,
        expected_worn: row.state.native_wear().and_then(NativeWearState::title),
        count: 1,
    }
}
fn approval(row: &VersionedCharacter, instance: u64) -> VerifiedTitleEligibility {
    VerifiedTitleEligibility {
        owner: row.state.owner(),
        character: row.state.id(),
        revision: row.revision,
        item: item(TITLE_ITEM),
        instance: nz(instance),
    }
}
fn read<R: CharacterRepository>(store: &R, row: &VersionedCharacter) -> VersionedCharacter {
    store.load(row.state.owner(), row.state.id()).unwrap()
}
fn exchange<R: CharacterNativeWearRepository>(
    store: &R,
    rules: &InventoryRules,
    row: &VersionedCharacter,
    request: TitleExchangeRequest,
    approval: Option<VerifiedTitleEligibility>,
) -> Result<TitleExchangeReceipt, ErrorCode> {
    NativeWearService::new(store, rules).exchange_trusted(
        owner(1),
        k(row),
        ctx(row),
        request,
        approval,
    )
}
fn worn(row: &VersionedCharacter) -> Option<NativeTitleInstance> {
    row.state.native_wear().unwrap().title()
}
fn assert_conserved(a: &VersionedCharacter, b: &VersionedCharacter) {
    assert_eq!(a.state.gold(), b.state.gold());
    assert_eq!(a.state.quests(), b.state.quests());
    assert_eq!(a.state.fatigue(), b.state.fatigue());
    let total = |r: &VersionedCharacter| {
        r.state.inventory().quantity(item(TITLE_ITEM)) + u64::from(worn(r).is_some())
    };
    assert_eq!(total(a), total(b));
    let old = a.state.native_bag().unwrap();
    let new = b.state.native_bag().unwrap();
    assert_eq!(old.next_instance(), new.next_instance());
    assert_eq!(
        old.locked_slots().collect::<Vec<_>>(),
        new.locked_slots().collect::<Vec<_>>()
    );
    let ids = |r: &VersionedCharacter| {
        let mut ids: Vec<_> = r
            .state
            .native_bag()
            .unwrap()
            .equipment_instances()
            .map(|s| s.id)
            .collect();
        if let Some(t) = worn(r) {
            ids.push(t.instance);
        }
        ids.sort();
        ids
    };
    assert_eq!(ids(a), ids(b));
    let others = |r: &VersionedCharacter| {
        r.state
            .inventory()
            .counts()
            .filter(|(i, _)| *i != item(TITLE_ITEM))
            .collect::<Vec<_>>()
    };
    assert_eq!(others(a), others(b));
    new.verify_inventory(b.state.inventory()).unwrap();
    b.state.native_wear().unwrap().verify_bag(new).unwrap();
}

#[test]
fn legacy_v3_unknown_worn_state_and_duplicate_instance_rejected() {
    let rules = rules(128);
    let store = MemoryCharacterRepository::default();
    let initial = store
        .create(state(
            1,
            vec![stack(9, TITLE_ITEM, 1)],
            vec![],
            vec![instance(9, 1)],
            (3, 0),
            None,
            &rules,
        ))
        .unwrap();
    assert_eq!(
        exchange(
            &store,
            &rules,
            &initial,
            req(&initial, 9, 1),
            Some(approval(&initial, 1))
        ),
        Err(ErrorCode::Unavailable)
    );
    let duplicate = NativeWearState::restore(Some(title(1)), false).unwrap();
    assert_eq!(
        store.initialize_native_wear(k(&initial), duplicate),
        Err(NativeWearTransactionError::Domain(
            NativeWearError::InvalidInstance
        ))
    );
    assert_eq!(read(&store, &initial), initial);
    let ready = store
        .initialize_native_wear(k(&initial), NativeWearState::empty())
        .unwrap();
    assert_eq!(
        store.initialize_native_wear(k(&ready), NativeWearState::empty()),
        Err(NativeWearTransactionError::Domain(
            NativeWearError::AlreadyInitialized
        ))
    );
    assert_eq!(
        store.save(ready.revision, initial.state),
        Err(StoreError::NativeStateWouldBeLost)
    );
}

#[test]
fn equip_then_explicit_unequip_preserves_instance_and_carry_quantity() {
    let rules = rules(128);
    let store = MemoryCharacterRepository::default();
    let initial = store
        .create(state(
            1,
            vec![stack(9, TITLE_ITEM, 1), stack(65, 1106, 2)],
            vec![],
            vec![instance(9, 1)],
            (2, 0),
            Some(NativeWearState::empty()),
            &rules,
        ))
        .unwrap();
    let a = exchange(
        &store,
        &rules,
        &initial,
        req(&initial, 9, 1),
        Some(approval(&initial, 1)),
    )
    .unwrap();
    assert_eq!(a.outcome.actor_slot, 13);
    assert_eq!(worn(&a.character), Some(title(1)));
    assert_eq!(a.character.state.inventory().quantity(item(TITLE_ITEM)), 0);
    assert_eq!(
        a.character.state.native_bag().unwrap().slot_identity(9),
        None
    );
    assert_conserved(&initial, &a.character);
    let b = exchange(&store, &rules, &a.character, req(&a.character, 3, 0), None).unwrap();
    assert_eq!(worn(&b.character), None);
    assert_eq!(b.character.state.inventory().quantity(item(TITLE_ITEM)), 1);
    assert_eq!(
        b.character
            .state
            .native_bag()
            .unwrap()
            .slot_identity(3)
            .unwrap()
            .instance,
        Some(nz(1))
    );
    assert_conserved(&initial, &b.character);
}

#[test]
fn same_template_two_distinct_instances_swap_and_approval_must_match_exact() {
    let rules = rules(128);
    let store = MemoryCharacterRepository::default();
    let initial = store
        .create(state(
            1,
            vec![stack(9, TITLE_ITEM, 1)],
            vec![],
            vec![instance(9, 1)],
            (3, 0),
            Some(NativeWearState::restore(Some(title(2)), false).unwrap()),
            &rules,
        ))
        .unwrap();
    let good = approval(&initial, 1);
    for wrong in [
        None,
        Some(VerifiedTitleEligibility {
            instance: nz(2),
            ..good
        }),
        Some(VerifiedTitleEligibility {
            owner: owner(2),
            ..good
        }),
        Some(VerifiedTitleEligibility {
            character: id(2),
            ..good
        }),
        Some(VerifiedTitleEligibility {
            item: item(1106),
            ..good
        }),
        Some(VerifiedTitleEligibility {
            revision: 1,
            ..good
        }),
    ] {
        assert_eq!(
            exchange(&store, &rules, &initial, req(&initial, 9, 1), wrong),
            Err(ErrorCode::EligibilityRequired)
        );
        assert_eq!(read(&store, &initial), initial);
    }
    let worn = exchange(&store, &rules, &initial, req(&initial, 9, 0), Some(good))
        .unwrap()
        .character;
    assert_eq!(
        worn.state
            .native_bag()
            .unwrap()
            .slot_identity(9)
            .unwrap()
            .instance,
        Some(nz(2))
    );
    assert_eq!(self::worn(&worn), Some(title(1)));
    assert_eq!(worn.state.inventory().quantity(item(TITLE_ITEM)), 1);
    assert_conserved(&initial, &worn);
    assert_eq!(
        exchange(&store, &rules, &worn, req(&worn, 9, 1), Some(good)),
        Err(ErrorCode::EligibilityRequired)
    );
    assert_eq!(
        exchange(&store, &rules, &initial, req(&initial, 9, 1), Some(good)),
        Err(ErrorCode::Conflict)
    );
}

#[test]
fn locks_wrong_slot_identity_quantity_other_item_and_foreign_account_refuse() {
    let rules = rules(128);
    let store = MemoryCharacterRepository::default();
    let initial = store
        .create(state(
            1,
            vec![stack(9, TITLE_ITEM, 1), stack(3, 1106, 1)],
            vec![9, 10],
            vec![instance(9, 1)],
            (3, 0),
            Some(NativeWearState::restore(Some(title(2)), false).unwrap()),
            &rules,
        ))
        .unwrap();
    assert_eq!(
        exchange(
            &store,
            &rules,
            &initial,
            req(&initial, 9, 1),
            Some(approval(&initial, 1))
        ),
        Err(ErrorCode::ItemLocked)
    );
    assert_eq!(
        exchange(&store, &rules, &initial, req(&initial, 10, 1), None),
        Err(ErrorCode::ItemLocked)
    );
    assert_eq!(
        exchange(&store, &rules, &initial, req(&initial, 41, 1), None),
        Err(ErrorCode::InvalidCommand)
    );
    assert_eq!(
        exchange(&store, &rules, &initial, req(&initial, 3, 1), None),
        Err(ErrorCode::InvalidCommand)
    );
    assert_eq!(
        exchange(
            &store,
            &rules,
            &initial,
            TitleExchangeRequest {
                actor_slot: 17,
                ..req(&initial, 11, 1)
            },
            None
        ),
        Err(ErrorCode::InvalidCommand)
    );
    assert_eq!(
        exchange(&store, &rules, &initial, req(&initial, 11, 2), None),
        Err(ErrorCode::InvalidCommand)
    );
    assert_eq!(
        exchange(
            &store,
            &rules,
            &initial,
            TitleExchangeRequest {
                expected_worn: None,
                ..req(&initial, 11, 1)
            },
            None
        ),
        Err(ErrorCode::Conflict)
    );
    let svc = NativeWearService::new(&store, &rules);
    assert_eq!(
        svc.exchange_trusted(
            owner(2),
            k(&initial),
            ctx(&initial),
            req(&initial, 11, 1),
            None
        ),
        Err(ErrorCode::CharacterUnavailable)
    );
    assert_eq!(read(&store, &initial), initial);
    let locked = store.set_native_title_lock(k(&initial), true).unwrap();
    assert_eq!(
        exchange(&store, &rules, &locked, auto(&locked), None),
        Err(ErrorCode::ItemLocked)
    );
    assert_eq!(read(&store, &locked), locked);
}

#[test]
fn automatic_unequip_uses_first_unlocked_equipment_slot_not_quickbar_and_expansion() {
    let rules = rules(128);
    let store = MemoryCharacterRepository::default();
    let initial = store
        .create(state(
            1,
            vec![stack(10, TITLE_ITEM, 1)],
            vec![9],
            vec![instance(10, 1)],
            (3, 0),
            Some(NativeWearState::restore(Some(title(2)), false).unwrap()),
            &rules,
        ))
        .unwrap();
    let out = exchange(&store, &rules, &initial, auto(&initial), None).unwrap();
    assert_eq!(out.outcome.bag.slot, 11);
    assert_eq!(
        out.character
            .state
            .native_bag()
            .unwrap()
            .slot_identity(11)
            .unwrap()
            .instance,
        Some(nz(2))
    );
    assert_conserved(&initial, &out.character);
    let stacks: Vec<_> = (9..=40).map(|s| stack(s, TITLE_ITEM, 1)).collect();
    let instances: Vec<_> = (9..=40).map(|s| instance(s, u64::from(s))).collect();
    let expanded = store
        .create(state(
            2,
            stacks.clone(),
            vec![41],
            instances.clone(),
            (100, 8),
            Some(NativeWearState::restore(Some(title(99)), false).unwrap()),
            &rules,
        ))
        .unwrap();
    assert_eq!(
        exchange(&store, &rules, &expanded, auto(&expanded), None)
            .unwrap()
            .outcome
            .bag
            .slot,
        42
    );
    let full = store
        .create(state(
            3,
            stacks,
            vec![],
            instances,
            (100, 0),
            Some(NativeWearState::restore(Some(title(99)), false).unwrap()),
            &rules,
        ))
        .unwrap();
    assert_eq!(
        exchange(&store, &rules, &full, auto(&full), None),
        Err(ErrorCode::CapacityExceeded)
    );
    assert_eq!(read(&store, &full), full);
}

#[test]
fn aggregate_capacity_failure_on_unequip_rolls_back_and_empty_both_rejected() {
    let rules = rules(0);
    let store = MemoryCharacterRepository::default();
    let initial = store
        .create(state(
            1,
            vec![],
            vec![],
            vec![],
            (2, 0),
            Some(NativeWearState::restore(Some(title(1)), false).unwrap()),
            &rules,
        ))
        .unwrap();
    assert_eq!(
        exchange(&store, &rules, &initial, auto(&initial), None),
        Err(ErrorCode::CapacityExceeded)
    );
    assert_eq!(read(&store, &initial), initial);
    let empty = store
        .create(state(
            2,
            vec![],
            vec![],
            vec![],
            (1, 0),
            Some(NativeWearState::empty()),
            &rules,
        ))
        .unwrap();
    assert_eq!(
        exchange(&store, &rules, &empty, req(&empty, 9, 0), None),
        Err(ErrorCode::InvalidCommand)
    );
    assert_eq!(
        exchange(&store, &rules, &empty, auto(&empty), None),
        Err(ErrorCode::InvalidCommand)
    );
}

#[test]
fn concurrent_same_revision_equips_one_instance() {
    let store = Arc::new(MemoryCharacterRepository::default());
    let initial = store
        .create(state(
            1,
            vec![stack(9, TITLE_ITEM, 1), stack(10, TITLE_ITEM, 1)],
            vec![],
            vec![instance(9, 1), instance(10, 2)],
            (3, 0),
            Some(NativeWearState::empty()),
            &rules(128),
        ))
        .unwrap();
    let barrier = Arc::new(Barrier::new(3));
    let workers: Vec<_> = [(9, 1), (10, 2)]
        .into_iter()
        .map(|(slot, instance)| {
            let store = Arc::clone(&store);
            let barrier = Arc::clone(&barrier);
            let row = initial.clone();
            thread::spawn(move || {
                barrier.wait();
                exchange(
                    &*store,
                    &rules(128),
                    &row,
                    req(&row, slot, 1),
                    Some(approval(&row, instance)),
                )
            })
        })
        .collect();
    barrier.wait();
    let results: Vec<_> = workers.into_iter().map(|w| w.join().unwrap()).collect();
    assert_eq!(results.iter().filter(|r| r.is_ok()).count(), 1);
    assert_eq!(
        results
            .iter()
            .filter(|r| **r == Err(ErrorCode::Conflict))
            .count(),
        1
    );
    let saved = read(&*store, &initial);
    assert_eq!(saved.revision, 1);
    assert_conserved(&initial, &saved);
}

#[cfg(unix)]
#[test]
fn v4_file_reopen_wear_lock_qualification_and_write_failure_preserve_other_state() {
    use dof100_storage::{SnapshotCodec, SnapshotFileRepository};
    use std::{
        fs,
        time::{SystemTime, UNIX_EPOCH},
    };
    let path = std::env::temp_dir().join(format!(
        "dof100-native-wear-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir(&path).unwrap();
    let rules = rules(128);
    let quests = QuestCatalog::new([QuestDefinition {
        id: QuestId::new(1).unwrap(),
        prerequisites: vec![],
        steps: vec![QuestStep {
            signal: QuestSignal::NpcDialogue(nz(1)),
            materials: vec![],
            rewards: vec![],
            reward_gold: 3,
        }],
    }])
    .unwrap();
    let codec = || SnapshotCodec::new(nz(1), &rules, &quests);
    let store = SnapshotFileRepository::create(&path, codec()).unwrap();
    let mut s = state(
        1,
        vec![stack(9, TITLE_ITEM, 1)],
        vec![],
        vec![instance(9, 7)],
        (8, 0),
        Some(NativeWearState::empty()),
        &rules,
    );
    s.initialize_fatigue(
        FatigueState::restore(156, 20, Some(FatigueDay::from_ordinal(1)), [nz(5)]).unwrap(),
    )
    .unwrap();
    s.start_quest(&quests, QuestId::new(1).unwrap()).unwrap();
    s.advance_quest(
        &quests,
        &rules,
        QuestId::new(1).unwrap(),
        0,
        VerifiedQuestEvent {
            id: nz(6),
            signal: QuestSignal::NpcDialogue(nz(1)),
        },
    )
    .unwrap();
    let initial = store.create(s).unwrap();
    let equipped = exchange(
        &store,
        &rules,
        &initial,
        req(&initial, 9, 1),
        Some(approval(&initial, 7)),
    )
    .unwrap()
    .character;
    fs::write(path.join("characters.pending"), b"synthetic failure").unwrap();
    assert_eq!(
        exchange(&store, &rules, &equipped, auto(&equipped), None),
        Err(ErrorCode::Unavailable)
    );
    assert_eq!(read(&store, &equipped), equipped);
    fs::remove_file(path.join("characters.pending")).unwrap();
    let locked = store.set_native_title_lock(k(&equipped), true).unwrap();
    drop(store);
    let reopened = SnapshotFileRepository::open(&path, codec()).unwrap();
    let restored = read(&reopened, &locked);
    assert_eq!(restored, locked);
    assert_eq!(worn(&restored), Some(title(7)));
    assert!(restored.state.native_wear().unwrap().locked());
    assert_eq!(
        exchange(&reopened, &rules, &restored, auto(&restored), None),
        Err(ErrorCode::ItemLocked)
    );
    let unlocked = reopened.set_native_title_lock(k(&restored), false).unwrap();
    let final_row = exchange(&reopened, &rules, &unlocked, auto(&unlocked), None)
        .unwrap()
        .character;
    assert_conserved(&initial, &final_row);
    drop(reopened);
    fs::remove_dir_all(path).unwrap();
}

fn title_scope(row: &VersionedCharacter, slot: u16) -> dof100_domain::TrustedTitleRecordProjection {
    use dof100_domain::{TitleRecordEvidence, TrustedTitleRecordProjection};
    TrustedTitleRecordProjection {
        owner: row.state.owner(),
        character: row.state.id(),
        revision: row.revision,
        bag: ExpectedNativeSlot {
            slot,
            identity: row.state.native_bag().unwrap().slot_identity(slot),
        },
        worn: row.state.native_wear().and_then(NativeWearState::title),
        equipment_records: TitleRecordEvidence::ConfirmedAbsent,
        skill_switch_records: TitleRecordEvidence::ConfirmedAbsent,
    }
}
fn original<R: CharacterNativeWearRepository>(
    store: &R,
    rules: &InventoryRules,
    row: &VersionedCharacter,
    request: TitleExchangeRequest,
    scope: Option<dof100_domain::TrustedTitleRecordProjection>,
) -> Result<TitleExchangeReceipt, ErrorCode> {
    NativeWearService::new(store, rules).exchange_original_trusted(
        owner(1),
        k(row),
        ctx(row),
        request,
        scope,
    )
}
#[test]
fn original_title_metadata_exact_known_and_persisted_level_boundaries() {
    use dof100_domain::{OriginalTitleMetadata, original_title_metadata};
    assert_eq!(
        original_title_metadata(item(TITLE_ITEM)),
        Some(OriginalTitleMetadata {
            minimum_level: 1,
            rarity: 2,
            internal_slot: 17,
            maximum_durability: 0
        })
    );
    for unknown in [1106, 400330061, 400330063, u32::MAX] {
        assert_eq!(original_title_metadata(item(unknown)), None);
    }
    let rules = rules(128);
    let store = MemoryCharacterRepository::default();
    for (n, level) in [(1, 1), (2, 100)] {
        let mut character = Character::restore_with_inventory(
            id(n),
            owner(1),
            "合成原版资格".into(),
            level,
            99,
            Inventory::from_counts(&rules, [(item(TITLE_ITEM), 1)]).unwrap(),
        )
        .unwrap();
        character
            .initialize_native_bag(
                NativeBagState::restore(
                    0,
                    vec![stack(9, TITLE_ITEM, 1)],
                    [],
                    [instance(9, 1)],
                    nz(2),
                )
                .unwrap(),
            )
            .unwrap();
        character
            .initialize_native_wear(NativeWearState::empty())
            .unwrap();
        let a = store.create(character).unwrap();
        let e = original(&store, &rules, &a, req(&a, 9, 1), Some(title_scope(&a, 9))).unwrap();
        assert_eq!(e.character.state.level(), level);
        assert_eq!(worn(&e.character), Some(title(1)));
        assert_conserved(&a, &e.character);
    }
    let invalid = Character::restore(id(3), owner(1), "合成无效等级".into(), 0, 0);
    assert!(invalid.is_err());
}
#[test]
fn original_title_projection_missing_unknown_or_present_records_rejects_without_commit() {
    use dof100_domain::{TitleRecordEvidence as S, TrustedTitleRecordProjection as P};
    let rules = rules(128);
    let store = MemoryCharacterRepository::default();
    let a = store
        .create(state(
            1,
            vec![stack(9, TITLE_ITEM, 1)],
            vec![],
            vec![instance(9, 1)],
            (2, 0),
            Some(NativeWearState::empty()),
            &rules,
        ))
        .unwrap();
    let p = title_scope(&a, 9);
    for bad in [
        None,
        Some(P {
            equipment_records: S::Unknown,
            ..p
        }),
        Some(P {
            equipment_records: S::PresentUnsupported,
            ..p
        }),
        Some(P {
            skill_switch_records: S::Unknown,
            ..p
        }),
        Some(P {
            skill_switch_records: S::PresentUnsupported,
            ..p
        }),
    ] {
        assert_eq!(
            original(&store, &rules, &a, req(&a, 9, 1), bad),
            Err(ErrorCode::EligibilityRequired)
        );
        assert_eq!(read(&store, &a), a);
    }
    // 明确旧V3没有已知穿戴状态，不能只给投影就自动初始化。
    let old = store
        .create(state(
            2,
            vec![stack(9, TITLE_ITEM, 1)],
            vec![],
            vec![instance(9, 1)],
            (2, 0),
            None,
            &rules,
        ))
        .unwrap();
    let fake = title_scope(&old, 9);
    assert_eq!(
        original(&store, &rules, &old, req(&old, 9, 1), Some(fake)),
        Err(ErrorCode::Unavailable)
    );
    assert_eq!(read(&store, &old), old);
}
#[test]
fn original_title_projection_bound_to_role_owner_revision_and_exact_both_instances() {
    use dof100_domain::TrustedTitleRecordProjection as P;
    let rules = rules(128);
    let store = MemoryCharacterRepository::default();
    let a = store
        .create(state(
            1,
            vec![stack(9, TITLE_ITEM, 1), stack(10, TITLE_ITEM, 1)],
            vec![],
            vec![instance(9, 1), instance(10, 3)],
            (4, 0),
            Some(NativeWearState::restore(Some(title(2)), false).unwrap()),
            &rules,
        ))
        .unwrap();
    let p = title_scope(&a, 9);
    for forged in [
        P {
            owner: owner(2),
            ..p
        },
        P {
            character: id(2),
            ..p
        },
        P { revision: 1, ..p },
        P {
            bag: title_scope(&a, 10).bag,
            ..p
        },
        P {
            worn: Some(title(3)),
            ..p
        },
        P {
            bag: ExpectedNativeSlot {
                slot: 9,
                identity: title_scope(&a, 10).bag.identity,
            },
            ..p
        },
    ] {
        assert_eq!(
            original(&store, &rules, &a, req(&a, 9, 1), Some(forged)),
            Err(ErrorCode::Conflict)
        );
        assert_eq!(read(&store, &a), a);
    }
    assert_eq!(
        NativeWearService::new(&store, &rules).exchange_original_trusted(
            owner(2),
            k(&a),
            ctx(&a),
            req(&a, 9, 1),
            Some(p)
        ),
        Err(ErrorCode::CharacterUnavailable)
    );
    let b = original(&store, &rules, &a, req(&a, 9, 1), Some(p))
        .unwrap()
        .character;
    assert_eq!(worn(&b), Some(title(1)));
    assert_conserved(&a, &b);
    assert_eq!(
        original(&store, &rules, &a, req(&a, 9, 1), Some(p)),
        Err(ErrorCode::Conflict)
    );
    assert_eq!(
        original(&store, &rules, &b, req(&b, 9, 1), Some(p)),
        Err(ErrorCode::Conflict)
    );
    assert_eq!(read(&store, &a), b);
}
#[test]
fn original_title_unequip_auto_resolved_slot_and_locks_still_enforced() {
    let rules = rules(128);
    let store = MemoryCharacterRepository::default();
    let a = store
        .create(state(
            1,
            vec![stack(10, TITLE_ITEM, 1)],
            vec![9],
            vec![instance(10, 1)],
            (3, 0),
            Some(NativeWearState::restore(Some(title(2)), false).unwrap()),
            &rules,
        ))
        .unwrap();
    assert_eq!(
        original(&store, &rules, &a, auto(&a), Some(title_scope(&a, 9))),
        Err(ErrorCode::Conflict)
    );
    assert_eq!(
        original(&store, &rules, &a, req(&a, 9, 1), Some(title_scope(&a, 9))),
        Err(ErrorCode::ItemLocked)
    );
    let b = original(&store, &rules, &a, auto(&a), Some(title_scope(&a, 11)))
        .unwrap()
        .character;
    assert_eq!(worn(&b), None);
    assert_eq!(
        b.state
            .native_bag()
            .unwrap()
            .slot_identity(11)
            .unwrap()
            .instance,
        Some(nz(2))
    );
    assert_conserved(&a, &b);
    let c = store.set_native_title_lock(k(&b), true).unwrap();
    assert_eq!(
        original(
            &store,
            &rules,
            &c,
            req(&c, 11, 1),
            Some(title_scope(&c, 11))
        ),
        Err(ErrorCode::ItemLocked)
    );
    assert_eq!(read(&store, &a), c);
}
#[test]
fn original_title_rejects_unverified_template_even_if_projection_explicit() {
    let rules = rules(128);
    let store = MemoryCharacterRepository::default();
    let a = store
        .create(state(
            1,
            vec![stack(3, 1106, 1)],
            vec![],
            vec![],
            (1, 0),
            Some(NativeWearState::empty()),
            &rules,
        ))
        .unwrap();
    assert_eq!(
        original(&store, &rules, &a, req(&a, 3, 1), Some(title_scope(&a, 3))),
        Err(ErrorCode::InvalidCommand)
    );
    assert_eq!(read(&store, &a), a);
}
