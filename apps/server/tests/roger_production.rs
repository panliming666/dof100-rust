use dof100_domain::{
    AccountId, Character, CharacterId, FatigueDay, FatigueState, Inventory, InventoryRules, ItemId,
    NativeBagState, NativeStack, NativeWearState, QuestCatalog, QuestDefinition, QuestId,
    QuestJournal, QuestProgress, QuestSignal, QuestStep, ROGER_MATERIAL_IDS,
    ROGER_MATERIAL_STACK_LIMIT,
};
use dof100_server::{
    CommittedRogerProduction, ErrorCode as E, RogerProductionContext, RogerProductionPhase,
    RogerProductionRequest, RogerProductionService,
};
use dof100_storage::{
    CharacterRepository, CharacterVersion, MemoryCharacterRepository, StoreError,
    VersionedCharacter,
};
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
fn stack(slot: u16, n: u32, quantity: u64) -> NativeStack {
    NativeStack {
        slot,
        item: item(n),
        quantity,
    }
}
fn rules() -> InventoryRules {
    InventoryRules::new(
        128,
        ROGER_MATERIAL_IDS
            .into_iter()
            .map(|n| (item(n), ROGER_MATERIAL_STACK_LIMIT)),
    )
    .unwrap()
}
// 仅供快照证明完成状态的合成目录，不定义原版3515任务步骤或奖励。
fn quests() -> QuestCatalog {
    QuestCatalog::new([QuestDefinition {
        id: QuestId::new(3515).unwrap(),
        prerequisites: vec![],
        steps: vec![QuestStep {
            signal: QuestSignal::NpcDialogue(nz(1)),
            materials: vec![],
            rewards: vec![],
            reward_gold: 0,
        }],
    }])
    .unwrap()
}
fn role(
    level: u8,
    gold: u64,
    stacks: Vec<NativeStack>,
    locks: Vec<u16>,
    progress: Option<QuestProgress>,
) -> Character {
    let mut counts = BTreeMap::<ItemId, u64>::new();
    for s in &stacks {
        *counts.entry(s.item).or_default() += s.quantity;
    }
    let mut row = Character::restore_with_inventory(
        id(1),
        owner(1),
        "合成生产".into(),
        level,
        gold,
        Inventory::from_counts(&rules(), counts).unwrap(),
    )
    .unwrap();
    row.initialize_native_bag(NativeBagState::restore(0, stacks, locks, [], nz(100)).unwrap())
        .unwrap();
    row.initialize_native_wear(NativeWearState::empty())
        .unwrap();
    row.initialize_fatigue(
        FatigueState::restore(156, 20, Some(FatigueDay::from_ordinal(1)), [nz(5)]).unwrap(),
    )
    .unwrap();
    let records = progress.map(|p| (QuestId::new(3515).unwrap(), p));
    let events = (progress == Some(QuestProgress::Completed)).then(|| nz(6));
    row.with_restored_quests(QuestJournal::restore(&quests(), records, events).unwrap())
}
fn ordinary(level: u8, progress: Option<QuestProgress>) -> Character {
    role(
        level,
        1000,
        vec![stack(121, 3030, 5), stack(122, 3134, 2)],
        vec![],
        progress,
    )
}
fn version(row: &VersionedCharacter) -> CharacterVersion {
    CharacterVersion {
        owner: row.state.owner(),
        id: row.state.id(),
        revision: row.revision,
    }
}
fn context(row: &VersionedCharacter) -> RogerProductionContext {
    RogerProductionContext {
        selected: Some(version(row)),
        current_player: true,
        phase: RogerProductionPhase::Town,
        dead: false,
        special_run: 0,
        special_party: 0,
        raid: false,
        town: 40,
        area: 0,
        job: Some(0),
    }
}
fn request() -> RogerProductionRequest {
    RogerProductionRequest {
        recipe: 5057,
        quantity: 2,
    }
}
fn read(s: &impl CharacterRepository) -> VersionedCharacter {
    s.load(owner(1), id(1)).unwrap()
}
fn run(
    s: &impl CharacterRepository,
    c: RogerProductionContext,
) -> Result<CommittedRogerProduction, E> {
    RogerProductionService::new(s, &rules()).produce_trusted(owner(1), c, request())
}

