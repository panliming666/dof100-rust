use dof100_domain::{
    AccountId, COLORLESS_SLOT, Character, CharacterId, ExpectedNativeSlot, Inventory,
    InventoryRules, ItemId, NativeBagState, NativeStack, NativeWearState, SeriaOffer, SeriaRoom,
    TITLE_ITEM,
};
use dof100_server::{
    CommittedSeria21, ErrorCode as E, Seria21Context, Seria21Phase, Seria21ProjectionError as P,
    Seria21Service, TrustedSeria21Projection,
};
use dof100_storage::{
    CharacterRepository, CharacterVersion, MemoryCharacterRepository, StoreError,
    VersionedCharacter,
};
use dof100_wire::{Seria21Reply, Seria21Request, WireError};
use std::{
    collections::BTreeMap,
    num::NonZeroU64,
    sync::{
        Arc, Barrier,
        atomic::{AtomicUsize, Ordering},
    },
    thread,
};
fn owner(n: u64) -> AccountId {
    AccountId::new(n).unwrap()
}
fn id(n: u64) -> CharacterId {
    CharacterId::new(n).unwrap()
}
fn nz(n: u64) -> NonZeroU64 {
    NonZeroU64::new(n).unwrap()
}
fn item(n: u32) -> ItemId {
    ItemId::new(u64::from(n)).unwrap()
}
fn rules() -> InventoryRules {
    InventoryRules::new(
        128,
        SeriaOffer::ITEMS
            .into_iter()
            .map(|i| (item(i), SeriaOffer::lookup(i).unwrap().stack_limit))
            .chain([(item(3037), i32::MAX as u64)]),
    )
    .unwrap()
}
fn stack(slot: u16, template: u32, quantity: u64) -> NativeStack {
    NativeStack {
        slot,
        item: item(template),
        quantity,
    }
}
fn role(n: u64, who: u64, gold: u64, rows: Vec<NativeStack>, locks: Vec<u16>) -> Character {
    let mut counts = BTreeMap::<ItemId, u64>::new();
    for row in &rows {
        *counts.entry(row.item).or_default() += row.quantity;
    }
    let mut c = Character::restore_with_inventory(
        id(n),
        owner(who),
        format!("合成{n}"),
        1,
        gold,
        Inventory::from_counts(&rules(), counts).unwrap(),
    )
    .unwrap();
    c.initialize_native_bag(NativeBagState::restore(0, rows, locks, [], nz(100)).unwrap())
        .unwrap();
    c.initialize_native_wear(NativeWearState::empty()).unwrap();
    c
}
fn version(r: &VersionedCharacter) -> CharacterVersion {
    CharacterVersion {
        owner: r.state.owner(),
        id: r.state.id(),
        revision: r.revision,
    }
}
fn ctx(r: &VersionedCharacter) -> Seria21Context {
    Seria21Context {
        selected: Some(version(r)),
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
    }
}
fn read<R: CharacterRepository>(s: &R, r: &VersionedCharacter) -> VersionedCharacter {
    s.load(r.state.owner(), r.state.id()).unwrap()
}
fn buy<R: CharacterRepository>(
    s: &R,
    r: &VersionedCharacter,
    n: u32,
    quantity: u32,
) -> Result<CommittedSeria21, E> {
    Seria21Service::new(s, &rules()).buy_trusted(
        r.state.owner(),
        ctx(r),
        Seria21Request { item: n, quantity },
    )
}
fn projection(r: &CommittedSeria21) -> TrustedSeria21Projection {
    let c = r.character();
    let slot = r.plan().gained.slot;
    TrustedSeria21Projection {
        version: version(c),
        position: ExpectedNativeSlot {
            slot,
            identity: c.state.native_bag().unwrap().slot_identity(slot),
        },
        cera: 123,
        opaque: [0xA5; 143], // 显式合成可信属性，不是游戏模板默认值。
    }
}
#[test]
fn actual_committed_gold_purchase_reports_after_merge_total_not_delta() {
    let store = MemoryCharacterRepository::default();
    let before = store
        .create(role(1, 1, 1000, vec![stack(65, 1106, 7)], vec![]))
        .unwrap();
    let receipt = buy(&store, &before, 1106, 2).unwrap();
    assert_eq!(receipt.plan().purchased, 2);
    assert_eq!(receipt.plan().gold_spent, 200);
    assert_eq!(receipt.plan().gained, stack(65, 1106, 9));
    assert_eq!(
        (
            receipt.character().state.gold(),
            receipt.character().revision
        ),
        (800, 1)
    );
    assert_eq!(read(&store, &before), *receipt.character());
    assert_eq!(
        receipt.character().state.native_wear(),
        before.state.native_wear()
    );
    let p = projection(&receipt);
    let reply = receipt.plan_reply(Some(&p)).unwrap();
    let Seria21Reply::Accepted(ref accepted) = reply else {
        panic!("success shape")
    };
    assert_eq!((accepted.gold(), accepted.cera()), (800, 123));
    assert_eq!(
        (
            accepted.reward().slot,
            accepted.reward().template,
            accepted.reward().quantity
        ),
        (65, 1106, 9)
    );
    assert_eq!(accepted.reward().attributes, p.opaque);
    assert_eq!(Seria21Reply::decode(&reply.encode()).unwrap(), reply);
}
#[test]
fn actual_cube_title_and_material_produce_known_native_slots() {
    let store = MemoryCharacterRepository::default();
    let start = store
        .create(role(
            1,
            1,
            1000,
            vec![stack(COLORLESS_SLOT, 3037, 20), stack(363, 3033, 2)],
            vec![],
        ))
        .unwrap();
    let cube = buy(&store, &start, 3033, 3).unwrap();
    assert_eq!(
        (cube.plan().colorless_spent, cube.character().state.gold()),
        (15, 1000)
    );
    assert_eq!(cube.plan().gained, stack(363, 3033, 5));
    assert_eq!(cube.character().state.inventory().quantity(item(3037)), 5);
    assert!(cube.plan_reply(Some(&projection(&cube))).is_ok());
    let title = buy(&store, cube.character(), TITLE_ITEM, 1).unwrap();
    assert_eq!(title.plan().gained, stack(9, TITLE_ITEM, 1));
    assert_eq!(
        title
            .character()
            .state
            .native_bag()
            .unwrap()
            .equipment_instances()
            .count(),
        1
    );
    assert_eq!(title.character().state.gold(), 999);
    assert!(title.plan_reply(Some(&projection(&title))).is_ok());
    let material = buy(&store, title.character(), 2680313, 2).unwrap();
    assert_eq!(material.plan().gained, stack(121, 2680313, 2));
    assert_eq!(material.character().state.gold(), 799);
    assert_eq!(read(&store, &start), *material.character());
}
#[test]
fn unknown_wrong_context_or_version_never_mutates() {
    let store = MemoryCharacterRepository::default();
    let start = store.create(role(1, 1, 1000, vec![], vec![])).unwrap();
    let rule_set = rules();
    let svc = Seria21Service::new(&store, &rule_set);
    let req = Seria21Request {
        item: 1106,
        quantity: 1,
    };
    let c = ctx(&start);
    for bad in [
        Seria21Context {
            phase: Seria21Phase::Unknown,
            ..c
        },
        Seria21Context {
            phase: Seria21Phase::Other,
            ..c
        },
        Seria21Context {
            room: SeriaRoom { npc: 3, ..c.room },
            ..c
        },
        Seria21Context {
            room: SeriaRoom { shop: 16, ..c.room },
            ..c
        },
        Seria21Context {
            room: SeriaRoom { area: 0, ..c.room },
            ..c
        },
        Seria21Context {
            room: SeriaRoom { town: 40, ..c.room },
            ..c
        },
        Seria21Context {
            room: SeriaRoom {
                special_run: 1,
                ..c.room
            },
            ..c
        },
        Seria21Context {
            room: SeriaRoom {
                special_party: 1,
                ..c.room
            },
            ..c
        },
        Seria21Context {
            room: SeriaRoom {
                raid_channel: true,
                ..c.room
            },
            ..c
        },
    ] {
        assert_eq!(
            svc.buy_trusted(owner(1), bad, req),
            Err(E::EligibilityRequired)
        );
    }
    for bad in [
        Seria21Context {
            selected: None,
            ..c
        },
        Seria21Context {
            current_player: false,
            ..c
        },
        Seria21Context {
            selected: Some(CharacterVersion {
                owner: owner(2),
                ..version(&start)
            }),
            ..c
        },
        Seria21Context {
            selected: Some(CharacterVersion {
                id: id(2),
                ..version(&start)
            }),
            ..c
        },
    ] {
        assert_eq!(
            svc.buy_trusted(owner(1), bad, req),
            Err(E::CharacterUnavailable)
        );
    }
    assert_eq!(
        svc.buy_trusted(owner(2), c, req),
        Err(E::CharacterUnavailable)
    );
    let stale = Seria21Context {
        selected: Some(CharacterVersion {
            revision: 1,
            ..version(&start)
        }),
        ..c
    };
    assert_eq!(svc.buy_trusted(owner(1), stale, req), Err(E::Conflict));
    assert_eq!(read(&store, &start), start);
}
#[test]
fn insufficient_locked_full_unknown_assets_leave_exact_state() {
    let cases = [
        (role(1, 1, 99, vec![], vec![]), 1106, 1, E::InsufficientGold),
        (
            role(1, 1, 1000, vec![stack(COLORLESS_SLOT, 3037, 4)], vec![]),
            3033,
            1,
            E::InsufficientItems,
        ),
        (
            role(1, 1, 1000, vec![stack(COLORLESS_SLOT, 3037, 20)], vec![363]),
            3033,
            1,
            E::ItemLocked,
        ),
        (
            role(
                1,
                1,
                1000,
                vec![stack(COLORLESS_SLOT, 3037, 20)],
                vec![COLORLESS_SLOT],
            ),
            3033,
            1,
            E::ItemLocked,
        ),
        (
            role(
                1,
                1,
                1000,
                (121..=152).map(|s| stack(s, 2680313, 1000)).collect(),
                vec![],
            ),
            2680313,
            1,
            E::CapacityExceeded,
        ),
        (
            role(1, 1, 1000, vec![], vec![]),
            TITLE_ITEM,
            2,
            E::InvalidCommand,
        ),
        (
            role(1, 1, 1000, vec![], vec![]),
            490711078,
            1,
            E::InvalidCommand,
        ),
        (
            role(1, 1, i32::MAX as u64 + 1, vec![], vec![]),
            1106,
            1,
            E::Overflow,
        ),
    ];
    for (state, n, qty, error) in cases {
        let store = MemoryCharacterRepository::default();
        let before = store.create(state).unwrap();
        assert_eq!(buy(&store, &before, n, qty), Err(error));
        assert_eq!(read(&store, &before), before);
    }
    let store = MemoryCharacterRepository::default();
    let before = store
        .create(Character::restore(id(1), owner(1), "旧角色".into(), 1, 1000).unwrap())
        .unwrap();
    assert_eq!(buy(&store, &before, 1106, 1), Err(E::Unavailable));
    assert_eq!(read(&store, &before), before);
}
#[test]
fn same_revision_concurrency_single_success_and_fresh_repeat() {
    let store = Arc::new(MemoryCharacterRepository::default());
    let initial = store.create(role(1, 1, 1000, vec![], vec![])).unwrap();
    let barrier = Arc::new(Barrier::new(3));
    let workers: Vec<_> = (0..2)
        .map(|_| {
            let s = Arc::clone(&store);
            let b = Arc::clone(&barrier);
            let r = initial.clone();
            thread::spawn(move || {
                b.wait();
                buy(&*s, &r, 1106, 1)
            })
        })
        .collect();
    barrier.wait();
    let outcomes: Vec<_> = workers.into_iter().map(|h| h.join().unwrap()).collect();
    assert_eq!(outcomes.iter().filter(|r| r.is_ok()).count(), 1);
    assert_eq!(
        outcomes.iter().filter(|r| **r == Err(E::Conflict)).count(),
        1
    );
    let next = read(&*store, &initial);
    assert_eq!(buy(&*store, &initial, 1106, 1), Err(E::Conflict));
    let repeat = buy(&*store, &next, 1106, 1).unwrap();
    assert_eq!(
        (
            repeat.character().revision,
            repeat.character().state.gold(),
            repeat.plan().gained.quantity
        ),
        (2, 800, 2)
    );
}
#[test]
fn projection_must_match_full_actual_version_slot_and_cera_range() {
    let store = MemoryCharacterRepository::default();
    let before = store
        .create(role(
            1,
            1,
            1000,
            vec![stack(65, 1106, 7), stack(66, 1107, 1)],
            vec![],
        ))
        .unwrap();
    let receipt = buy(&store, &before, 1106, 2).unwrap();
    let p = projection(&receipt);
    assert_eq!(receipt.plan_reply(None), Err(P::MissingProjection));
    for version in [
        CharacterVersion {
            owner: owner(2),
            ..p.version
        },
        CharacterVersion {
            id: id(2),
            ..p.version
        },
        CharacterVersion {
            revision: 0,
            ..p.version
        },
        CharacterVersion {
            revision: 2,
            ..p.version
        },
    ] {
        assert_eq!(
            receipt.plan_reply(Some(&TrustedSeria21Projection {
                version,
                ..p.clone()
            })),
            Err(P::VersionMismatch)
        );
    }
    let wrong = receipt
        .character()
        .state
        .native_bag()
        .unwrap()
        .slot_identity(66);
    let old = before.state.native_bag().unwrap().slot_identity(65);
    for position in [
        ExpectedNativeSlot {
            slot: 66,
            ..p.position
        },
        ExpectedNativeSlot {
            slot: 65,
            identity: None,
        },
        ExpectedNativeSlot {
            slot: 65,
            identity: wrong,
        },
        ExpectedNativeSlot {
            slot: 65,
            identity: old,
        },
    ] {
        assert_eq!(
            receipt.plan_reply(Some(&TrustedSeria21Projection {
                position,
                ..p.clone()
            })),
            Err(P::IdentityMismatch)
        );
    }
    assert_eq!(
        receipt.plan_reply(Some(&TrustedSeria21Projection {
            cera: i32::MAX as u32 + 1,
            ..p
        })),
        Err(P::Wire(WireError::InvalidBodyValue))
    );
}
struct Probe {
    inner: MemoryCharacterRepository,
    loads: AtomicUsize,
    saves: AtomicUsize,
    kind: u8,
}
impl CharacterRepository for Probe {
    fn create(&self, state: Character) -> Result<VersionedCharacter, StoreError> {
        self.inner.create(state)
    }
    fn load(&self, owner: AccountId, id: CharacterId) -> Result<VersionedCharacter, StoreError> {
        self.loads.fetch_add(1, Ordering::SeqCst);
        self.inner.load(owner, id)
    }
    fn save(&self, expected: u64, state: Character) -> Result<VersionedCharacter, StoreError> {
        self.saves.fetch_add(1, Ordering::SeqCst);
        match self.kind {
            0 => Err(StoreError::Unavailable),
            1 => Err(StoreError::CommitOutcomeUnknown),
            2 => Ok(self.inner.load(state.owner(), state.id()).unwrap()),
            _ => {
                self.inner.save(expected, state)?;
                Err(StoreError::CommitOutcomeUnknown)
            }
        }
    }
}
#[test]
fn unknown_or_invalid_save_return_never_returns_receipt_or_retries() {
    for (kind, error) in [
        (0, E::Unavailable),
        (1, E::CommitOutcomeUnknown),
        (2, E::CommitOutcomeUnknown),
        (3, E::CommitOutcomeUnknown),
    ] {
        let store = Probe {
            inner: MemoryCharacterRepository::default(),
            loads: AtomicUsize::new(0),
            saves: AtomicUsize::new(0),
            kind,
        };
        let before = store.create(role(1, 1, 1000, vec![], vec![])).unwrap();
        assert_eq!(buy(&store, &before, 1106, 1), Err(error));
        assert_eq!(
            (
                store.loads.load(Ordering::SeqCst),
                store.saves.load(Ordering::SeqCst)
            ),
            (1, 1)
        );
        let actual = read(&store.inner, &before);
        if kind == 3 {
            assert_eq!((actual.revision, actual.state.gold()), (1, 900));
        } else {
            assert_eq!(actual, before);
        }
    }
}
#[cfg(unix)]
#[test]
fn true_file_commit_reopen_and_write_failure_preserve_assets() {
    use dof100_domain::QuestCatalog;
    use dof100_storage::{SnapshotCodec, SnapshotFileRepository};
    use std::{
        fs,
        time::{SystemTime, UNIX_EPOCH},
    };
    let path = std::env::temp_dir().join(format!(
        "dof100-seria21-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir(&path).unwrap();
    let rules = rules();
    let quests = QuestCatalog::new([]).unwrap();
    let codec = || SnapshotCodec::new(nz(1), &rules, &quests);
    let store = SnapshotFileRepository::create(&path, codec()).unwrap();
    let before = store.create(role(1, 1, 1000, vec![], vec![])).unwrap();
    fs::write(path.join("characters.pending"), b"fixture").unwrap();
    assert_eq!(buy(&store, &before, 1106, 2), Err(E::Unavailable));
    assert_eq!(read(&store, &before), before);
    fs::remove_file(path.join("characters.pending")).unwrap();
    let saved = buy(&store, &before, 1106, 2).unwrap().character().clone();
    drop(store);
    let reopen = SnapshotFileRepository::open(&path, codec()).unwrap();
    assert_eq!(read(&reopen, &before), saved);
    assert_eq!(buy(&reopen, &before, 1106, 2), Err(E::Conflict));
    drop(reopen);
    fs::remove_dir_all(path).unwrap();
}
