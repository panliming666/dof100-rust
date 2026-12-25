use dof100_domain::{AccountId, CharacterId, NativeRealmKey, native_adventure_gain_gold::*};
use dof100_storage::native_adventure_challenge_codec::*;
use std::{
    collections::{BTreeMap, BTreeSet},
    num::NonZeroU64,
};

fn codec(generation: u64) -> NativeAdventureChallengeCodec {
    NativeAdventureChallengeCodec::new(NonZeroU64::new(generation).unwrap())
}
fn scope(revision: u64) -> AdventureChallengeScope {
    AdventureChallengeScope {
        realm: NativeRealmKey::new(NonZeroU64::new(1).unwrap()),
        owner: AccountId::new(2).unwrap(),
        revision,
    }
}
// An explicit known field observation, not account genesis construction.
fn empty() -> ObservedChallengeLedger {
    ObservedChallengeLedger {
        counts: BTreeMap::new(),
        finished: BTreeMap::new(),
        claimed: BTreeSet::new(),
        distinct: BTreeMap::new(),
        daily_day: 0,
        daily_streak: 0,
        gathering_teams: BTreeMap::new(),
        gathering_week: 0,
        gathering_streak: 0,
    }
}
fn observed(
    account: AdventureChallengeScope,
    ledger: &ObservedChallengeLedger,
) -> CompleteChallengeObservation<'_> {
    CompleteChallengeObservation {
        scope: account,
        complete: true,
        ledger: Some(ledger),
    }
}
fn actual_oracle_before_card() -> ObservedChallengeLedger {
    // C# run51772274579 normalized before/after C46 challenge state.
    ObservedChallengeLedger {
        counts: BTreeMap::from([
            (54, 1),
            (55, 1),
            (56, 1),
            (61, 1),
            (62, 1),
            (63, 1),
            (64, 1),
            (65, 1),
        ]),
        ..empty()
    }
}
fn gold_fact(account: AdventureChallengeScope) -> ObservedDungeonGoldFact {
    ObservedDungeonGoldFact {
        scope: ChallengeGoldActorScope {
            account,
            role: CharacterId::new(4).unwrap(),
            role_revision: 5,
            selection_generation: NonZeroU64::new(6).unwrap(),
        },
        source: GoldFactSource::StoryCard {
            entry: NonZeroU64::new(7).unwrap(),
        },
        gold: 1038,
        original_credit_candidate_verified: true,
        unconsumed_receipt_observed: true,
        finished_at_seconds: None,
    }
}

// Independent standard CRC32 check for mutation fixtures. Not an authority.
fn crc(bytes: &[u8]) -> u32 {
    let mut value = !0u32;
    for &byte in bytes {
        value ^= u32::from(byte);
        for _ in 0..8 {
            value = if value & 1 != 0 {
                (value >> 1) ^ 0xedb88320
            } else {
                value >> 1
            };
        }
    }
    !value
}
fn recheck(bytes: &mut [u8]) {
    let end = bytes.len() - 4;
    let checksum = crc(&bytes[..end]);
    bytes[end..].copy_from_slice(&checksum.to_le_bytes());
}

#[test]
fn canonical_account_header_and_actual_normalized_ledger_roundtrip() {
    let account = scope(3);
    let original = actual_oracle_before_card();
    let codec = codec(9);
    let bytes = codec
        .encode_observed(observed(account, &original), account)
        .unwrap();
    assert_eq!(&bytes[..4], b"NAC1");
    assert_eq!(&bytes[4..6], &1u16.to_le_bytes());
    assert_eq!(&bytes[6..14], &9u64.to_le_bytes());
    assert_eq!(&bytes[14..22], &1u64.to_le_bytes());
    assert_eq!(&bytes[22..30], &2u64.to_le_bytes());
    assert_eq!(&bytes[30..38], &3u64.to_le_bytes());
    assert_eq!(&bytes[38..42], &((bytes.len() - 46) as u32).to_le_bytes());
    assert_eq!(&bytes[42..46], &8u32.to_le_bytes());
    assert_eq!(&bytes[46..50], &54i32.to_le_bytes());
    assert_eq!(
        &bytes[bytes.len() - 4..],
        &crc(&bytes[..bytes.len() - 4]).to_le_bytes()
    );
    let decoded = codec.decode(&bytes, account).unwrap();
    assert_eq!(decoded.scope(), account);
    assert_eq!(decoded.ledger(), &original);
    assert_eq!(decoded.canonical_bytes(), bytes);
    assert_eq!(
        codec
            .encode_observed(observed(account, &original), account)
            .unwrap(),
        bytes
    );
}

#[test]
fn every_non_gold_field_and_nonempty_nested_history_is_preserved() {
    let account = scope(3);
    let original = ObservedChallengeLedger {
        counts: BTreeMap::from([(-3, 7), (123, 5)]),
        finished: BTreeMap::from([(123, 123456)]),
        claimed: BTreeSet::from([123]),
        distinct: BTreeMap::from([(456, BTreeSet::from([-4, 7]))]),
        daily_day: 99,
        daily_streak: 3,
        gathering_teams: BTreeMap::from([(90, BTreeSet::from([4, 8]))]),
        gathering_week: 12,
        gathering_streak: 3,
    };
    let codec = codec(9);
    let bytes = codec
        .encode_observed(observed(account, &original), account)
        .unwrap();
    assert_eq!(codec.decode(&bytes, account).unwrap().ledger(), &original);
}