#[test]
fn both_roger_locations_commit_actual_deltas_and_preserve_other_state() {
    for (area, job) in [(0, 0), (3, 15)] {
        let store = MemoryCharacterRepository::default();
        let initial = store
            .create(ordinary(1, Some(QuestProgress::Active { next_step: 0 })))
            .unwrap();
        let out = run(
            &store,
            RogerProductionContext {
                area,
                job: Some(job),
                ..context(&initial)
            },
        )
        .unwrap();
        assert_eq!(out.recipe().id, 5057);
        assert_eq!(out.quantity(), 2);
        assert_eq!(out.gold_cost(), 100);
        assert_eq!(out.debits().len(), 1);
        assert_eq!((out.debits()[0].slot, out.debits()[0].quantity), (121, 2));
        assert_eq!(out.gained(), stack(122, 3134, 2));
        assert_eq!(out.resulting_stack(), stack(122, 3134, 4));
        let next = read(&store);
        assert_eq!(out.character(), &next);
        assert_eq!((next.revision, next.state.gold()), (1, 900));
        assert_eq!(next.state.inventory().quantity(item(3030)), 3);
        assert_eq!(next.state.quests(), initial.state.quests());
        assert_eq!(next.state.fatigue(), initial.state.fatigue());
        assert_eq!(next.state.native_wear(), initial.state.native_wear());
    }
}

#[test]
fn melvin_requires_real_level_and_completed_3515() {
    for (level, p, allowed) in [
        (62, Some(QuestProgress::Completed), false),
        (63, None, false),
        (63, Some(QuestProgress::Active { next_step: 0 }), false),
        (63, Some(QuestProgress::Completed), true),
        (100, None, false),
        (100, Some(QuestProgress::Completed), true),
    ] {
        let store = MemoryCharacterRepository::default();
        let initial = store.create(ordinary(level, p)).unwrap();
        let result = run(
            &store,
            RogerProductionContext {
                town: 6,
                area: 0,
                ..context(&initial)
            },
        );
        if allowed {
            assert_eq!(result.unwrap().character(), &read(&store));
        } else {
            assert_eq!(result, Err(E::EligibilityRequired));
            assert_eq!(read(&store), initial);
        }
    }
}

#[test]
fn wrong_context_or_unknown_job_never_writes() {
    let store = MemoryCharacterRepository::default();
    let row = store
        .create(ordinary(100, Some(QuestProgress::Completed)))
        .unwrap();
    let c = context(&row);
    for bad in [
        RogerProductionContext {
            phase: RogerProductionPhase::Other,
            ..c
        },
        RogerProductionContext { dead: true, ..c },
        RogerProductionContext {
            special_run: 1,
            ..c
        },
        RogerProductionContext {
            special_party: 1,
            ..c
        },
        RogerProductionContext { raid: true, ..c },
        RogerProductionContext { job: None, ..c },
        RogerProductionContext { job: Some(-1), ..c },
        RogerProductionContext { job: Some(16), ..c },
        RogerProductionContext {
            town: 40,
            area: 1,
            ..c
        },
        RogerProductionContext {
            town: 6,
            area: 1,
            ..c
        },
        RogerProductionContext {
            town: 6,
            area: 3,
            ..c
        },
        RogerProductionContext {
            town: 38,
            area: 1,
            ..c
        },
    ] {
        assert_eq!(run(&store, bad), Err(E::EligibilityRequired));
    }
    for bad in [
        RogerProductionContext {
            selected: None,
            ..c
        },
        RogerProductionContext {
            current_player: false,
            ..c
        },
        RogerProductionContext {
            selected: Some(CharacterVersion {
                owner: owner(2),
                ..version(&row)
            }),
            ..c
        },
        RogerProductionContext {
            selected: Some(CharacterVersion {
                id: id(2),
                ..version(&row)
            }),
            ..c
        },
    ] {
        assert_eq!(run(&store, bad), Err(E::CharacterUnavailable));
    }
    assert_eq!(
        RogerProductionService::new(&store, &rules()).produce_trusted(owner(2), c, request()),
        Err(E::CharacterUnavailable)
    );
    assert_eq!(read(&store), row);
}

