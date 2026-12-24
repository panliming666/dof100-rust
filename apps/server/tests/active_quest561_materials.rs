use dof100_domain::{
    AccountId, Character, CharacterId, Inventory, InventoryRules, ItemId, NativeBagState,
    NativeStack, ROGER_MATERIAL_IDS, ROGER_MATERIAL_STACK_LIMIT,
};
use dof100_server::{
    ActiveQuest561Service, AwakeningMaterialService, CommittedRogerProduction, ErrorCode,
    RogerProductionContext, RogerProductionPhase, RogerProductionRequest, RogerProductionService,
    TrustedActiveQuest561, TrustedActiveQuest561Materials, TrustedAwakeningMaterialState,
};
use dof100_storage::{
    CharacterNativeBagRepository, CharacterRepository, CharacterVersion, MemoryCharacterRepository,
    VersionedCharacter,
};
use dof100_wire::{ACTIVE_QUEST561_KEY, ActiveQuest561, ActiveQuest561Row};
use std::num::NonZeroU64;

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
        ROGER_MATERIAL_IDS
            .into_iter()
            .chain(3033..=3037)
            .map(|n| (item(n), ROGER_MATERIAL_STACK_LIMIT)),
    )
    .unwrap()
}

fn role(locks: &[u16]) -> Character {
    let stacks: Vec<_> = [
        (121, 3151, 1),
        (122, 3155, 99),
        (123, 3150, 100),
        (364, 3034, 1000),
        (365, 3035, 1000),
        (367, 3037, 99),
    ]
    .into_iter()
    .map(|(slot, template, quantity)| NativeStack {
        slot,
        item: item(template),
        quantity,
    })
    .collect();
    let inventory =
        Inventory::from_counts(&rules(), stacks.iter().map(|r| (r.item, r.quantity))).unwrap();
    let mut role = Character::restore_with_inventory(
        id(1),
        owner(1),
        "合成生产任务".into(),
        60,
        2000,
        inventory,
    )
    .unwrap();
    role.initialize_native_bag(
        NativeBagState::restore(0, stacks, locks.iter().copied(), [], NonZeroU64::MIN).unwrap(),
    )
    .unwrap();
    role
}

fn version(row: &VersionedCharacter) -> CharacterVersion {
    CharacterVersion {
        owner: row.state.owner(),
        id: row.state.id(),
        revision: row.revision,
    }
}

fn produce(
    locks: &[u16],
) -> (
    MemoryCharacterRepository,
    CommittedRogerProduction,
    VersionedCharacter,
) {
    let store = MemoryCharacterRepository::default();
    let before = store.create(role(locks)).unwrap();
    let committed = RogerProductionService::new(&store, &rules())
        .produce_trusted(
            owner(1),
            RogerProductionContext {
                selected: Some(version(&before)),
                current_player: true,
                phase: RogerProductionPhase::Town,
                dead: false,
                special_run: 0,
                special_party: 0,
                raid: false,
                town: 40,
                area: 3,
                job: Some(0),
            },
            RogerProductionRequest {
                recipe: 5076,
                quantity: 1,
            },
        )
        .unwrap();
    assert_eq!(committed.gained().item, item(3155));
    assert_eq!(committed.gained().quantity, 1);
    assert_eq!(committed.character().state.gold(), 600);
    (store, committed, before)
}

fn evidence(version: CharacterVersion) -> TrustedActiveQuest561Materials<'static> {
    TrustedActiveQuest561Materials {
        base: TrustedActiveQuest561 {
            version,
            complete: true,
            accepted: &[974, 676],
            effective_accepted: &[676, 974],
            effective_completed: &[3427, 649],
        },
        job: 0,
        grow_type: 1,
    }
}

#[test]
fn actual_production_commit_updates_material_objective_in_complete_sorted_projection() {
    let (store, committed, _before) = produce(&[]);
    let v = version(committed.character());
    let service = ActiveQuest561Service::new(&store);
    let list = service
        .plan_materials_after_production_trusted(owner(1), &committed, Some(evidence(v)))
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
                progress: 0
            },
        ]
    );
    assert_eq!(
        ActiveQuest561::decode(ACTIVE_QUEST561_KEY, &list.encode()),
        Ok(list)
    );
    assert_eq!(&store.load(owner(1), id(1)).unwrap(), committed.character());
    assert_eq!(
        service.plan_after_production_trusted(owner(1), &committed, Some(evidence(v).base)),
        Err(ErrorCode::Unavailable)
    );
}