#[test]
fn actual_card_plan_prepares_only_uncommitted_scope_bound_successor() {
    let account = scope(3);
    let original = actual_oracle_before_card();
    let codec = codec(9);
    let bytes = codec
        .encode_observed(observed(account, &original), account)
        .unwrap();
    let decoded = codec.decode(&bytes, account).unwrap();
    let fact = gold_fact(account);
    let plan = plan_adventure_gain_gold(fact.scope, observed(account, &original), fact).unwrap();
    let ChallengeFieldPreparation::Changed(candidate) =
        codec.prepare_gain_gold(&decoded, &plan).unwrap()
    else {
        panic!("expected uncommitted candidate");
    };
    let mut after = original.clone();
    after.counts.extend([(58, 1038), (59, 1038), (60, 1038)]);
    assert_eq!(candidate.before(), &decoded);
    assert_eq!(candidate.after().scope(), scope(4));
    assert_eq!(candidate.after().ledger(), &after);
    assert_eq!(
        codec
            .decode(candidate.after().canonical_bytes(), scope(4))
            .unwrap(),
        *candidate.after()
    );
    assert_eq!(
        codec.decode(candidate.after().canonical_bytes(), account),
        Err(ChallengeCodecError::WrongScope)
    );
    // The old observation remains untouched. Receipt consumption and actual
    // account/role persistence are deliberately absent.
    assert_eq!(decoded.ledger(), &original);
    assert_eq!(decoded.canonical_bytes(), bytes);
    let mut foreign_before = original.clone();
    foreign_before.counts.insert(58, 1);
    let wrong_bytes = codec
        .encode_observed(observed(account, &foreign_before), account)
        .unwrap();
    let wrong = codec.decode(&wrong_bytes, account).unwrap();
    assert_eq!(
        codec.prepare_gain_gold(&wrong, &plan),
        Err(ChallengeCodecError::StaleCandidate)
    );
}

#[test]
fn unchanged_plan_has_no_next_revision_and_overflow_is_rejected() {
    let account = scope(u64::MAX);
    let codec = codec(9);
    let mut original = actual_oracle_before_card();
    for (id, goal) in GAIN_GOLD_RULES {
        original.counts.insert(id, goal);
        original.finished.insert(id, 1234 + id);
    }
    let raw = codec
        .encode_observed(observed(account, &original), account)
        .unwrap();
    let before = codec.decode(&raw, account).unwrap();
    let fact = gold_fact(account);
    let unchanged =
        plan_adventure_gain_gold(fact.scope, observed(account, &original), fact).unwrap();
    assert_eq!(
        codec.prepare_gain_gold(&before, &unchanged),
        Ok(ChallengeFieldPreparation::Unchanged(account))
    );
    let original = actual_oracle_before_card();
    let raw = codec
        .encode_observed(observed(account, &original), account)
        .unwrap();
    let before = codec.decode(&raw, account).unwrap();
    let changed = plan_adventure_gain_gold(fact.scope, observed(account, &original), fact).unwrap();
    assert_eq!(
        codec.prepare_gain_gold(&before, &changed),
        Err(ChallengeCodecError::RevisionOverflow)
    );
}

#[test]
fn missing_observation_is_not_empty_and_scope_generation_cannot_be_rebound() {
    let account = scope(3);
    let observed_empty = empty();
    let c = codec(9);
    let o = observed(account, &observed_empty);
    for unknown in [
        CompleteChallengeObservation {
            complete: false,
            ..o
        },
        CompleteChallengeObservation { ledger: None, ..o },
    ] {
        assert_eq!(
            c.encode_observed(unknown, account),
            Err(ChallengeCodecError::UnknownObservation)
        );
    }
    let bytes = c.encode_observed(o, account).unwrap();
    assert_eq!(c.decode(&bytes, account).unwrap().ledger(), &observed_empty);
    assert_eq!(
        codec(10).decode(&bytes, account),
        Err(ChallengeCodecError::WrongGeneration)
    );
    for foreign in [
        scope(4),
        AdventureChallengeScope {
            realm: NativeRealmKey::new(NonZeroU64::new(9).unwrap()),
            ..account
        },
        AdventureChallengeScope {
            owner: AccountId::new(9).unwrap(),
            ..account
        },
    ] {
        assert_eq!(
            c.decode(&bytes, foreign),
            Err(ChallengeCodecError::WrongScope)
        );
        assert_eq!(
            c.encode_observed(o, foreign),
            Err(ChallengeCodecError::WrongScope)
        );
    }
}

