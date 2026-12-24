use dof100_domain::{
    AccountId, Character, CharacterId, InventoryRules, QuestCatalog,
    native_faction_question::AnswerState,
    native_faction_state::{NativeFactionSnapshot, NativeFactionState},
};
use dof100_storage::{
    CharacterRepository, MemoryCharacterRepository, SnapshotCodec, SnapshotError, StoreError,
    VersionedCharacter,
};
use std::num::NonZeroU64;

// Byte fixture of the exact pre-change V4 layout: empty role "A", owner 2,
// character 1, revision 3 and rule generation 1; original CRC32.
const ORIGINAL_V4: &[u8] = &[
    0x44, 0x52, 0x53, 0x54, 0x04, 0x00, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x03, 0x00,
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x02, 0x00,
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x01,
    0x00, 0x00, 0x00, 0x41, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x40, 0xe3, 0xb2, 0xe7,
];

fn role() -> Character {
    Character::new(
        CharacterId::new(1).unwrap(),
        AccountId::new(2).unwrap(),
        "A".into(),
    )
    .unwrap()
}

fn facts() -> NativeFactionSnapshot {
    NativeFactionSnapshot {
        owner: AccountId::new(2).unwrap(),
        character: CharacterId::new(1).unwrap(),
        job: 0,
        grow_type: 1,
        accepted: vec![3868, 700],
        completed: vec![3867, 600],
        prior_choice: Some(3870),
        question_3868: AnswerState {
            answer: Some(1),
            ready: true,
        },
        question_3869: AnswerState {
            answer: None,
            ready: false,
        },
    }
}

fn initialized() -> Character {
    let mut state = role();
    state
        .initialize_native_faction(NativeFactionState::restore(facts()).unwrap())
        .unwrap();
    state
}

fn rules() -> InventoryRules {
    InventoryRules::new(1, []).unwrap()
}

fn recheck(bytes: &mut Vec<u8>) {
    bytes.truncate(bytes.len() - 4);
    let mut crc = !0_u32;
    for &b in bytes.iter() {
        crc ^= u32::from(b);
        for _ in 0..8 {
            crc = (crc >> 1) ^ (0xedb8_8320 & 0u32.wrapping_sub(crc & 1));
        }
    }
    bytes.extend_from_slice(&(!crc).to_le_bytes());
}

#[test]
fn none_exact_original_v4_bytes_and_v1_to_v4_decode_without_native_state() {
    let rules = rules();
    let quests = QuestCatalog::new([]).unwrap();
    let codec = SnapshotCodec::new(NonZeroU64::MIN, &rules, &quests);
    let row = VersionedCharacter {
        state: role(),
        revision: 3,
    };
    assert_eq!(codec.encode(&row).unwrap().as_slice(), ORIGINAL_V4);
    assert_eq!(codec.decode(ORIGINAL_V4).unwrap(), row);
    for version in 1_u16..=4 {
        let mut old = ORIGINAL_V4.to_vec();
        let n = usize::from(4 - version);
        let end = old.len() - 4;
        old.drain(end - n..end);
        old[4..6].copy_from_slice(&version.to_le_bytes());
        recheck(&mut old);
        let decoded = codec.decode(&old).unwrap();
        assert_eq!(decoded, row);
        assert_eq!(decoded.state.native_faction(), None);
        assert_eq!(codec.encode(&decoded).unwrap().as_slice(), ORIGINAL_V4);
    }
}

#[test]
fn v5_only_when_explicit_some_and_v4_prefix_unchanged() {
    let rules = rules();
    let quests = QuestCatalog::new([]).unwrap();
    let codec = SnapshotCodec::new(NonZeroU64::MIN, &rules, &quests);
    let row = VersionedCharacter {
        state: initialized(),
        revision: 3,
    };
    let bytes = codec.encode(&row).unwrap();
    assert_eq!(&bytes[4..6], &5_u16.to_le_bytes());
    let start = ORIGINAL_V4.len() - 4;
    assert_eq!(&bytes[6..start], &ORIGINAL_V4[6..start]);
    let restored = codec.decode(&bytes).unwrap();
    assert_eq!(restored, row);
    assert_eq!(
        restored.state.native_faction().unwrap().snapshot(),
        &facts()
    );
    assert_eq!(codec.encode(&restored).unwrap(), bytes);
}

