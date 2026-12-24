use dof100_domain::{
    AccountId, Character, CharacterId,
    battle_pass::{BattlePassError, MissionCategory},
};
use dof100_server::{BattlePassService, TrustedBattlePassContext};
use dof100_storage::{
    AccountBattlePassRepository, BattlePassOperation as Op, BattlePassReceipt, BattlePassRequest,
    BattlePassTransactionError as E, BattlePassVersion, CharacterRepository, CharacterVersion,
    MemoryCharacterRepository, StoreError, VersionedBattlePass, VersionedCharacter,
};
use std::sync::{
    Barrier,
    atomic::{AtomicUsize, Ordering},
};

const VISIT: Op = Op::ShopVisit {
    mission_id: 2,
    visit_count: i32::MAX,
    reserved: 0,
};
const CLAIM: Op = Op::ClaimXp {
    category: MissionCategory::Daily,
    mission_id: 2,
    index: 1,
};

fn role(store: &MemoryCharacterRepository, id: u64, owner: u64) -> CharacterVersion {
    let owner = AccountId::new(owner).unwrap();
    let id = CharacterId::new(id).unwrap();
    let mut state = Character::new(id, owner, format!("role{}", id.get())).unwrap();
    state.credit_gold(12345).unwrap();
    store.create(state).unwrap();
    CharacterVersion {
        owner,
        id,
        revision: 0,
    }
}

fn context(role: CharacterVersion, revision: u64, day: i64) -> TrustedBattlePassContext {
    TrustedBattlePassContext {
        selected: Some(role),
        current_player: true,
        town: true,
        activity_2520_open: true,
        unix_seconds: day * 86400 - 7200,
        pass: BattlePassVersion {
            owner: role.owner,
            revision,
        },
    }
}

#[test]
fn same_account_progress_survives_role_switch_and_legal_replay_does_not_write() {
    let store = MemoryCharacterRepository::default();
    let a = role(&store, 1, 1);
    let b = role(&store, 2, 1);
    let original_a = store.load(a.owner, a.id).unwrap();
    let original_b = store.load(b.owner, b.id).unwrap();
    store.provision_empty_battle_pass(a).unwrap();
    let service = BattlePassService::new(&store);
    let visited = service
        .apply_trusted(a.owner, context(a, 0, 7000), VISIT)
        .unwrap();
    assert!(visited.receipt().changed);
    assert_eq!(visited.receipt().character.revision, 1);
    assert_eq!(visited.receipt().character.state, original_a.state);
    assert_eq!(visited.receipt().pass.revision, 1);
    let again = service
        .apply_trusted(b.owner, context(b, 1, 7000), VISIT)
        .unwrap();
    assert!(!again.receipt().changed);
    assert_eq!(again.receipt().character, original_b);
    assert_eq!(again.receipt().pass, visited.receipt().pass);
    let claim = service
        .apply_trusted(b.owner, context(b, 1, 7000), CLAIM)
        .unwrap();
    assert_eq!(claim.receipt().claim.unwrap().gained, 200);
    assert_eq!(claim.receipt().pass.revision, 2);
    assert_eq!(claim.receipt().character.revision, 1);
    assert_eq!(claim.receipt().character.state, original_b.state);
    let next_a = CharacterVersion { revision: 1, ..a };
    assert_eq!(
        service.apply_trusted(a.owner, context(next_a, 2, 7000), CLAIM),
        Err(E::Domain(BattlePassError::AlreadyClaimed))
    );
    assert_eq!(
        service.apply_trusted(a.owner, context(a, 2, 7000), Op::Refresh),
        Err(E::Store(StoreError::RevisionConflict))
    );
    assert_eq!(
        store.load_battle_pass(a.owner).unwrap(),
        claim.receipt().pass
    );
}

