use dof100_domain::{
    AccountId, Character, CharacterId, Inventory, InventoryRules, ItemId, NativeBagState,
    NativeStack,
};
use dof100_server::{
    Collection33Service, ErrorCode, NativeCollectionQuestState, TrustedCollection33Context,
};
use dof100_storage::{
    CharacterNativeBagRepository, CharacterRepository, CharacterVersion, MemoryCharacterRepository,
    VersionedCharacter,
};
use dof100_wire::QuestTrigger33Reply;
use std::num::NonZeroU64;

fn owner(n: u64) -> AccountId {
    AccountId::new(n).unwrap()
}
fn id(n: u64) -> CharacterId {
    CharacterId::new(n).unwrap()
}
fn item(n: u64) -> ItemId {
    ItemId::new(n).unwrap()
}
fn version(row: &VersionedCharacter) -> CharacterVersion {
    CharacterVersion {
        owner: row.state.owner(),
        id: row.state.id(),
        revision: row.revision,
    }
}
fn context(version: CharacterVersion) -> TrustedCollection33Context<'static> {
    TrustedCollection33Context {
        current_player: true,
        ordinary_collection_quest: Some(649),
        state: NativeCollectionQuestState {
            version,
            accepted: &[649],
            effective_completed: &[674],
        },
    }
}
fn setup() -> (MemoryCharacterRepository, VersionedCharacter) {
    let rules = InventoryRules::new(16, (3033..=3037).map(|n| (item(n), i32::MAX as u64))).unwrap();
    let stacks = vec![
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
    ];
    let inventory =
        Inventory::from_counts(&rules, stacks.iter().map(|s| (s.item, s.quantity))).unwrap();
    let mut role = Character::restore_with_inventory(
        id(1),
        owner(1),
        "合成查询".into(),
        60,
        150000,
        inventory,
    )
    .unwrap();
    role.initialize_native_bag(
        NativeBagState::restore(0, stacks, [], [], NonZeroU64::MIN).unwrap(),
    )
    .unwrap();
    let store = MemoryCharacterRepository::default();
    let saved = store.create(role).unwrap();
    (store, saved)
}
const QUERY: [u8; 6] = [33, 0, 137, 2, 0xab, 0xcd];

#[test]
fn repeated_query_reads_current_mask_without_mutating_or_claiming_completion() {
    let (store, row) = setup();
    let service = Collection33Service::new(&store);
    let v = version(&row);
    for body in [&QUERY[..], &[33, 0, 137, 2, 0xab, 0xcd, 0xef][..]] {
        let reply = service
            .inspect_trusted(owner(1), v, context(v), body)
            .unwrap();
        assert_eq!(reply.version, v);
        assert_eq!(
            reply.reply,
            QuestTrigger33Reply::Progress {
                quest_id: 649,
                progress: 0
            }
        );
        assert_eq!(store.load(owner(1), id(1)).unwrap(), row);
    }

    let changed = store.set_native_slot_lock(v, 363, true).unwrap();
    assert_eq!(
        service.inspect_trusted(owner(1), v, context(v), &QUERY),
        Err(ErrorCode::Conflict)
    );
    let now = version(&changed);
    assert_eq!(
        service
            .inspect_trusted(owner(1), now, context(now), &QUERY)
            .unwrap()
            .reply,
        QuestTrigger33Reply::Progress {
            quest_id: 649,
            progress: 2
        }
    );
    assert_eq!(store.load(owner(1), id(1)).unwrap(), changed);
}

#[test]
fn independent_owner_version_route_and_acceptance_fail_closed() {
    let (store, row) = setup();
    let service = Collection33Service::new(&store);
    let v = version(&row);
    let c = context(v);
    assert_eq!(
        service.inspect_trusted(owner(2), v, c, &QUERY),
        Err(ErrorCode::CharacterUnavailable)
    );
    assert_eq!(
        service.inspect_trusted(
            owner(1),
            v,
            TrustedCollection33Context {
                current_player: false,
                ..c
            },
            &QUERY
        ),
        Err(ErrorCode::CharacterUnavailable)
    );
    for actual in [None, Some(650)] {
        assert_eq!(
            service.inspect_trusted(
                owner(1),
                v,
                TrustedCollection33Context {
                    ordinary_collection_quest: actual,
                    ..c
                },
                &QUERY
            ),
            Err(ErrorCode::Unavailable)
        );
    }
    // Even a trusted-looking declaration cannot extend the narrow C33 whitelist.
    assert_eq!(
        service.inspect_trusted(
            owner(1),
            v,
            TrustedCollection33Context {
                ordinary_collection_quest: Some(3209),
                ..c
            },
            &[33, 0, 137, 12, 0, 0],
        ),
        Err(ErrorCode::Unavailable)
    );
    for state in [
        NativeCollectionQuestState {
            accepted: &[],
            ..c.state
        },
        NativeCollectionQuestState {
            effective_completed: &[],
            ..c.state
        },
        NativeCollectionQuestState {
            effective_completed: &[674, 649],
            ..c.state
        },
    ] {
        assert_eq!(
            service.inspect_trusted(
                owner(1),
                v,
                TrustedCollection33Context { state, ..c },
                &QUERY
            ),
            Err(ErrorCode::EligibilityRequired)
        );
    }
    assert_eq!(
        service.inspect_trusted(owner(1), v, c, &QUERY[..5]),
        Err(ErrorCode::InvalidCommand)
    );
    assert_eq!(store.load(owner(1), id(1)).unwrap(), row);
}
