use dof100_domain::{AccountId, Character, CharacterId, NativeBagState, NativeWearState};
use dof100_server::{AccountCargoContext, AccountCargoPhase, AccountCargoService, ErrorCode};
use dof100_storage::{
    AccountCargoOpenRequest, AccountCargoReceipt, AccountCargoRepository,
    AccountCargoTransactionError, AccountCargoVersion, CharacterRepository, CharacterVersion,
    MemoryCharacterRepository, StoreError, VersionedAccountCargo, VersionedCharacter,
};
use std::sync::atomic::{AtomicUsize, Ordering};

fn owner(n: u64) -> AccountId {
    AccountId::new(n).unwrap()
}
fn id(n: u64) -> CharacterId {
    CharacterId::new(n).unwrap()
}
fn role(n: u64, who: u64, level: u8, gold: u64) -> Character {
    Character::restore(id(n), owner(who), format!("合成{n}"), level, gold).unwrap()
}
fn key(row: &VersionedCharacter) -> CharacterVersion {
    CharacterVersion {
        owner: row.state.owner(),
        id: row.state.id(),
        revision: row.revision,
    }
}
fn cargo_key(row: VersionedAccountCargo) -> AccountCargoVersion {
    AccountCargoVersion {
        owner: row.state.owner(),
        revision: row.revision,
    }
}
fn town(row: &VersionedCharacter) -> AccountCargoContext {
    AccountCargoContext {
        selected: Some(key(row)),
        phase: AccountCargoPhase::Town,
    }
}
fn request(row: &VersionedCharacter, header: VersionedAccountCargo) -> AccountCargoOpenRequest {
    AccountCargoOpenRequest {
        character: key(row),
        cargo: cargo_key(header),
    }
}
fn load(store: &impl CharacterRepository, row: &VersionedCharacter) -> VersionedCharacter {
    store.load(row.state.owner(), row.state.id()).unwrap()
}

#[test]
fn real_memory_open_returns_only_actual_committed_receipt_and_header() {
    let store = MemoryCharacterRepository::default();
    let header = store.initialize_uncreated_account_cargo(owner(1)).unwrap();
    let other_header = store.initialize_uncreated_account_cargo(owner(2)).unwrap();
    let mut original = role(10, 1, 60, 100000);
    original
        .initialize_native_bag(NativeBagState::empty())
        .unwrap();
    original
        .initialize_native_wear(NativeWearState::empty())
        .unwrap();
    let original = store.create(original).unwrap();
    let other_role = store.create(role(11, 1, 60, 130000)).unwrap();
    let service = AccountCargoService::new(&store);
    let before = service
        .read_header_trusted(owner(1), town(&original))
        .unwrap();
    assert_eq!(before.character, key(&original));
    assert_eq!(
        (before.header.version, before.header.capacity),
        (cargo_key(header), 0)
    );
    let outcome = service
        .open_trusted(owner(1), town(&original), request(&original, header))
        .unwrap();
    let receipt = outcome.receipt();
    assert_eq!(
        (receipt.character.state.gold(), receipt.character.revision),
        (0, 1)
    );
    assert_eq!(
        (receipt.cargo.state.capacity(), receipt.cargo.revision),
        (1, 1)
    );
    assert_eq!(
        outcome.header_projection().version,
        cargo_key(receipt.cargo)
    );
    assert_eq!(outcome.header_projection().capacity, 1);
    let mut expected = original.state.clone();
    expected.spend_gold(100000).unwrap();
    assert_eq!(receipt.character.state, expected);
    assert_eq!(load(&store, &original), receipt.character);
    assert_eq!(store.load_account_cargo(owner(1)).unwrap(), receipt.cargo);
    assert_eq!(load(&store, &other_role), other_role);
    assert_eq!(store.load_account_cargo(owner(2)).unwrap(), other_header);
    assert_eq!(
        service.open_trusted(owner(1), town(&original), request(&original, header)),
        Err(ErrorCode::Conflict)
    );
    // A different current role in same account sees the exact shared committed header.
    let read = service
        .read_header_trusted(owner(1), town(&other_role))
        .unwrap();
    assert_eq!(read.header, outcome.header_projection());
    assert_eq!(
        service.open_trusted(
            owner(1),
            town(&other_role),
            request(&other_role, receipt.cargo)
        ),
        Err(ErrorCode::Conflict)
    );
    assert_eq!(load(&store, &other_role), other_role);
}