#[test]
fn planner_errors_rollback_all_assets() {
    let fixtures = [
        (
            role(1, 99, vec![stack(121, 3030, 2)], vec![], None),
            E::InsufficientGold,
        ),
        (
            role(1, 1000, vec![stack(121, 3030, 2)], vec![121], None),
            E::InsufficientItems,
        ),
        (
            role(1, 1000, vec![stack(121, 3030, 1)], vec![], None),
            E::InsufficientItems,
        ),
        (
            role(
                1,
                1000,
                (121..=152).map(|s| stack(s, 3030, 3)).collect(),
                vec![],
                None,
            ),
            E::CapacityExceeded,
        ),
    ];
    for (state, error) in fixtures {
        let store = MemoryCharacterRepository::default();
        let row = store.create(state).unwrap();
        assert_eq!(run(&store, context(&row)), Err(error));
        assert_eq!(read(&store), row);
    }
    let store = MemoryCharacterRepository::default();
    let legacy = store
        .create(Character::new(id(1), owner(1), "旧角色".into()).unwrap())
        .unwrap();
    // 无钱会先被原版计划拒绝；给足金币后，缺失原生槽仍不可合成。
    let mut rich = legacy.state.clone();
    rich.credit_gold(1000).unwrap();
    let rich = store.save(legacy.revision, rich).unwrap();
    assert_eq!(run(&store, context(&rich)), Err(E::Unavailable));
    assert_eq!(read(&store), rich);
    for req in [
        RogerProductionRequest {
            recipe: 5056,
            quantity: 1,
        },
        RogerProductionRequest {
            recipe: 5057,
            quantity: 0,
        },
    ] {
        assert_eq!(
            RogerProductionService::new(&store, &rules()).produce_trusted(
                owner(1),
                context(&rich),
                req
            ),
            Err(E::InvalidCommand)
        );
    }
}

#[test]
fn simultaneous_same_revision_only_one_cas_and_fresh_repeat_charges_again() {
    let store = Arc::new(MemoryCharacterRepository::default());
    let initial = store.create(ordinary(1, None)).unwrap();
    let gate = Arc::new(Barrier::new(3));
    let workers: Vec<_> = (0..2)
        .map(|_| {
            let s = Arc::clone(&store);
            let g = Arc::clone(&gate);
            let c = context(&initial);
            thread::spawn(move || {
                g.wait();
                run(&*s, c)
            })
        })
        .collect();
    gate.wait();
    let outcomes: Vec<_> = workers.into_iter().map(|h| h.join().unwrap()).collect();
    assert_eq!(outcomes.iter().filter(|r| r.is_ok()).count(), 1);
    assert_eq!(
        outcomes.iter().filter(|r| **r == Err(E::Conflict)).count(),
        1
    );
    let next = read(&*store);
    assert_eq!(run(&*store, context(&initial)), Err(E::Conflict));
    let repeated = run(&*store, context(&next)).unwrap();
    assert_eq!(
        (
            repeated.character().revision,
            repeated.character().state.gold()
        ),
        (2, 800)
    );
    assert_eq!(repeated.resulting_stack().quantity, 6);
    assert_eq!(read(&*store), *repeated.character());
}

// 仓储异常契约探针：不实现真实网络或数据库；记录调用次数和是否误重试。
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
            3 => {
                self.inner.save(expected, state)?;
                Err(StoreError::CommitOutcomeUnknown)
            }
            _ => self.inner.save(expected, state),
        }
    }
}
#[test]
fn unknown_or_forged_save_result_never_returns_receipt_or_retries() {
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
        let initial = store.create(ordinary(1, None)).unwrap();
        assert_eq!(run(&store, context(&initial)), Err(error));
        assert_eq!(
            (
                store.loads.load(Ordering::SeqCst),
                store.saves.load(Ordering::SeqCst)
            ),
            (1, 1)
        );
        let actual = read(&store.inner);
        if kind == 3 {
            assert_eq!((actual.revision, actual.state.gold()), (1, 900));
        } else {
            assert_eq!(actual, initial);
        }
    }
}

#[cfg(unix)]
#[test]
fn file_reopen_real_committed_melvin_and_failed_write() {
    use dof100_storage::{SnapshotCodec, SnapshotFileRepository};
    use std::{
        fs,
        time::{SystemTime, UNIX_EPOCH},
    };
    let path = std::env::temp_dir().join(format!(
        "dof100-rog-app-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir(&path).unwrap();
    let rules = rules();
    let quests = quests();
    let codec = || SnapshotCodec::new(nz(1), &rules, &quests);
    let store = SnapshotFileRepository::create(&path, codec()).unwrap();
    let initial = store
        .create(ordinary(63, Some(QuestProgress::Completed)))
        .unwrap();
    let c = RogerProductionContext {
        town: 6,
        ..context(&initial)
    };
    fs::write(path.join("characters.pending"), b"fixture").unwrap();
    assert_eq!(run(&store, c), Err(E::Unavailable));
    assert_eq!(read(&store), initial);
    fs::remove_file(path.join("characters.pending")).unwrap();
    let saved = run(&store, c).unwrap().character().clone();
    drop(store);
    let reopened = SnapshotFileRepository::open(&path, codec()).unwrap();
    assert_eq!(read(&reopened), saved);
    assert_eq!(run(&reopened, c), Err(E::Conflict));
    drop(reopened);
    fs::remove_dir_all(path).unwrap();
}
