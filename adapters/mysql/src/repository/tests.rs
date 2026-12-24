use super::*;
use dof100_domain::{NativeBagState, NativeWearState};
use std::sync::{
    Barrier,
    atomic::{AtomicUsize, Ordering},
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
fn state(n: u64, who: u64, gold: u64) -> Character {
    Character::restore(id(n), owner(who), format!("合成{n}"), 1, gold).unwrap()
}
fn rules() -> InventoryRules {
    InventoryRules::new(8, []).unwrap()
}
fn quests() -> QuestCatalog {
    QuestCatalog::new([]).unwrap()
}
fn marker_from_env() -> [u8; 16] {
    let hex = std::env::var("DOF100_MYSQL_TEST_MARKER").expect("explicit synthetic fixture marker");
    assert_eq!(hex.len(), 32);
    assert!(hex.bytes().all(|b| b.is_ascii_hexdigit()));
    let mut marker = [0; 16];
    for (i, b) in marker.iter_mut().enumerate() {
        *b = u8::from_str_radix(&hex[i * 2..i * 2 + 2], 16).unwrap();
    }
    marker
}
fn config(generation: u64, marker: [u8; 16]) -> SyntheticMysqlConfig {
    SyntheticMysqlConfig::new(
        Path::new(
            &std::env::var("DOF100_MYSQL_TEST_SOCKET_DIR")
                .expect("explicit isolated Unix socket directory"),
        ),
        std::env::var("DOF100_MYSQL_TEST_PASSWORD").expect("dedicated synthetic runtime password"),
        nz(generation),
        marker,
    )
    .unwrap()
}

#[test]
fn unknown_commit_never_returns_candidate_or_replays() {
    let calls = AtomicUsize::new(0);
    let outcome = committed_receipt(42, || {
        calls.fetch_add(1, Ordering::SeqCst);
        Err::<(), _>(io::Error::other("simulated missing COMMIT response"))
    });
    assert_eq!(outcome, Err(StoreError::CommitOutcomeUnknown));
    assert_eq!(calls.load(Ordering::SeqCst), 1);
    assert_eq!(committed_receipt(42, || Ok::<(), ()>(())), Ok(42));
}

#[test]
fn invalid_config_and_native_cas_fail_before_connection() {
    assert!(matches!(
        SyntheticMysqlConfig::new(Path::new("relative"), "synthetic".into(), nz(1), [1; 16]),
        Err(StoreError::Unavailable)
    ));
    assert!(matches!(
        SyntheticMysqlConfig::new(
            Path::new("/not-a-test-directory"),
            "synthetic".into(),
            nz(1),
            [1; 16]
        ),
        Err(StoreError::Unavailable)
    ));
    let stored = VersionedCharacter {
        state: state(1, 1, 0),
        revision: u64::MAX,
    };
    assert_eq!(
        stored.checked_replacement(u64::MAX, state(1, 2, 0)),
        Err(StoreError::NotFound)
    );
    assert_eq!(
        stored.checked_replacement(0, stored.state.clone()),
        Err(StoreError::RevisionConflict)
    );
    assert_eq!(
        stored.checked_replacement(u64::MAX, stored.state.clone()),
        Err(StoreError::RevisionOverflow)
    );
}

// Test fixtures create earlier formats only by removing optional None tails
// from a genuine V4 encoding and recomputing the documented CRC32. These
// bytes are synthetic; production decode remains SnapshotCodec.
fn old_empty_snapshot(
    codec: &SnapshotCodec<'_>,
    row: &VersionedCharacter,
    version: u16,
) -> Vec<u8> {
    assert!((1..=3).contains(&version));
    let mut bytes = codec.encode(row).unwrap();
    let new_len = bytes.len() - 4 - usize::from(4 - version);
    assert_eq!(
        &bytes[new_len..bytes.len() - 4],
        vec![0; usize::from(4 - version)]
    );
    bytes.truncate(new_len);
    bytes[4..6].copy_from_slice(&version.to_le_bytes());
    let mut crc = !0_u32;
    for b in &bytes {
        crc ^= u32::from(*b);
        for _ in 0..8 {
            crc = (crc >> 1) ^ (0xedb88320 & 0_u32.wrapping_sub(crc & 1));
        }
    }
    bytes.extend_from_slice(&(!crc).to_le_bytes());
    bytes
}

fn seed(conn: &mut Conn, row: &VersionedCharacter, payload: Vec<u8>) {
    conn.exec_drop(
        INSERT_ROW,
        (
            row.state.id().get(),
            row.state.owner().get(),
            row.revision,
            payload,
        ),
    )
    .unwrap();
}

fn initialized_native(n: u64, next: u64, wear: bool) -> Character {
    let mut role = state(n, 1, 10);
    role.initialize_native_bag(NativeBagState::restore(0, vec![], [], [], nz(next)).unwrap())
        .unwrap();
    if wear {
        role.initialize_native_wear(NativeWearState::empty())
            .unwrap();
    }
    role
}

/// Must run explicitly with a new disposable server/socket/marker and the
/// fixture-generated least-privilege account; no silent skip or live database.
#[test]
#[ignore = "requires fresh explicitly authorized synthetic MySQL 8.4 fixture"]
fn mysql84_single_character_real_storage_contract() {
    let rules = rules();
    let quests = quests();
    let marker = marker_from_env();
    let store = MysqlCharacterRepository::open(config(1, marker), &rules, &quests).unwrap();
    let mut wrong = marker;
    wrong[0] ^= 1;
    assert!(matches!(
        MysqlCharacterRepository::open(config(1, wrong), &rules, &quests),
        Err(StoreError::Unavailable)
    ));
    assert!(matches!(
        MysqlCharacterRepository::open(config(2, marker), &rules, &quests),
        Err(StoreError::Unavailable)
    ));

    let original = store.create(state(100, 1, 10)).unwrap();
    assert_eq!(original.revision, 0);
    assert_eq!(store.load(owner(2), id(100)), Err(StoreError::NotFound));
    assert_eq!(store.load(owner(1), id(9999)), Err(StoreError::NotFound));
    assert_eq!(
        store.create(state(100, 2, 10)),
        Err(StoreError::AlreadyExists)
    );
    assert_eq!(store.save(0, state(100, 2, 20)), Err(StoreError::NotFound));
    assert_eq!(store.load(owner(1), id(100)).unwrap(), original);
    let saved = store.save(0, state(100, 1, 20)).unwrap();
    assert_eq!(saved.revision, 1);
    assert_eq!(
        store.save(0, state(100, 1, 99)),
        Err(StoreError::RevisionConflict)
    );
    drop(store);
    // All operations already create/drop a physical connection; reopen a new repository too.
    let store = MysqlCharacterRepository::open(config(1, marker), &rules, &quests).unwrap();
    assert_eq!(store.load(owner(1), id(100)).unwrap(), saved);

    let other = MysqlCharacterRepository::open(config(1, marker), &rules, &quests).unwrap();
    let barrier = Barrier::new(2);
    let outcomes = std::thread::scope(|scope| {
        let first = scope.spawn(|| {
            barrier.wait();
            store.save(1, state(100, 1, 30))
        });
        let second = scope.spawn(|| {
            barrier.wait();
            other.save(1, state(100, 1, 40))
        });
        [first.join().unwrap(), second.join().unwrap()]
    });
    assert_eq!(outcomes.iter().filter(|r| r.is_ok()).count(), 1);
    assert_eq!(
        outcomes
            .iter()
            .filter(|r| **r == Err(StoreError::RevisionConflict))
            .count(),
        1
    );
    let winner = outcomes.into_iter().find_map(Result::ok).unwrap();
    assert_eq!(winner.revision, 2);
    assert_eq!(store.load(owner(1), id(100)).unwrap(), winner);

    // Explicit test-only raw writes use the same checked fixture connection;
    // they are not exposed as a production SQL entry point.
    let mut fixture = store.connect_verified().unwrap();
    for version in 1_u16..=3 {
        let row = VersionedCharacter {
            state: state(200 + u64::from(version), 1, 5),
            revision: 0,
        };
        seed(
            &mut fixture,
            &row,
            old_empty_snapshot(&store.codec, &row, version),
        );
        let read = store.load(owner(1), row.state.id()).unwrap();
        assert_eq!(read, row);
        assert!(read.state.fatigue().is_none());
        assert!(read.state.native_bag().is_none());
        assert!(read.state.native_wear().is_none());
        assert_eq!(store.save(0, read.state).unwrap().revision, 1);
    }
    let max = VersionedCharacter {
        state: state(300, 1, 5),
        revision: u64::MAX,
    };
    seed(&mut fixture, &max, store.codec.encode(&max).unwrap());
    assert_eq!(
        store.save(u64::MAX, max.state.clone()),
        Err(StoreError::RevisionOverflow)
    );
    assert_eq!(store.load(owner(1), id(300)).unwrap(), max);
    let corrupt = VersionedCharacter {
        state: state(301, 1, 5),
        revision: 0,
    };
    let mut invalid = store.codec.encode(&corrupt).unwrap();
    invalid[0] ^= 1;
    seed(&mut fixture, &corrupt, invalid);
    assert_eq!(store.load(owner(1), id(301)), Err(StoreError::Unavailable));
    assert_eq!(store.save(0, corrupt.state), Err(StoreError::Unavailable));
    let mismatched = VersionedCharacter {
        state: state(302, 1, 5),
        revision: 0,
    };
    let other_owner = VersionedCharacter {
        state: state(302, 2, 5),
        revision: 0,
    };
    seed(
        &mut fixture,
        &mismatched,
        store.codec.encode(&other_owner).unwrap(),
    );
    assert_eq!(store.load(owner(1), id(302)), Err(StoreError::Unavailable));
    assert_eq!(
        store.save(0, mismatched.state),
        Err(StoreError::Unavailable)
    );
    let row = VersionedCharacter {
        state: state(303, 1, 5),
        revision: 0,
    };
    let other_revision = VersionedCharacter {
        state: row.state.clone(),
        revision: 1,
    };
    seed(
        &mut fixture,
        &row,
        store.codec.encode(&other_revision).unwrap(),
    );
    assert_eq!(store.load(owner(1), id(303)), Err(StoreError::Unavailable));
    let wrong_codec = SnapshotCodec::new(nz(2), &rules, &quests);
    let row = VersionedCharacter {
        state: state(304, 1, 5),
        revision: 0,
    };
    seed(&mut fixture, &row, wrong_codec.encode(&row).unwrap());
    assert_eq!(store.load(owner(1), id(304)), Err(StoreError::Unavailable));
    assert!(
        fixture
            .exec_drop(
                INSERT_ROW,
                (305_u64, 1_u64, 0_u64, vec![0_u8; MAX_SNAPSHOT_BYTES + 1])
            )
            .is_err()
    );
    assert_eq!(store.load(owner(1), id(305)), Err(StoreError::NotFound));
    drop(fixture);

    let native = store.create(initialized_native(500, 10, true)).unwrap();
    assert_eq!(
        store.save(0, state(500, 1, 10)),
        Err(StoreError::NativeStateWouldBeLost)
    );
    assert_eq!(
        store.save(0, initialized_native(500, 9, true)),
        Err(StoreError::NativeStateWouldBeLost)
    );
    assert_eq!(
        store.save(0, initialized_native(500, 10, false)),
        Err(StoreError::NativeStateWouldBeLost)
    );
    assert_eq!(store.load(owner(1), id(500)).unwrap(), native);
    let mut updated = native.state.clone();
    updated.credit_gold(5).unwrap();
    assert_eq!(store.save(0, updated).unwrap().revision, 1);

    // Root-only fixture trigger rejects this UPDATE. Verify actual rollback and unchanged receipt.
    let rejected = store.create(state(900, 1, 7)).unwrap();
    assert_eq!(
        store.save(0, state(900, 1, 8)),
        Err(StoreError::Unavailable)
    );
    assert_eq!(store.load(owner(1), id(900)).unwrap(), rejected);
    println!("MYSQL84_SINGLE_CHARACTER_CONTRACT_PASS");
}

#[test]
fn production_options_and_scope_guard_fail_closed_without_connecting() {
    let options = build_opts("/synthetic/test-only/mysql.sock", "synthetic".into());
    assert_eq!(
        options.get_socket(),
        Some("/synthetic/test-only/mysql.sock")
    );
    assert_eq!(options.get_db_name(), Some(DATABASE));
    assert_eq!(options.get_user(), Some(USER));
    assert!(options.get_local_infile_handler().is_some());
    assert!(!options.get_prefer_socket());
    assert_eq!(options.get_read_timeout(), Some(&Duration::from_secs(5)));
    assert_eq!(options.get_write_timeout(), Some(&Duration::from_secs(5)));
    assert_eq!(MAX_SNAPSHOT_BYTES, 16_777_216);

    let good: SessionScope = (
        DATABASE.into(),
        AUTHENTICATED_USER.into(),
        "8.4.13".into(),
        0,
        1,
        MIN_PACKET_BYTES,
        1,
    );
    assert_eq!(verify_session_scope(good.clone()), Ok(()));
    let mut wrong = good.clone();
    wrong.0 = "cn100".into();
    assert_eq!(verify_session_scope(wrong), Err(StoreError::Unavailable));
    let mut wrong = good.clone();
    wrong.1 = "root@localhost".into();
    assert_eq!(verify_session_scope(wrong), Err(StoreError::Unavailable));
    let mut wrong = good.clone();
    wrong.2 = "8.0.1".into();
    assert_eq!(verify_session_scope(wrong), Err(StoreError::Unavailable));
    let mut wrong = good.clone();
    wrong.3 = 1;
    assert_eq!(verify_session_scope(wrong), Err(StoreError::Unavailable));
    let mut wrong = good.clone();
    wrong.4 = 0;
    assert_eq!(verify_session_scope(wrong), Err(StoreError::Unavailable));
    let mut wrong = good.clone();
    wrong.5 -= 1;
    assert_eq!(verify_session_scope(wrong), Err(StoreError::Unavailable));
    let mut wrong = good;
    wrong.6 = 0;
    assert_eq!(verify_session_scope(wrong), Err(StoreError::Unavailable));
}

/// Run only after the integration contract and an actual stop/restart of the
/// same disposable MySQL datadir. This test itself does not stop a process.
#[test]
#[ignore = "requires explicitly restarted synthetic MySQL after contract"]
fn mysql84_reopen_after_server_restart() {
    let rules = rules();
    let quests = quests();
    let store =
        MysqlCharacterRepository::open(config(1, marker_from_env()), &rules, &quests).unwrap();
    let row = store.load(owner(1), id(100)).unwrap();
    assert_eq!(row.revision, 2);
    assert!(matches!(row.state.gold(), 30 | 40));
    let row = store.load(owner(1), id(500)).unwrap();
    assert_eq!(row.revision, 1);
    assert_eq!(row.state.gold(), 15);
    assert_eq!(row.state.native_bag().unwrap().next_instance(), nz(10));
    assert_eq!(row.state.native_wear(), Some(&NativeWearState::empty()));
    assert_eq!(store.load(owner(1), id(900)).unwrap().revision, 0);
    println!("MYSQL84_RESTART_PERSISTENCE_PASS");
}

fn transfer_key(row: &VersionedCharacter) -> CharacterVersion {
    CharacterVersion {
        owner: row.state.owner(),
        id: row.state.id(),
        revision: row.revision,
    }
}

fn gold_request(
    source: &VersionedCharacter,
    target: &VersionedCharacter,
    amount: u64,
) -> GoldTransfer {
    GoldTransfer {
        source: transfer_key(source),
        target: transfer_key(target),
        amount,
    }
}

fn reread(store: &MysqlCharacterRepository<'_>, row: &VersionedCharacter) -> VersionedCharacter {
    store.load(row.state.owner(), row.state.id()).unwrap()
}

#[test]
fn unknown_double_commit_has_no_receipt_or_retry() {
    let source = VersionedCharacter {
        state: state(1000, 1, 20),
        revision: 0,
    };
    let target = VersionedCharacter {
        state: state(1001, 1, 10),
        revision: 0,
    };
    let candidate = gold_request(&source, &target, 5)
        .prepare_locked(Some(&source), Some(&target))
        .unwrap();
    let calls = AtomicUsize::new(0);
    let result: Result<TransferReceipt, TransferError> = committed_receipt(candidate, || {
        calls.fetch_add(1, Ordering::SeqCst);
        Err::<(), _>(io::Error::other("simulated missing COMMIT response"))
    })
    .map_err(TransferError::from);
    assert_eq!(
        result,
        Err(TransferError::Store(StoreError::CommitOutcomeUnknown))
    );
    assert_eq!(calls.load(Ordering::SeqCst), 1);
    assert_eq!((source.state.gold(), target.state.gold()), (20, 10));
}

/// Run in the same fresh, expressly authorized MySQL fixture as the single
/// character contract. Distinct IDs enable both before the same actual restart.
#[test]
#[ignore = "requires fresh explicitly authorized synthetic MySQL 8.4 fixture"]
fn mysql84_double_character_transfer_contract() {
    use dof100_domain::DomainError;

    let rules = rules();
    let quests = quests();
    let marker = marker_from_env();
    let store = MysqlCharacterRepository::open(config(1, marker), &rules, &quests).unwrap();
    let other = MysqlCharacterRepository::open(config(1, marker), &rules, &quests).unwrap();

    // Existing trusted storage contract supports distinct owners. The app's
    // check_owner policy is unchanged; this is not a new gameplay endpoint.
    let source = store.create(state(1000, 1, 120)).unwrap();
    let target = store.create(state(1001, 2, 5)).unwrap();
    assert_eq!(
        store.transfer_gold(gold_request(&source, &source, 1)),
        Err(TransferError::SameCharacter)
    );
    assert_eq!(
        store.transfer_gold(gold_request(&source, &target, 0)),
        Err(TransferError::ZeroAmount)
    );
    let mut forged = gold_request(&source, &target, 20);
    forged.source.owner = owner(2);
    assert_eq!(
        store.transfer_gold(forged),
        Err(StoreError::NotFound.into())
    );
    let mut forged = gold_request(&source, &target, 20);
    forged.target.owner = owner(1);
    assert_eq!(
        store.transfer_gold(forged),
        Err(StoreError::NotFound.into())
    );
    assert_eq!(reread(&store, &source), source);
    assert_eq!(reread(&store, &target), target);
    let request = gold_request(&source, &target, 20);
    let receipt = store.transfer_gold(request).unwrap();
    assert_eq!(
        (receipt.source.state.gold(), receipt.target.state.gold()),
        (100, 25)
    );
    assert_eq!((receipt.source.revision, receipt.target.revision), (1, 1));
    assert_eq!(reread(&other, &source), receipt.source);
    assert_eq!(reread(&other, &target), receipt.target);
    assert_eq!(
        store.transfer_gold(request),
        Err(StoreError::RevisionConflict.into())
    );

    // Logical source error wins even if the lower-ID target is absent.
    let absent_target = VersionedCharacter {
        state: state(999, 1, 0),
        revision: 0,
    };
    assert_eq!(
        store.transfer_gold(gold_request(&source, &absent_target, 1)),
        Err(StoreError::RevisionConflict.into())
    );

    let poor = store.create(state(1200, 1, 5)).unwrap();
    let full = store.create(state(1201, 1, u64::MAX)).unwrap();
    let mut stale_target = gold_request(&poor, &full, 10);
    stale_target.target.revision = 1;
    assert_eq!(
        store.transfer_gold(stale_target),
        Err(StoreError::RevisionConflict.into())
    );
    assert_eq!(
        store.transfer_gold(gold_request(&poor, &full, 10)),
        Err(TransferError::Domain(DomainError::InsufficientGold))
    );
    assert_eq!(
        store.transfer_gold(gold_request(&poor, &full, 1)),
        Err(TransferError::Domain(DomainError::GoldOverflow))
    );
    assert_eq!(reread(&store, &poor), poor);
    assert_eq!(reread(&store, &full), full);

    let regular = store.create(state(1300, 1, 10)).unwrap();
    let max = VersionedCharacter {
        state: state(1301, 1, 10),
        revision: u64::MAX,
    };
    let mut fixture = store.connect_verified().unwrap();
    seed(&mut fixture, &max, store.codec.encode(&max).unwrap());
    assert_eq!(
        store.transfer_gold(gold_request(&regular, &max, 1)),
        Err(StoreError::RevisionOverflow.into())
    );
    assert_eq!(
        store.transfer_gold(gold_request(&max, &regular, 1)),
        Err(StoreError::RevisionOverflow.into())
    );
    assert_eq!(reread(&store, &regular), regular);
    assert_eq!(reread(&store, &max), max);
    drop(fixture);

    // Shared source, independent repos/physical connections; only one version wins.
    let from = store.create(state(1400, 1, 100)).unwrap();
    let one = store.create(state(1401, 1, 0)).unwrap();
    let two = store.create(state(1402, 1, 0)).unwrap();
    let a = gold_request(&from, &one, 70);
    let b = gold_request(&from, &two, 70);
    let barrier = Barrier::new(2);
    let out = std::thread::scope(|scope| {
        let first = scope.spawn(|| {
            barrier.wait();
            store.transfer_gold(a)
        });
        let second = scope.spawn(|| {
            barrier.wait();
            other.transfer_gold(b)
        });
        [first.join().unwrap(), second.join().unwrap()]
    });
    assert_eq!(out.iter().filter(|r| r.is_ok()).count(), 1);
    assert_eq!(
        out.iter()
            .filter(|r| **r == Err(StoreError::RevisionConflict.into()))
            .count(),
        1
    );
    let from_after = reread(&store, &from);
    let one_after = reread(&store, &one);
    let two_after = reread(&store, &two);
    assert_eq!((from_after.state.gold(), from_after.revision), (30, 1));
    assert_eq!(one_after.state.gold() + two_after.state.gold(), 70);
    assert_eq!(one_after.revision + two_after.revision, 1);

    // Opposing directions exercise the same global ascending lock order.
    let left = store.create(state(1500, 1, 100)).unwrap();
    let right = store.create(state(1501, 1, 100)).unwrap();
    let a = gold_request(&left, &right, 17);
    let b = gold_request(&right, &left, 23);
    let barrier = Barrier::new(2);
    let out = std::thread::scope(|scope| {
        let first = scope.spawn(|| {
            barrier.wait();
            store.transfer_gold(a)
        });
        let second = scope.spawn(|| {
            barrier.wait();
            other.transfer_gold(b)
        });
        [first.join().unwrap(), second.join().unwrap()]
    });
    assert_eq!(out.iter().filter(|r| r.is_ok()).count(), 1);
    assert_eq!(
        out.iter()
            .filter(|r| **r == Err(StoreError::RevisionConflict.into()))
            .count(),
        1
    );
    let left_after = reread(&store, &left);
    let right_after = reread(&store, &right);
    assert_eq!((left_after.revision, right_after.revision), (1, 1));
    assert!(matches!(
        (left_after.state.gold(), right_after.state.gold()),
        (83, 117) | (123, 77)
    ));

    let source = store.create(state(1600, 1, 10)).unwrap();
    let broken = VersionedCharacter {
        state: state(1601, 1, 0),
        revision: 0,
    };
    let mut payload = store.codec.encode(&broken).unwrap();
    payload[0] ^= 1;
    let mut fixture = store.connect_verified().unwrap();
    seed(&mut fixture, &broken, payload);
    drop(fixture);
    assert_eq!(
        store.transfer_gold(gold_request(&source, &broken, 1)),
        Err(StoreError::Unavailable.into())
    );
    assert_eq!(reread(&store, &source), source);

    let native_source = store.create(initialized_native(1700, 10, true)).unwrap();
    let native_target = store.create(initialized_native(1701, 20, true)).unwrap();
    let expected = gold_request(&native_source, &native_target, 5)
        .prepare_locked(Some(&native_source), Some(&native_target))
        .unwrap();
    let actual = store
        .transfer_gold(gold_request(&native_source, &native_target, 5))
        .unwrap();
    assert_eq!(actual, expected);
    assert_eq!(reread(&other, &native_source), expected.source);
    assert_eq!(reread(&other, &native_target), expected.target);

    // Lower ID UPDATE succeeds first, then the root-only fixture trigger
    // rejects higher ID UPDATE. A real SQL error must rollback both rows.
    let rejected_source = store.create(state(1800, 1, 50)).unwrap();
    let rejected_target = store.create(state(1900, 1, 5)).unwrap();
    assert_eq!(
        store.transfer_gold(gold_request(&rejected_source, &rejected_target, 20)),
        Err(StoreError::Unavailable.into())
    );
    drop(store);
    drop(other);
    let reopened = MysqlCharacterRepository::open(config(1, marker), &rules, &quests).unwrap();
    assert_eq!(reread(&reopened, &rejected_source), rejected_source);
    assert_eq!(reread(&reopened, &rejected_target), rejected_target);
    println!("MYSQL84_DOUBLE_CHARACTER_TRANSFER_PASS");
}

/// Must run after the above contract and actual shutdown/restart of the
/// same disposable datadir, orchestrated outside the Rust library.
#[test]
#[ignore = "requires explicit restart after synthetic double transfer contract"]
fn mysql84_double_transfer_restart_persistence() {
    let rules = rules();
    let quests = quests();
    let store =
        MysqlCharacterRepository::open(config(1, marker_from_env()), &rules, &quests).unwrap();
    let from = store.load(owner(1), id(1000)).unwrap();
    let to = store.load(owner(2), id(1001)).unwrap();
    assert_eq!(
        (
            from.state.gold(),
            from.revision,
            to.state.gold(),
            to.revision
        ),
        (100, 1, 25, 1)
    );
    let from = store.load(owner(1), id(1400)).unwrap();
    let one = store.load(owner(1), id(1401)).unwrap();
    let two = store.load(owner(1), id(1402)).unwrap();
    assert_eq!((from.state.gold(), from.revision), (30, 1));
    assert_eq!(one.state.gold() + two.state.gold(), 70);
    assert_eq!(one.revision + two.revision, 1);
    let left = store.load(owner(1), id(1500)).unwrap();
    let right = store.load(owner(1), id(1501)).unwrap();
    assert_eq!((left.revision, right.revision), (1, 1));
    assert!(matches!(
        (left.state.gold(), right.state.gold()),
        (83, 117) | (123, 77)
    ));
    let from = store.load(owner(1), id(1700)).unwrap();
    let to = store.load(owner(1), id(1701)).unwrap();
    assert_eq!(
        (
            from.state.gold(),
            from.revision,
            to.state.gold(),
            to.revision
        ),
        (5, 1, 15, 1)
    );
    assert_eq!(from.state.native_bag().unwrap().next_instance(), nz(10));
    assert_eq!(to.state.native_bag().unwrap().next_instance(), nz(20));
    assert_eq!(from.state.native_wear(), Some(&NativeWearState::empty()));
    assert_eq!(to.state.native_wear(), Some(&NativeWearState::empty()));
    let from = store.load(owner(1), id(1800)).unwrap();
    let to = store.load(owner(1), id(1900)).unwrap();
    assert_eq!(
        from,
        VersionedCharacter {
            state: state(1800, 1, 50),
            revision: 0
        }
    );
    assert_eq!(
        to,
        VersionedCharacter {
            state: state(1900, 1, 5),
            revision: 0
        }
    );
    println!("MYSQL84_DOUBLE_TRANSFER_RESTART_PASS");
}

fn config_v2(generation: u64, marker: [u8; 16]) -> SyntheticMysqlConfig {
    SyntheticMysqlConfig::new_with_account_cargo(
        Path::new(
            &std::env::var("DOF100_MYSQL_TEST_SOCKET_DIR")
                .expect("explicit isolated Unix socket directory"),
        ),
        std::env::var("DOF100_MYSQL_TEST_PASSWORD").expect("dedicated synthetic runtime password"),
        nz(generation),
        marker,
    )
    .unwrap()
}

fn cargo_role(n: u64, who: u64, level: u8, gold: u64) -> Character {
    Character::restore(id(n), owner(who), format!("合成金库{n}"), level, gold).unwrap()
}

fn cargo_request(
    row: &VersionedCharacter,
    cargo: VersionedAccountCargo,
) -> AccountCargoOpenRequest {
    AccountCargoOpenRequest {
        character: transfer_key(row),
        cargo: dof100_storage::AccountCargoVersion {
            owner: cargo.state.owner(),
            revision: cargo.revision,
        },
    }
}

#[test]
fn schema_selection_and_cargo_decoder_fail_closed_without_connection() {
    assert_eq!(SyntheticSchema::CharactersV1.version(), 1);
    assert_eq!(SyntheticSchema::AccountCargoV2.version(), 2);
    let known = decode_cargo_row(owner(1), (1, u64::MAX, 0)).unwrap();
    assert_eq!(
        (known.state.owner(), known.state.capacity(), known.revision),
        (owner(1), 0, u64::MAX)
    );
    let opened = decode_cargo_row(owner(1), (1, 2, 1)).unwrap();
    assert_eq!((opened.state.capacity(), opened.revision), (1, 2));
    assert_eq!(
        decode_cargo_row(owner(1), (2, 0, 0)),
        Err(StoreError::Unavailable)
    );
    for capacity in [2, 8, u16::MAX] {
        assert_eq!(
            decode_cargo_row(owner(1), (1, 0, capacity)),
            Err(StoreError::Unavailable)
        );
    }
    // Construct only a pure v1 test value. The fake path is not a socket.
    // Both account endpoints must reject before even trying to connect.
    let rules = rules();
    let quests = quests();
    let store = MysqlCharacterRepository {
        config: SyntheticMysqlConfig {
            socket_dir: PathBuf::from("/synthetic/nonexistent"),
            opts: build_opts("/synthetic/nonexistent/mysql.sock", "synthetic".into()),
            generation: nz(1),
            marker: [1; 16],
            schema: SyntheticSchema::CharactersV1,
        },
        codec: SnapshotCodec::new(nz(1), &rules, &quests),
        rules: &rules,
        quests: &quests,
        gate: Mutex::new(()),
    };
    let row = VersionedCharacter {
        state: cargo_role(2000, 1, 60, 100000),
        revision: 0,
    };
    assert_eq!(
        store.load_account_cargo(owner(1)),
        Err(StoreError::Unavailable)
    );
    assert_eq!(
        store.open_account_cargo(cargo_request(&row, known)),
        Err(StoreError::Unavailable.into())
    );
}

#[test]
fn unknown_cargo_commit_returns_no_receipt_or_retry() {
    let character = VersionedCharacter {
        state: cargo_role(2000, 1, 60, 100000),
        revision: 0,
    };
    let cargo = VersionedAccountCargo {
        state: AccountCargoHeader::known_uncreated(owner(1)),
        revision: 0,
    };
    let candidate = cargo_request(&character, cargo)
        .prepare_locked(Some(&character), Some(&cargo))
        .unwrap();
    let calls = AtomicUsize::new(0);
    let result: Result<AccountCargoReceipt, AccountCargoTransactionError> =
        committed_receipt(candidate, || {
            calls.fetch_add(1, Ordering::SeqCst);
            Err::<(), _>(io::Error::other("synthetic missing COMMIT response"))
        })
        .map_err(AccountCargoTransactionError::from);
    assert_eq!(result, Err(StoreError::CommitOutcomeUnknown.into()));
    assert_eq!(calls.load(Ordering::SeqCst), 1);
    assert_eq!(
        (character.state.gold(), cargo.state.capacity()),
        (100000, 0)
    );
}

/// Explicit v1 fixture only; old schema must still support character operations,
/// and cannot be opened as v2 or gain any account-header state implicitly.
#[test]
#[ignore = "requires fresh explicitly authorized synthetic MySQL 8.4 v1 fixture"]
fn mysql84_v1_rejects_cargo_v2_without_migration() {
    let rules = rules();
    let quests = quests();
    let marker = marker_from_env();
    let store = MysqlCharacterRepository::open(config(1, marker), &rules, &quests).unwrap();
    assert!(matches!(
        MysqlCharacterRepository::open(config_v2(1, marker), &rules, &quests),
        Err(StoreError::Unavailable)
    ));
    let row = store.create(cargo_role(3999, 299, 60, 100000)).unwrap();
    let nonexistent = VersionedAccountCargo {
        state: AccountCargoHeader::known_uncreated(owner(299)),
        revision: 0,
    };
    assert_eq!(
        store.load_account_cargo(owner(299)),
        Err(StoreError::Unavailable)
    );
    assert_eq!(
        store.open_account_cargo(cargo_request(&row, nonexistent)),
        Err(StoreError::Unavailable.into())
    );
    assert_eq!(store.load(owner(299), id(3999)).unwrap(), row);
    println!("MYSQL84_V1_CARGO_VERSION_GUARD_PASS");
}

/// Must use a separate freshly initialized fixture_v2.sql, not an existing
/// v1 database, and explicit marker/password/socket from that disposable run.
#[test]
#[ignore = "requires fresh explicitly authorized synthetic MySQL 8.4 schema v2 fixture"]
fn mysql84_v2_account_cargo_atomic_contract() {
    use dof100_domain::AccountCargoError;
    let rules = rules();
    let quests = quests();
    let marker = marker_from_env();
    let store = MysqlCharacterRepository::open(config_v2(1, marker), &rules, &quests).unwrap();
    let other = MysqlCharacterRepository::open(config_v2(1, marker), &rules, &quests).unwrap();
    assert!(matches!(
        MysqlCharacterRepository::open(config(1, marker), &rules, &quests),
        Err(StoreError::Unavailable)
    ));
    let mut wrong = marker;
    wrong[0] ^= 1;
    assert!(matches!(
        MysqlCharacterRepository::open(config_v2(1, wrong), &rules, &quests),
        Err(StoreError::Unavailable)
    ));
    assert!(matches!(
        MysqlCharacterRepository::open(config_v2(2, marker), &rules, &quests),
        Err(StoreError::Unavailable)
    ));

    // Runtime user has no account-header INSERT privilege. A role may exist
    // without a known cargo header; it is never inferred as uncreated.
    let mut fixture = store.connect_verified().unwrap();
    assert!(
        fixture
            .exec_drop(
                "INSERT INTO dof100_rust_account_cargo VALUES (?,?,?)",
                (199_u64, 0_u64, 0_u16)
            )
            .is_err()
    );
    drop(fixture);
    let unknown = store.create(cargo_role(2999, 199, 60, 100000)).unwrap();
    let nonexistent = VersionedAccountCargo {
        state: AccountCargoHeader::known_uncreated(owner(199)),
        revision: 0,
    };
    assert_eq!(
        store.load_account_cargo(owner(199)),
        Err(StoreError::NotFound)
    );
    assert_eq!(
        store.open_account_cargo(cargo_request(&unknown, nonexistent)),
        Err(StoreError::NotFound.into())
    );
    assert_eq!(reread(&store, &unknown), unknown);

    let cargo = store.load_account_cargo(owner(100)).unwrap();
    let outsider = store.load_account_cargo(owner(101)).unwrap();
    let row = store
        .create(cargo_role(2000, 100, 100, i32::MAX as u64))
        .unwrap();
    assert_eq!((cargo.state.capacity(), cargo.revision), (0, 0));
    assert_eq!(
        store.open_account_cargo(cargo_request(&row, outsider)),
        Err(StoreError::NotFound.into())
    );
    let mut forged = cargo_request(&row, outsider);
    forged.character.owner = owner(101);
    assert_eq!(
        store.open_account_cargo(forged),
        Err(StoreError::NotFound.into())
    );
    let mut stale_role = cargo_request(&row, cargo);
    stale_role.character.revision = 1;
    assert_eq!(
        store.open_account_cargo(stale_role),
        Err(StoreError::RevisionConflict.into())
    );
    let mut stale_cargo = cargo_request(&row, cargo);
    stale_cargo.cargo.revision = 1;
    assert_eq!(
        store.open_account_cargo(stale_cargo),
        Err(StoreError::RevisionConflict.into())
    );
    assert_eq!(reread(&store, &row), row);
    assert_eq!(store.load_account_cargo(owner(100)).unwrap(), cargo);
    let receipt = store
        .open_account_cargo(cargo_request(&row, cargo))
        .unwrap();
    assert_eq!(
        (receipt.character.state.gold(), receipt.character.revision),
        (i32::MAX as u64 - 100000, 1)
    );
    assert_eq!(
        (receipt.cargo.state.capacity(), receipt.cargo.revision),
        (1, 1)
    );
    assert_eq!(other.load_account_cargo(owner(100)).unwrap(), receipt.cargo);
    assert_eq!(reread(&other, &row), receipt.character);
    assert_eq!(
        store.open_account_cargo(cargo_request(&row, cargo)),
        Err(StoreError::RevisionConflict.into())
    );
    assert_eq!(
        store.open_account_cargo(cargo_request(&receipt.character, receipt.cargo)),
        Err(AccountCargoError::AlreadyOpened.into())
    );

    for (n, level, gold, error) in [
        (2100, 59, 100000, AccountCargoError::LevelTooLow),
        (2101, 60, 99999, AccountCargoError::InsufficientGold),
        (
            2102,
            60,
            i32::MAX as u64 + 1,
            AccountCargoError::GoldOutsideOriginalRange,
        ),
    ] {
        let row = store.create(cargo_role(n, 101, level, gold)).unwrap();
        assert_eq!(
            store.open_account_cargo(cargo_request(&row, outsider)),
            Err(error.into())
        );
        assert_eq!(reread(&store, &row), row);
        assert_eq!(store.load_account_cargo(owner(101)).unwrap(), outsider);
    }

    let header = store.load_account_cargo(owner(102)).unwrap();
    let row = store.create(cargo_role(2200, 102, 60, 100000)).unwrap();
    assert_eq!(header.revision, u64::MAX);
    assert_eq!(
        store.open_account_cargo(cargo_request(&row, header)),
        Err(StoreError::RevisionOverflow.into())
    );
    assert_eq!(reread(&store, &row), row);
    assert_eq!(store.load_account_cargo(owner(102)).unwrap(), header);

    let header = store.load_account_cargo(owner(103)).unwrap();
    let row = VersionedCharacter {
        state: cargo_role(2300, 103, 60, 100000),
        revision: u64::MAX,
    };
    let mut fixture = store.connect_verified().unwrap();
    seed(&mut fixture, &row, store.codec.encode(&row).unwrap());
    drop(fixture);
    assert_eq!(
        store.open_account_cargo(cargo_request(&row, header)),
        Err(StoreError::RevisionOverflow.into())
    );
    assert_eq!(reread(&store, &row), row);
    assert_eq!(store.load_account_cargo(owner(103)).unwrap(), header);

    let header = store.load_account_cargo(owner(104)).unwrap();
    let first = store.create(cargo_role(2400, 104, 60, 120000)).unwrap();
    let second = store.create(cargo_role(2401, 104, 60, 120000)).unwrap();
    let barrier = Barrier::new(2);
    let outcomes = std::thread::scope(|scope| {
        let a = scope.spawn(|| {
            barrier.wait();
            store.open_account_cargo(cargo_request(&first, header))
        });
        let b = scope.spawn(|| {
            barrier.wait();
            other.open_account_cargo(cargo_request(&second, header))
        });
        [a.join().unwrap(), b.join().unwrap()]
    });
    assert_eq!(outcomes.iter().filter(|r| r.is_ok()).count(), 1);
    assert_eq!(
        outcomes
            .iter()
            .filter(|r| **r == Err(StoreError::RevisionConflict.into()))
            .count(),
        1
    );
    let winner = outcomes.into_iter().find_map(Result::ok).unwrap();
    let a = reread(&store, &first);
    let b = reread(&store, &second);
    assert_eq!(a.state.gold() + b.state.gold(), 140000);
    assert_eq!(a.revision + b.revision, 1);
    assert_eq!(store.load_account_cargo(owner(104)).unwrap(), winner.cargo);
    let (observed, losing, old_loser) = if winner.character.state.id() == a.state.id() {
        (&a, &b, &second)
    } else {
        (&b, &a, &first)
    };
    assert_eq!(observed, &winner.character);
    assert_eq!(losing, old_loser);
    assert_eq!(
        store.open_account_cargo(cargo_request(losing, winner.cargo)),
        Err(AccountCargoError::AlreadyOpened.into())
    );

    let header = store.load_account_cargo(owner(105)).unwrap();
    let row = store.create(cargo_role(2500, 105, 60, 120000)).unwrap();
    let mut next = row.state.clone();
    next.credit_gold(5).unwrap();
    let barrier = Barrier::new(2);
    let (open, save) = std::thread::scope(|scope| {
        let a = scope.spawn(|| {
            barrier.wait();
            store.open_account_cargo(cargo_request(&row, header))
        });
        let b = scope.spawn(|| {
            barrier.wait();
            other.save(row.revision, next)
        });
        (a.join().unwrap(), b.join().unwrap())
    });
    let observed = reread(&store, &row);
    let cargo = store.load_account_cargo(owner(105)).unwrap();
    match (open, save) {
        (Ok(receipt), Err(StoreError::RevisionConflict)) => {
            assert_eq!((observed.state.gold(), observed.revision), (20000, 1));
            assert_eq!(observed, receipt.character);
            assert_eq!(cargo, receipt.cargo);
        }
        (Err(AccountCargoTransactionError::Store(StoreError::RevisionConflict)), Ok(saved)) => {
            assert_eq!((observed.state.gold(), observed.revision), (120005, 1));
            assert_eq!(observed, saved);
            assert_eq!(cargo, header);
        }
        unexpected => panic!("unexpected v2 concurrent outcome: {unexpected:?}"),
    }

    let header = store.load_account_cargo(owner(106)).unwrap();
    let mut native = cargo_role(2600, 106, 60, 100000);
    native
        .initialize_native_bag(NativeBagState::restore(0, vec![], [], [], nz(20)).unwrap())
        .unwrap();
    native
        .initialize_native_wear(NativeWearState::empty())
        .unwrap();
    let row = store.create(native).unwrap();
    let receipt = store
        .open_account_cargo(cargo_request(&row, header))
        .unwrap();
    let mut expected = row.state.clone();
    expected.spend_gold(100000).unwrap();
    assert_eq!(receipt.character.state, expected);
    assert_eq!(reread(&other, &row), receipt.character);

    let header = store.load_account_cargo(owner(108)).unwrap();
    let source = store.create(cargo_role(2800, 108, 60, 100)).unwrap();
    let target = store.create(cargo_role(2801, 108, 60, 0)).unwrap();
    let mut next = source.state.clone();
    next.credit_gold(5).unwrap();
    let source = store.save(source.revision, next).unwrap();
    let transfer = store
        .transfer_gold(gold_request(&source, &target, 10))
        .unwrap();
    assert_eq!(
        (
            transfer.source.state.gold(),
            transfer.source.revision,
            transfer.target.state.gold(),
            transfer.target.revision
        ),
        (95, 2, 10, 1)
    );
    assert_eq!(store.load_account_cargo(owner(108)).unwrap(), header);

    let already = store.load_account_cargo(owner(109)).unwrap();
    let row = store.create(cargo_role(2990, 109, 60, 100000)).unwrap();
    assert_eq!((already.state.capacity(), already.revision), (1, 1));
    assert_eq!(
        store.open_account_cargo(cargo_request(&row, already)),
        Err(AccountCargoError::AlreadyOpened.into())
    );
    assert_eq!(reread(&store, &row), row);

    // Fixture trigger rejects role UPDATE 2900. Account UPDATE is first.
    let header = store.load_account_cargo(owner(107)).unwrap();
    let row = store.create(cargo_role(2900, 107, 60, 130000)).unwrap();
    assert_eq!(
        store.open_account_cargo(cargo_request(&row, header)),
        Err(StoreError::Unavailable.into())
    );
    drop(store);
    drop(other);
    let reopened = MysqlCharacterRepository::open(config_v2(1, marker), &rules, &quests).unwrap();
    assert_eq!(reread(&reopened, &row), row);
    assert_eq!(reopened.load_account_cargo(owner(107)).unwrap(), header);
    println!("MYSQL84_V2_ACCOUNT_CARGO_CONTRACT_PASS");
}

#[test]
#[ignore = "requires actual restart of the same authorized synthetic v2 datadir after account cargo contract"]
fn mysql84_v2_account_cargo_restart_persistence() {
    let rules = rules();
    let quests = quests();
    let store =
        MysqlCharacterRepository::open(config_v2(1, marker_from_env()), &rules, &quests).unwrap();
    let header = store.load_account_cargo(owner(100)).unwrap();
    let row = store.load(owner(100), id(2000)).unwrap();
    assert_eq!(
        (
            header.state.capacity(),
            header.revision,
            row.state.gold(),
            row.revision
        ),
        (1, 1, i32::MAX as u64 - 100000, 1)
    );
    let header = store.load_account_cargo(owner(104)).unwrap();
    let a = store.load(owner(104), id(2400)).unwrap();
    let b = store.load(owner(104), id(2401)).unwrap();
    assert_eq!(
        (
            header.state.capacity(),
            header.revision,
            a.state.gold() + b.state.gold(),
            a.revision + b.revision
        ),
        (1, 1, 140000, 1)
    );
    let header = store.load_account_cargo(owner(105)).unwrap();
    let row = store.load(owner(105), id(2500)).unwrap();
    assert_eq!(row.revision, 1);
    assert!(matches!(
        (header.state.capacity(), header.revision, row.state.gold()),
        (1, 1, 20000) | (0, 0, 120005)
    ));
    let row = store.load(owner(106), id(2600)).unwrap();
    assert_eq!((row.state.gold(), row.revision), (0, 1));
    assert_eq!(row.state.native_bag().unwrap().next_instance(), nz(20));
    assert_eq!(row.state.native_wear(), Some(&NativeWearState::empty()));
    let header = store.load_account_cargo(owner(107)).unwrap();
    let row = store.load(owner(107), id(2900)).unwrap();
    assert_eq!(
        (
            header.state.capacity(),
            header.revision,
            row.state.gold(),
            row.revision
        ),
        (0, 0, 130000, 0)
    );
    println!("MYSQL84_V2_ACCOUNT_CARGO_RESTART_PASS");
}
