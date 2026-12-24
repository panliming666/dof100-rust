use dof100_domain::{
    AccountId, Character, CharacterId, Inventory, InventoryRules, ItemId, NativeBagState,
    NativeStack, ROGER_MATERIAL_IDS, ROGER_MATERIAL_STACK_LIMIT,
};
use dof100_server::{
    ActiveQuest561Service, CommittedRogerProduction, ErrorCode, RogerProductionContext,
    RogerProductionPhase, RogerProductionRequest, RogerProductionService, TrustedActiveQuest561,
};
use dof100_storage::{
    CharacterNativeBagRepository, CharacterRepository, CharacterVersion, MemoryCharacterRepository,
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
fn produce() -> (
    MemoryCharacterRepository,
    CommittedRogerProduction,
    CharacterVersion,
) {
    let rules = InventoryRules::new(
        128,
        ROGER_MATERIAL_IDS
            .into_iter()
            .chain(3033..=3037)
            .map(|n| (item(n), ROGER_MATERIAL_STACK_LIMIT)),
    )
    .unwrap();
    let stacks = vec![
        NativeStack {
            slot: 121,
            item: item(3030),
            quantity: 6,
        },
        NativeStack {
            slot: 363,
            item: item(3033),
            quantity: 1000,
        },
        NativeStack {
            slot: 366,
            item: item(3036),
            quantity: 1000,
        },
        NativeStack {
            slot: 367,
            item: item(3037),
            quantity: 99,
        },
    ];
    let inventory =
        Inventory::from_counts(&rules, stacks.iter().map(|r| (r.item, r.quantity))).unwrap();
    let mut role = Character::restore_with_inventory(
        id(1),
        owner(1),
        "合成任务".into(),
        60,
        150049,
        inventory,
    )
    .unwrap();
    role.initialize_native_bag(
        NativeBagState::restore(0, stacks, [366], [], NonZeroU64::MIN).unwrap(),
    )
    .unwrap();
    let store = MemoryCharacterRepository::default();
    let row = store.create(role).unwrap();
    let committed = RogerProductionService::new(&store, &rules)
        .produce_trusted(
            owner(1),
            RogerProductionContext {
                selected: Some(CharacterVersion {
                    owner: owner(1),
                    id: id(1),
                    revision: row.revision,
                }),
                current_player: true,
                phase: RogerProductionPhase::Town,
                dead: false,
                special_run: 0,
                special_party: 0,
                raid: false,
                town: 40,
                area: 3,
                job: Some(15),
            },
            RogerProductionRequest {
                recipe: 5057,
                quantity: 1,
            },
        )
        .unwrap();
    let version = CharacterVersion {
        owner: owner(1),
        id: id(1),
        revision: committed.character().revision,
    };
    assert_eq!(committed.character().state.gold(), 149999);
    (store, committed, version)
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
fn actual_post_production_gold_locked_stacks_and_order_drive_mask() {
    let (store, committed, version) = produce();
    let service = ActiveQuest561Service::new(&store);
    let list = service
        .plan_after_production_trusted(owner(1), &committed, Some(evidence(version)))
        .unwrap()
        .unwrap();
    assert_eq!(
        list.rows(),
        &[
            ActiveQuest561Row {
                quest: 649,
                progress: 5
            },
            ActiveQuest561Row {
                quest: 3209,
                progress: 1
            },
        ]
    );
    assert_eq!(
        ActiveQuest561::decode(ACTIVE_QUEST561_KEY, &list.encode()),
        Ok(list)
    );
    assert_eq!(&store.load(owner(1), id(1)).unwrap(), committed.character());
}

#[test]
fn missing_complete_mixed_filtered_duplicate_or_ineligible_never_partial() {
    let (store, committed, version) = produce();
    let service = ActiveQuest561Service::new(&store);
    let e = evidence(version);
    assert_eq!(
        service.plan_after_production_trusted(owner(1), &committed, None),
        Err(ErrorCode::Unavailable)
    );
    for invalid in [
        TrustedActiveQuest561 {
            complete: false,
            ..e
        },
        TrustedActiveQuest561 {
            accepted: &[649, 649],
            effective_accepted: &[649, 649],
            ..e
        },
        TrustedActiveQuest561 {
            accepted: &[649, 9999],
            effective_accepted: &[649, 9999],
            ..e
        },
        TrustedActiveQuest561 {
            effective_accepted: &[649],
            ..e
        },
        TrustedActiveQuest561 {
            effective_accepted: &[650, 3209],
            ..e
        },
    ] {
        assert_eq!(
            service.plan_after_production_trusted(owner(1), &committed, Some(invalid)),
            Err(ErrorCode::Unavailable)
        );
    }
    assert_eq!(
        service.plan_after_production_trusted(
            owner(1),
            &committed,
            Some(TrustedActiveQuest561 {
                effective_completed: &[674],
                ..e
            })
        ),
        Err(ErrorCode::EligibilityRequired)
    );
    assert_eq!(
        service.plan_after_production_trusted(
            owner(1),
            &committed,
            Some(TrustedActiveQuest561 {
                accepted: &[],
                effective_accepted: &[],
                ..e
            })
        ),
        Ok(None)
    );
    assert_eq!(&store.load(owner(1), id(1)).unwrap(), committed.character());
}

#[test]
fn foreign_identity_or_stale_commit_cannot_project() {
    let (store, committed, version) = produce();
    let service = ActiveQuest561Service::new(&store);
    let e = evidence(version);
    assert_eq!(
        service.plan_after_production_trusted(owner(2), &committed, Some(e)),
        Err(ErrorCode::CharacterUnavailable)
    );
    for invalid in [
        CharacterVersion {
            owner: owner(2),
            ..version
        },
        CharacterVersion {
            id: id(2),
            ..version
        },
    ] {
        assert_eq!(
            service.plan_after_production_trusted(owner(1), &committed, Some(evidence(invalid))),
            Err(ErrorCode::CharacterUnavailable)
        );
    }
    assert_eq!(
        service.plan_after_production_trusted(
            owner(1),
            &committed,
            Some(evidence(CharacterVersion {
                revision: 0,
                ..version
            }))
        ),
        Err(ErrorCode::Conflict)
    );
    let updated = store.set_native_slot_lock(version, 363, true).unwrap();
    assert_eq!(
        service.plan_after_production_trusted(owner(1), &committed, Some(e)),
        Err(ErrorCode::Conflict)
    );
    assert_eq!(store.load(owner(1), id(1)).unwrap(), updated);
}