#[test]
fn corrupt_length_version_crc_and_missing_ninth_field_never_restore() {
    let account = scope(3);
    let c = codec(9);
    let raw = c
        .encode_observed(observed(account, &empty()), account)
        .unwrap();
    let mut tampered = raw.clone();
    tampered[42] ^= 1;
    assert_eq!(
        c.decode(&tampered, account),
        Err(ChallengeCodecError::Checksum)
    );
    let mut wrong = raw.clone();
    wrong[0] ^= 1;
    recheck(&mut wrong);
    assert_eq!(
        c.decode(&wrong, account),
        Err(ChallengeCodecError::WrongMagic)
    );
    let mut wrong = raw.clone();
    wrong[4] = 2;
    recheck(&mut wrong);
    assert_eq!(
        c.decode(&wrong, account),
        Err(ChallengeCodecError::WrongVersion)
    );
    let mut wrong = raw.clone();
    wrong[38] ^= 1;
    recheck(&mut wrong);
    assert_eq!(
        c.decode(&wrong, account),
        Err(ChallengeCodecError::InvalidLength)
    );
    assert_eq!(
        c.decode(&raw[..41], account),
        Err(ChallengeCodecError::InvalidLength)
    );

    // Recompute length/CRC after deleting the last i32 mandatory field.
    let mut short = raw.clone();
    let end = short.len() - 4;
    short.drain(end - 4..end);
    let body_len = (short.len() - 46) as u32;
    short[38..42].copy_from_slice(&body_len.to_le_bytes());
    recheck(&mut short);
    assert_eq!(
        c.decode(&short, account),
        Err(ChallengeCodecError::InvalidLength)
    );
    // Recompute length/CRC after appending unknown trailing data.
    let mut tail = raw.clone();
    let end = tail.len() - 4;
    tail.splice(end..end, [0u8]);
    let body_len = (tail.len() - 46) as u32;
    tail[38..42].copy_from_slice(&body_len.to_le_bytes());
    recheck(&mut tail);
    assert_eq!(
        c.decode(&tail, account),
        Err(ChallengeCodecError::InvalidLength)
    );
}

#[test]
fn duplicate_or_reordered_map_keys_and_nested_members_are_rejected_even_with_crc() {
    let account = scope(3);
    let c = codec(9);
    let simple = ObservedChallengeLedger {
        counts: BTreeMap::from([(3, 8), (5, 9)]),
        ..empty()
    };
    let bytes = c
        .encode_observed(observed(account, &simple), account)
        .unwrap();
    for key in [3i32, 2] {
        let mut wrong = bytes.clone();
        wrong[54..58].copy_from_slice(&key.to_le_bytes());
        recheck(&mut wrong);
        assert_eq!(
            c.decode(&wrong, account),
            Err(ChallengeCodecError::NonCanonical)
        );
    }
    let nested = ObservedChallengeLedger {
        distinct: BTreeMap::from([(7, BTreeSet::from([3, 5]))]),
        ..empty()
    };
    let bytes = c
        .encode_observed(observed(account, &nested), account)
        .unwrap();
    for member in [3i32, 2] {
        let mut wrong = bytes.clone();
        wrong[70..74].copy_from_slice(&member.to_le_bytes());
        recheck(&mut wrong);
        assert_eq!(
            c.decode(&wrong, account),
            Err(ChallengeCodecError::NonCanonical)
        );
    }
}

#[test]
fn resource_bounds_reject_large_containers_and_aggregate_payload() {
    let account = scope(3);
    let c = codec(9);
    let too_many = ObservedChallengeLedger {
        counts: (0..=MAX_CHALLENGE_CONTAINER_ROWS as i32)
            .map(|id| (id, 1))
            .collect(),
        ..empty()
    };
    assert_eq!(
        c.encode_observed(observed(account, &too_many), account),
        Err(ChallengeCodecError::ContainerLimit)
    );
    let nested = ObservedChallengeLedger {
        gathering_teams: BTreeMap::from([(1, (0..=MAX_CHALLENGE_CONTAINER_ROWS as i32).collect())]),
        ..empty()
    };
    assert_eq!(
        c.encode_observed(observed(account, &nested), account),
        Err(ChallengeCodecError::ContainerLimit)
    );
    let aggregate = ObservedChallengeLedger {
        counts: (0..MAX_CHALLENGE_CONTAINER_ROWS as i32)
            .map(|id| (id, 1))
            .collect(),
        finished: (0..MAX_CHALLENGE_CONTAINER_ROWS as i32)
            .map(|id| (id, 1))
            .collect(),
        ..empty()
    };
    assert_eq!(
        c.encode_observed(observed(account, &aggregate), account),
        Err(ChallengeCodecError::Oversized)
    );
    let oversized = vec![0; MAX_NATIVE_CHALLENGE_BYTES + 1];
    assert_eq!(
        c.decode(&oversized, account),
        Err(ChallengeCodecError::Oversized)
    );
    let mut bytes = c
        .encode_observed(observed(account, &empty()), account)
        .unwrap();
    bytes[42..46].copy_from_slice(&((MAX_CHALLENGE_CONTAINER_ROWS + 1) as u32).to_le_bytes());
    recheck(&mut bytes);
    assert_eq!(
        c.decode(&bytes, account),
        Err(ChallengeCodecError::ContainerLimit)
    );
}