#[test]
fn actual_locked_material_remains_missing_after_successful_c25() {
    let (store, committed, _) = produce(&[123]);
    let v = version(committed.character());
    let list = ActiveQuest561Service::new(&store)
        .plan_materials_after_production_trusted(owner(1), &committed, Some(evidence(v)))
        .unwrap()
        .unwrap();
    assert_eq!(
        list.rows()[1],
        ActiveQuest561Row {
            quest: 974,
            progress: 8
        }
    );
    let independent = AwakeningMaterialService::new(&store)
        .inspect_trusted(
            owner(1),
            v,
            TrustedAwakeningMaterialState {
                version: v,
                job: 0,
                grow_type: 1,
                accepted: &[974],
                effective_completed: &[3427],
            },
            974,
        )
        .unwrap();
    assert_eq!(independent.missing_mask, list.rows()[1].progress);
    assert_eq!(independent.cost_preview, None);
}

#[test]
fn full_list_and_original_class_prerequisite_or_no_projection() {
    let (store, committed, _) = produce(&[]);
    let service = ActiveQuest561Service::new(&store);
    let e = evidence(version(committed.character()));
    assert_eq!(
        service.plan_materials_after_production_trusted(owner(1), &committed, None),
        Err(ErrorCode::Unavailable)
    );
    for bad in [
        TrustedActiveQuest561 {
            complete: false,
            ..e.base
        },
        TrustedActiveQuest561 {
            accepted: &[974, 974],
            effective_accepted: &[974, 974],
            ..e.base
        },
        TrustedActiveQuest561 {
            accepted: &[974, 6420],
            effective_accepted: &[974, 6420],
            ..e.base
        },
        TrustedActiveQuest561 {
            effective_accepted: &[974],
            ..e.base
        },
        TrustedActiveQuest561 {
            effective_accepted: &[974, 677],
            ..e.base
        },
    ] {
        assert_eq!(
            service.plan_materials_after_production_trusted(
                owner(1),
                &committed,
                Some(TrustedActiveQuest561Materials { base: bad, ..e })
            ),
            Err(ErrorCode::Unavailable)
        );
    }
    for bad in [
        TrustedActiveQuest561Materials { job: 1, ..e },
        TrustedActiveQuest561Materials { grow_type: 17, ..e },
        TrustedActiveQuest561Materials { grow_type: 2, ..e },
        TrustedActiveQuest561Materials {
            base: TrustedActiveQuest561 {
                effective_completed: &[649],
                ..e.base
            },
            ..e
        },
        TrustedActiveQuest561Materials {
            base: TrustedActiveQuest561 {
                effective_completed: &[3427, 649, 974],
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
            service.plan_materials_after_production_trusted(owner(1), &committed, Some(bad)),
            Err(ErrorCode::EligibilityRequired)
        );
    }
    assert_eq!(&store.load(owner(1), id(1)).unwrap(), committed.character());
}

#[test]
fn original_empty_and_old_seven_behavior_compatible() {
    let (store, committed, _) = produce(&[]);
    let service = ActiveQuest561Service::new(&store);
    let e = evidence(version(committed.character()));
    for accepted in [&[][..], &[676][..]] {
        let base = TrustedActiveQuest561 {
            accepted,
            effective_accepted: accepted,
            ..e.base
        };
        let old = service
            .plan_after_production_trusted(owner(1), &committed, Some(base))
            .unwrap();
        let new = service
            .plan_materials_after_production_trusted(
                owner(1),
                &committed,
                Some(TrustedActiveQuest561Materials { base, ..e }),
            )
            .unwrap();
        assert_eq!(new, old);
    }
}

#[test]
fn foreign_owner_precommit_and_stale_readback_never_project() {
    let (store, committed, before) = produce(&[]);
    let e = evidence(version(committed.character()));
    let service = ActiveQuest561Service::new(&store);
    assert_eq!(
        service.plan_materials_after_production_trusted(owner(2), &committed, Some(e)),
        Err(ErrorCode::CharacterUnavailable)
    );
    let wrong_id = TrustedActiveQuest561Materials {
        base: TrustedActiveQuest561 {
            version: CharacterVersion {
                id: id(9),
                ..e.base.version
            },
            ..e.base
        },
        ..e
    };
    assert_eq!(
        service.plan_materials_after_production_trusted(owner(1), &committed, Some(wrong_id)),
        Err(ErrorCode::CharacterUnavailable)
    );
    assert_eq!(
        service.plan_materials_after_production_trusted(
            owner(1),
            &committed,
            Some(evidence(version(&before)))
        ),
        Err(ErrorCode::Conflict)
    );
    let updated = store
        .set_native_slot_lock(e.base.version, 122, true)
        .unwrap();
    assert_eq!(
        service.plan_materials_after_production_trusted(owner(1), &committed, Some(e)),
        Err(ErrorCode::Conflict)
    );
    assert_eq!(store.load(owner(1), id(1)).unwrap(), updated);
}