#[derive(Clone, Copy)]
enum Fault {
    None,
    CommitUnknown,
    WrongRoleRevision,
    WrongRoleIdentity,
    WrongAccountRevision,
    WrongAccount,
    WrongCapacity,
}

struct Spy {
    inner: MemoryCharacterRepository,
    role_reads: AtomicUsize,
    cargo_reads: AtomicUsize,
    opens: AtomicUsize,
    fault: Fault,
}
impl Spy {
    fn new(fault: Fault) -> Self {
        Self {
            inner: MemoryCharacterRepository::default(),
            role_reads: AtomicUsize::new(0),
            cargo_reads: AtomicUsize::new(0),
            opens: AtomicUsize::new(0),
            fault,
        }
    }
    fn counts(&self) -> (usize, usize, usize) {
        (
            self.role_reads.load(Ordering::SeqCst),
            self.cargo_reads.load(Ordering::SeqCst),
            self.opens.load(Ordering::SeqCst),
        )
    }
    fn fixture(&self) -> (VersionedCharacter, VersionedAccountCargo) {
        let role = self.inner.create(role(10, 1, 60, 130000)).unwrap();
        let header = self
            .inner
            .initialize_uncreated_account_cargo(owner(1))
            .unwrap();
        (role, header)
    }
}
impl CharacterRepository for Spy {
    fn create(&self, state: Character) -> Result<VersionedCharacter, StoreError> {
        self.inner.create(state)
    }
    fn load(
        &self,
        who: AccountId,
        character: CharacterId,
    ) -> Result<VersionedCharacter, StoreError> {
        self.role_reads.fetch_add(1, Ordering::SeqCst);
        self.inner.load(who, character)
    }
    fn save(
        &self,
        expected_revision: u64,
        state: Character,
    ) -> Result<VersionedCharacter, StoreError> {
        self.inner.save(expected_revision, state)
    }
}
impl AccountCargoRepository for Spy {
    fn load_account_cargo(&self, who: AccountId) -> Result<VersionedAccountCargo, StoreError> {
        self.cargo_reads.fetch_add(1, Ordering::SeqCst);
        let mut row = self.inner.load_account_cargo(who)?;
        if matches!(self.fault, Fault::WrongAccount) {
            row.state = dof100_domain::AccountCargoHeader::known_uncreated(owner(99));
        }
        Ok(row)
    }
    fn open_account_cargo(
        &self,
        input: AccountCargoOpenRequest,
    ) -> Result<AccountCargoReceipt, AccountCargoTransactionError> {
        self.opens.fetch_add(1, Ordering::SeqCst);
        // Actual memory commit followed by simulated lost or corrupt response,
        // not a real MySQL COMMIT failure.
        let mut result = self.inner.open_account_cargo(input)?;
        match self.fault {
            Fault::None => {}
            Fault::CommitUnknown => return Err(StoreError::CommitOutcomeUnknown.into()),
            Fault::WrongRoleRevision => result.character.revision = 0,
            Fault::WrongRoleIdentity => {
                result.character.state = role(99, 1, 60, result.character.state.gold())
            }
            Fault::WrongAccountRevision => result.cargo.revision = 0,
            Fault::WrongAccount => {
                result.cargo.state =
                    dof100_domain::AccountCargoHeader::restore_known(owner(99), 1).unwrap()
            }
            Fault::WrongCapacity => {
                result.cargo.state =
                    dof100_domain::AccountCargoHeader::known_uncreated(input.cargo.owner)
            }
        }
        Ok(result)
    }
}

