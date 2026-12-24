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