#[test]
fn v5_crc_tags_counts_duplicate_ids_invalid_choices_and_trailing_rejected() {
    let rules = rules();
    let quests = QuestCatalog::new([]).unwrap();
    let codec = SnapshotCodec::new(NonZeroU64::MIN, &rules, &quests);
    let row = VersionedCharacter {
        state: initialized(),
        revision: 3,
    };
    let bytes = codec.encode(&row).unwrap();
    let start = ORIGINAL_V4.len() - 4;
    // Tail fixed fixture: tag/job/grow, two counted vectors (2 IDs each),
    // present choice, first present answer+ready, second absent answer+ready.
    assert_eq!(bytes.len(), start + 27 + 4);
    let mut corrupt = bytes.clone();
    corrupt[start + 1] ^= 1;
    assert_eq!(codec.decode(&corrupt), Err(SnapshotError::ChecksumMismatch));
    for (offset, invalid) in [
        (0, 0),
        (0, 2),
        (1, 16),
        (19, 2),
        (22, 2),
        (23, 3),
        (24, 2),
        (25, 2),
        (26, 2),
    ] {
        let mut bad = bytes.clone();
        bad[start + offset] = invalid;
        recheck(&mut bad);
        assert_eq!(codec.decode(&bad), Err(SnapshotError::InvalidState));
    }
    for (offset, invalid) in [(7, 0_u16), (7, 30000), (9, 3868), (17, 3867), (20, 3868)] {
        let mut bad = bytes.clone();
        bad[start + offset..start + offset + 2].copy_from_slice(&invalid.to_le_bytes());
        recheck(&mut bad);
        assert_eq!(codec.decode(&bad), Err(SnapshotError::InvalidState));
    }
    let mut count = bytes.clone();
    count[start + 3..start + 7].copy_from_slice(&u32::MAX.to_le_bytes());
    recheck(&mut count);
    assert_eq!(codec.decode(&count), Err(SnapshotError::Truncated));
    let mut bounded = bytes[..start + 7].to_vec();
    bounded[start + 3..start + 7].copy_from_slice(&30000_u32.to_le_bytes());
    bounded.resize(start + 7 + 60000 + 4, 0);
    recheck(&mut bounded);
    assert_eq!(codec.decode(&bounded), Err(SnapshotError::InvalidState));
    let mut truncated = bytes.clone();
    truncated.remove(bytes.len() - 5);
    recheck(&mut truncated);
    assert_eq!(codec.decode(&truncated), Err(SnapshotError::Truncated));
    let mut trailing = bytes.clone();
    trailing.insert(bytes.len() - 4, 1);
    recheck(&mut trailing);
    assert_eq!(codec.decode(&trailing), Err(SnapshotError::TrailingData));
}

#[test]
fn memory_cas_initialization_then_ordinary_asset_write_cannot_erase_or_change() {
    let store = MemoryCharacterRepository::default();
    let before = store.create(role()).unwrap();
    assert_eq!(before.state.native_faction(), None);
    let seeded = store.save(before.revision, initialized()).unwrap();
    assert_eq!(seeded.state.native_faction().unwrap().snapshot(), &facts());
    assert_eq!(
        store.save(seeded.revision, role()),
        Err(StoreError::NativeStateWouldBeLost)
    );
    let mut wrong = role();
    wrong
        .initialize_native_faction(
            NativeFactionState::restore(NativeFactionSnapshot { job: 1, ..facts() }).unwrap(),
        )
        .unwrap();
    assert_eq!(
        store.save(seeded.revision, wrong),
        Err(StoreError::NativeStateWouldBeLost)
    );
    assert_eq!(store.load(role().owner(), role().id()).unwrap(), seeded);
    let mut ordinary = seeded.state.clone();
    ordinary.credit_gold(7).unwrap();
    let updated = store.save(seeded.revision, ordinary).unwrap();
    assert_eq!(updated.state.gold(), 7);
    assert_eq!(
        updated.state.native_faction(),
        seeded.state.native_faction()
    );
    assert_eq!(
        store.save(seeded.revision, seeded.state),
        Err(StoreError::RevisionConflict)
    );
}

#[cfg(unix)]
#[test]
fn snapshot_file_reopen_retains_exact_native_facts_and_refuses_erase() {
    use dof100_storage::SnapshotFileRepository;
    use std::{
        fs,
        time::{SystemTime, UNIX_EPOCH},
    };
    let path = std::env::temp_dir().join(format!(
        "dof100-faction-v5-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir(&path).unwrap();
    let rules = rules();
    let quests = QuestCatalog::new([]).unwrap();
    let codec = || SnapshotCodec::new(NonZeroU64::MIN, &rules, &quests);
    let store = SnapshotFileRepository::create(&path, codec()).unwrap();
    let row = store.create(initialized()).unwrap();
    drop(store);
    let reopened = SnapshotFileRepository::open(&path, codec()).unwrap();
    assert_eq!(reopened.load(role().owner(), role().id()).unwrap(), row);
    assert_eq!(
        reopened.save(row.revision, role()),
        Err(StoreError::NativeStateWouldBeLost)
    );
    assert_eq!(reopened.load(role().owner(), role().id()).unwrap(), row);
    drop(reopened);
    fs::remove_dir_all(path).unwrap();
}