#[test]
fn scope_selected_revision_and_phase_fail_before_any_io() {
    let repo = Spy::new(Fault::None);
    let (row, header) = repo.fixture();
    let service = AccountCargoService::new(&repo);
    let good = town(&row);
    let input = request(&row, header);
    assert_eq!(
        service.open_trusted(owner(2), good, input),
        Err(ErrorCode::CharacterUnavailable)
    );
    let absent = AccountCargoContext {
        selected: None,
        ..good
    };
    assert_eq!(
        service.open_trusted(owner(1), absent, input),
        Err(ErrorCode::CharacterUnavailable)
    );
    let mut wrong = good;
    wrong.selected.as_mut().unwrap().id = id(11);
    assert_eq!(
        service.open_trusted(owner(1), wrong, input),
        Err(ErrorCode::CharacterUnavailable)
    );
    let mut wrong = good;
    wrong.selected.as_mut().unwrap().revision = 1;
    assert_eq!(
        service.open_trusted(owner(1), wrong, input),
        Err(ErrorCode::Conflict)
    );
    let mut forged = input;
    forged.cargo.owner = owner(2);
    assert_eq!(
        service.open_trusted(owner(1), good, forged),
        Err(ErrorCode::CharacterUnavailable)
    );
    let mut forged = input;
    forged.character.owner = owner(2);
    assert_eq!(
        service.open_trusted(owner(1), good, forged),
        Err(ErrorCode::CharacterUnavailable)
    );
    for phase in [AccountCargoPhase::Other, AccountCargoPhase::Unknown] {
        let wrong = AccountCargoContext { phase, ..good };
        assert_eq!(
            service.open_trusted(owner(1), wrong, input),
            Err(ErrorCode::InvalidCommand)
        );
        assert_eq!(
            service.read_header_trusted(owner(1), wrong),
            Err(ErrorCode::InvalidCommand)
        );
    }
    assert_eq!(
        service.read_header_trusted(owner(2), good),
        Err(ErrorCode::CharacterUnavailable)
    );
    assert_eq!(repo.counts(), (0, 0, 0));
    assert_eq!(load(&repo.inner, &row), row);
    assert_eq!(repo.inner.load_account_cargo(owner(1)).unwrap(), header);
}

#[test]
fn valid_open_calls_actual_repository_once_without_extra_reads() {
    let repo = Spy::new(Fault::None);
    let (row, header) = repo.fixture();
    let service = AccountCargoService::new(&repo);
    let committed = service
        .open_trusted(owner(1), town(&row), request(&row, header))
        .unwrap();
    assert_eq!(repo.counts(), (0, 0, 1));
    assert_eq!(load(&repo.inner, &row), committed.receipt().character);
    assert_eq!(
        repo.inner.load_account_cargo(owner(1)).unwrap(),
        committed.receipt().cargo
    );
}

#[test]
fn role_and_header_stale_versions_are_rejected_by_real_repository_cas() {
    let repo = Spy::new(Fault::None);
    let (row, header) = repo.fixture();
    let service = AccountCargoService::new(&repo);
    let mut stale_cargo = request(&row, header);
    stale_cargo.cargo.revision = 1;
    assert_eq!(
        service.open_trusted(owner(1), town(&row), stale_cargo),
        Err(ErrorCode::Conflict)
    );
    let mut next = row.state.clone();
    next.credit_gold(7).unwrap();
    let saved = repo.inner.save(row.revision, next).unwrap();
    assert_eq!(
        service.open_trusted(owner(1), town(&row), request(&row, header)),
        Err(ErrorCode::Conflict)
    );
    assert_eq!(repo.counts(), (0, 0, 2));
    assert_eq!(load(&repo.inner, &row), saved);
    assert_eq!(repo.inner.load_account_cargo(owner(1)).unwrap(), header);
    // Read is independent role then cargo, and stale role stops before cargo read.
    assert_eq!(
        service.read_header_trusted(owner(1), town(&row)),
        Err(ErrorCode::Conflict)
    );
    assert_eq!(repo.counts(), (1, 0, 2));
    let read = service.read_header_trusted(owner(1), town(&saved)).unwrap();
    assert_eq!(read.character, key(&saved));
    assert_eq!(read.header.version, cargo_key(header));
    assert_eq!(repo.counts(), (2, 1, 2));
}