#[test]
fn actual_two_role_race_one_commit_then_future_day_and_week_are_exact() {
    let store = MemoryCharacterRepository::default();
    let a = role(&store, 1, 1);
    let b = role(&store, 2, 1);
    store.provision_empty_battle_pass(a).unwrap();
    let barrier = Barrier::new(2);
    let results = std::thread::scope(|scope| {
        let one = scope.spawn(|| {
            barrier.wait();
            BattlePassService::new(&store).apply_trusted(a.owner, context(a, 0, 7000), VISIT)
        });
        let two = scope.spawn(|| {
            barrier.wait();
            BattlePassService::new(&store).apply_trusted(b.owner, context(b, 0, 7000), VISIT)
        });
        [one.join().unwrap(), two.join().unwrap()]
    });
    assert_eq!(results.iter().filter(|r| r.is_ok()).count(), 1);
    assert_eq!(
        results
            .iter()
            .filter(|r| **r == Err(E::Store(StoreError::RevisionConflict)))
            .count(),
        1
    );
    let version = CharacterVersion {
        revision: store.load(a.owner, a.id).unwrap().revision,
        ..a
    };
    let service = BattlePassService::new(&store);
    let day = service
        .apply_trusted(a.owner, context(version, 1, 7001), Op::Refresh)
        .unwrap();
    assert_eq!(day.receipt().pass.state.day(), Some(7001));
    assert_eq!(day.receipt().pass.state.week(), Some(7000));
    let next = CharacterVersion {
        revision: day.receipt().character.revision,
        ..a
    };
    let weekly = service
        .apply_trusted(a.owner, context(next, 2, 7007), Op::Refresh)
        .unwrap();
    assert_eq!(weekly.receipt().pass.state.week(), Some(7007));
    let latest = CharacterVersion {
        revision: weekly.receipt().character.revision,
        ..a
    };
    assert_eq!(
        service.apply_trusted(a.owner, context(latest, 3, 7006), VISIT),
        Err(BattlePassError::FuturePeriod.into())
    );
    assert_eq!(
        store.load_battle_pass(a.owner).unwrap(),
        weekly.receipt().pass
    );
    assert_eq!(
        store.load(a.owner, a.id).unwrap(),
        weekly.receipt().character
    );
}

#[test]
fn wrong_owner_disabled_activity_unready_claim_and_wrong_account_revision_keep_state() {
    let store = MemoryCharacterRepository::default();
    let a = role(&store, 1, 1);
    let b = role(&store, 2, 2);
    let initial = store.provision_empty_battle_pass(a).unwrap();
    let unrelated = store.provision_empty_battle_pass(b).unwrap();
    let before = store.load(a.owner, a.id).unwrap();
    let service = BattlePassService::new(&store);
    let mut ctx = context(a, 0, 7000);
    assert_eq!(
        service.apply_trusted(b.owner, ctx, VISIT),
        Err(StoreError::NotFound.into())
    );
    assert_eq!(
        service.apply_trusted(a.owner, ctx, CLAIM),
        Err(BattlePassError::Incomplete.into())
    );
    ctx.activity_2520_open = false;
    assert_eq!(
        service.apply_trusted(a.owner, ctx, VISIT),
        Err(BattlePassError::Inactive.into())
    );
    ctx.activity_2520_open = true;
    ctx.town = false;
    assert_eq!(
        service.apply_trusted(a.owner, ctx, VISIT),
        Err(BattlePassError::Inactive.into())
    );
    ctx.town = true;
    ctx.pass.revision = 1;
    assert_eq!(
        service.apply_trusted(a.owner, ctx, VISIT),
        Err(StoreError::RevisionConflict.into())
    );
    assert_eq!(store.load(a.owner, a.id).unwrap(), before);
    assert_eq!(store.load_battle_pass(a.owner).unwrap(), initial);
    assert_eq!(store.load_battle_pass(b.owner).unwrap(), unrelated);
}

struct Uncertain {
    calls: AtomicUsize,
}
impl CharacterRepository for Uncertain {
    fn create(&self, _: Character) -> Result<VersionedCharacter, StoreError> {
        panic!("not called")
    }
    fn load(&self, _: AccountId, _: CharacterId) -> Result<VersionedCharacter, StoreError> {
        panic!("not called")
    }
    fn save(&self, _: u64, _: Character) -> Result<VersionedCharacter, StoreError> {
        panic!("not called")
    }
}
impl AccountBattlePassRepository for Uncertain {
    fn load_battle_pass(&self, _: AccountId) -> Result<VersionedBattlePass, StoreError> {
        panic!("not called")
    }
    fn apply_battle_pass(&self, _: BattlePassRequest) -> Result<BattlePassReceipt, E> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        Err(StoreError::CommitOutcomeUnknown.into())
    }
}

#[test]
fn no_io_on_invalid_context_and_uncertain_commit_is_not_retried() {
    let store = Uncertain {
        calls: AtomicUsize::new(0),
    };
    let version = CharacterVersion {
        owner: AccountId::new(1).unwrap(),
        id: CharacterId::new(1).unwrap(),
        revision: 0,
    };
    let mut ctx = context(version, 0, 7000);
    let service = BattlePassService::new(&store);
    ctx.current_player = false;
    assert_eq!(
        service.apply_trusted(version.owner, ctx, VISIT),
        Err(StoreError::NotFound.into())
    );
    assert_eq!(store.calls.load(Ordering::SeqCst), 0);
    ctx.current_player = true;
    assert_eq!(
        service.apply_trusted(version.owner, ctx, VISIT),
        Err(StoreError::CommitOutcomeUnknown.into())
    );
    assert_eq!(store.calls.load(Ordering::SeqCst), 1);
}