#[test]
fn missing_account_header_and_domain_failures_never_initialize_or_charge() {
    let store = MemoryCharacterRepository::default();
    let unknown = store.create(role(10, 1, 60, 100000)).unwrap();
    let service = AccountCargoService::new(&store);
    assert_eq!(
        service.read_header_trusted(owner(1), town(&unknown)),
        Err(ErrorCode::CharacterUnavailable)
    );
    let fabricated = VersionedAccountCargo {
        state: dof100_domain::AccountCargoHeader::known_uncreated(owner(1)),
        revision: 0,
    };
    assert_eq!(
        service.open_trusted(owner(1), town(&unknown), request(&unknown, fabricated)),
        Err(ErrorCode::CharacterUnavailable)
    );
    assert_eq!(
        store.load_account_cargo(owner(1)),
        Err(StoreError::NotFound)
    );
    assert_eq!(load(&store, &unknown), unknown);
    let header = store.initialize_uncreated_account_cargo(owner(1)).unwrap();
    for (n, level, gold, error) in [
        (11, 59, 100000, ErrorCode::InvalidCommand),
        (12, 60, 99999, ErrorCode::InsufficientGold),
        (13, 60, i32::MAX as u64 + 1, ErrorCode::InvalidCommand),
    ] {
        let row = store.create(role(n, 1, level, gold)).unwrap();
        assert_eq!(
            service.open_trusted(owner(1), town(&row), request(&row, header)),
            Err(error)
        );
        assert_eq!(load(&store, &row), row);
        assert_eq!(store.load_account_cargo(owner(1)).unwrap(), header);
    }
}

#[test]
fn simulated_commit_unknown_returns_no_success_and_never_retries() {
    let repo = Spy::new(Fault::CommitUnknown);
    let (row, header) = repo.fixture();
    let service = AccountCargoService::new(&repo);
    assert_eq!(
        service.open_trusted(owner(1), town(&row), request(&row, header)),
        Err(ErrorCode::CommitOutcomeUnknown)
    );
    assert_eq!(repo.counts(), (0, 0, 1));
    // Check independently; the simulated storage did commit. No blind retry.
    let actual = load(&repo.inner, &row);
    assert_eq!((actual.state.gold(), actual.revision), (30000, 1));
    let cargo = repo.inner.load_account_cargo(owner(1)).unwrap();
    assert_eq!((cargo.state.capacity(), cargo.revision), (1, 1));
}

#[test]
fn malformed_commit_receipt_fails_unknown_without_leaking_or_retrying() {
    for fault in [
        Fault::WrongRoleRevision,
        Fault::WrongRoleIdentity,
        Fault::WrongAccountRevision,
        Fault::WrongAccount,
        Fault::WrongCapacity,
    ] {
        let repo = Spy::new(fault);
        let (row, header) = repo.fixture();
        let service = AccountCargoService::new(&repo);
        assert_eq!(
            service.open_trusted(owner(1), town(&row), request(&row, header)),
            Err(ErrorCode::CommitOutcomeUnknown)
        );
        assert_eq!(repo.counts(), (0, 0, 1));
        let actual = load(&repo.inner, &row);
        assert_eq!((actual.state.gold(), actual.revision), (30000, 1));
        assert_eq!(
            repo.inner
                .load_account_cargo(owner(1))
                .unwrap()
                .state
                .capacity(),
            1
        );
    }
}

#[test]
fn header_read_checks_returned_owner_without_exposing_other_account() {
    let repo = Spy::new(Fault::WrongAccount);
    let (row, header) = repo.fixture();
    let service = AccountCargoService::new(&repo);
    assert_eq!(
        service.read_header_trusted(owner(1), town(&row)),
        Err(ErrorCode::CharacterUnavailable)
    );
    assert_eq!(repo.counts(), (1, 1, 0));
    assert_eq!(repo.inner.load_account_cargo(owner(1)).unwrap(), header);
}
