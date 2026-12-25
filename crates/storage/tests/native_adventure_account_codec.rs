use dof100_domain::{
    AccountId, CharacterId, NativeRealmKey, native_adventure_gain_gold::*,
    native_adventure_progress::*,
};
use dof100_storage::{
    native_adventure_account_codec::*, native_adventure_challenge_codec::ChallengeCodecError,
};
use std::{
    collections::{BTreeMap, BTreeSet},
    num::NonZeroU64,
};

fn generation() -> NonZeroU64 {
    NonZeroU64::new(1).unwrap()
}
fn entry() -> NonZeroU64 {
    NonZeroU64::new(17).unwrap()
}
fn scope() -> AdventureChallengeScope {
    AdventureChallengeScope {
        realm: NativeRealmKey::new(NonZeroU64::new(1).unwrap()),
        owner: AccountId::new(2).unwrap(),
        revision: 3,
    }
}
fn actor() -> ChallengeGoldActorScope {
    ChallengeGoldActorScope {
        account: scope(),
        role: CharacterId::new(9).unwrap(),
        role_revision: 5,
        selection_generation: NonZeroU64::new(6).unwrap(),
    }
}
fn progress() -> ObservedAdventureProgressFields {
    ObservedAdventureProgressFields {
        retired: 0,
        extra: 0,
        redeemed: 0,
        capsule: 0,
        settled: 0,
        crystals: 0,
        glory: 0,
        coins: 0,
        materials: ObservedAdventureMaterials {
            event_ticket: 0,
            special_ticket: 0,
            ticket: 0,
            gem: 0,
            other_gem: 0,
            undying: 0,
            compass_a: 0,
            compass_s: 0,
            compass_ss: 0,
            compass_sss: 0,
            festival: ObservedFestivalMaterials {
                leaves: 0,
                opal: 0,
                emerald: 0,
                topaz: 0,
                sapphire: 0,
                ruby: 0,
                amethyst: 0,
                diamond: 0,
                danjin_coin: 0,
                pixel_pieces: 0,
                anniversary_seals: 0,
                chaos_seals: 0,
                panda_coin: 0,
                bamboo_coin: 0,
                jar_fragment: 0,
                sanctuary_mark: 0,
                destiny_owned: 0,
                world_tree_fruit: 0,
                neo_essence: 0,
                neo_fragments: 0,
            },
        },
    }
}
fn retained() -> ObservedAdventureRetainedFields {
    // Actual isolated C# pre-C46 *normalized* observed values.
    // The AradState string remains entirely opaque to this codec.
    ObservedAdventureRetainedFields {
        display: ObservedNullField::Null,
        purchases: ObservedNullField::Null,
        mastery_by_character: ObservedNullField::Null,
        weekly_dungeons: ObservedNullField::Null,
        palace_purchases: ObservedNullField::Null,
        expedition: ObservedNullField::Null,
        emotes: ObservedNullField::Null,
        festival_raid_wins: ObservedNullField::Null,
        recommended_wins: ObservedNullField::Null,
        epic_pieces: ObservedNullField::Null,
        capsule_week: 461,
        month: 202612,
        login_day: 739974,
        login_days: 1,
        created_date: 0,
        featured_challenge: 0,
        revelation_week: -1,
        revelation_rewards: 0,
        song_earned: 0,
        revelation_entries: -1,
        tree_quests: 0,
        sanctuary_quests: 0,
        sanctuary_day: -1,
        sanctuary_entries: 0,
        sanctuary_kills: 0,
        neo_quests: 0,
        arad_state: r#"{"Roster":{"Heroes":[{"Id":1,"Job":9,"Grow":1,"Grade":5,"Exp":0,"RewardLevel":0,"BasePower":16}],"Mercenaries":[],"Presets":[],"Capsules":0,"LastGoldDay":-1,"LoginPartialDay":-1,"LoginPaid":0,"NextId":1},"Current":null,"ActivePlayer":0,"Campaign":{"Day":20812,"Week":2973,"Best":{},"DailyAttributes":{"1":[5,18,23],"2":[10,19,23],"3":[4,17,22],"4":[3,18,20],"5":[12,16,23],"6":[6,18,20],"7":[13,19,20],"8":[1,17,22],"30001":[2,18,20],"30002":[11,16,23],"30003":[13,18,23],"30004":[2,17,21],"30005":[7,18,21],"30006":[4,16,21],"30007":[9,17,22,16,4],"30008":[3,17,21],"30009":[11,19,20],"30010":[13,15,20],"30011":[2,16,20],"30012":[13,17,20],"30013":[8,16,23],"30014":[13,19,20,22,10]},"LimitClears":0,"LimitDungeon":0,"LimitRegion":6,"SessionCoins":0,"LastCleared":0,"ConquerArea":0,"Cleared":[],"SettledConquests":[],"Claims":{},"Formation":{"1":58,"2":0},"RestCount":{},"RestUntil":{},"Runs":[]},"Gabriel":{"Day":739974,"Opens":0,"Item":0,"Sold":false},"Skills":[0,0,0,0],"ConnectDay":-1,"TutorialGift":false,"Recruited":false,"FirstAdventure":0}"#.to_owned(),
        elite_state: r#""#.to_owned(),
        song_week: r#""#.to_owned(),
        hope_album_week: r#""#.to_owned(),
        record: ObservedAdventureRecord {
            recommended: 0,
            fiend: 0,
            prey: 0,
            sirocco: 0,
            ozma: 0,
        },
        journey_dismantled: 0,
    }
}
fn challenge() -> ObservedChallengeLedger {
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
fn observation<'a>(
    p: &'a ObservedAdventureProgressFields,
    r: &'a ObservedAdventureRetainedFields,
    ch: &'a ObservedChallengeLedger,
) -> CompleteAdventureAccountObservation<'a> {
    CompleteAdventureAccountObservation {
        scope: scope(),
        complete: true,
        source_period_normalized: true,
        progress: Some(p),
        retained: Some(r),
        challenge: CompleteChallengeObservation {
            scope: scope(),
            complete: true,
            ledger: Some(ch),
        },
    }
}
fn codec() -> NativeAdventureAccountCodec {
    NativeAdventureAccountCodec::new(generation())
}
fn before() -> ValidatedAdventureAccount {
    let bytes = codec()
        .encode_observed(scope(), observation(&progress(), &retained(), &challenge()))
        .unwrap();
    codec().decode(&bytes, scope()).unwrap()
}
fn fact() -> ObservedDungeonGoldFact {
    ObservedDungeonGoldFact {
        scope: actor(),
        source: GoldFactSource::StoryCard { entry: entry() },
        gold: 975,
        original_credit_candidate_verified: true,
        unconsumed_receipt_observed: true,
        finished_at_seconds: None,
    }
}

#[test]
fn actual_observed_42_field_roundtrip_and_same_nested_scope() {
    let b = before();
    assert_eq!(b.scope(), scope());
    assert_eq!(b.progress(), &progress());
    assert_eq!(b.retained(), &retained());
    assert_eq!(b.challenge().scope(), scope());
    assert_eq!(b.challenge().ledger(), &challenge());
    assert_eq!(
        b.canonical_bytes(),
        codec()
            .encode_observed(
                scope(),
                observation(b.progress(), b.retained(), b.challenge().ledger())
            )
            .unwrap()
    );
    assert_eq!(codec().decode(b.canonical_bytes(), scope()).unwrap(), b);
}

#[test]
fn actual_card975_only_nested_challenge_changed_other41_exact() {
    let b = before();
    let original = b.canonical_bytes().to_vec();
    let AdventureCardPreparation::Changed(prepared) = codec()
        .prepare_card_challenge(&b, actor(), entry(), fact(), true)
        .unwrap()
    else {
        panic!("ordinary card should plan changed challenge");
    };
    assert_eq!(prepared.before(), &b);
    assert_eq!(prepared.actor(), actor());
    assert_eq!(prepared.entry(), entry());
    let after = prepared.after();
    let next = AdventureChallengeScope {
        revision: 4,
        ..scope()
    };
    assert_eq!(after.scope(), next);
    assert_eq!(after.challenge().scope(), next);
    assert_eq!(after.progress(), b.progress());
    assert_eq!(after.retained(), b.retained());
    let mut expected = challenge();
    expected.counts.extend([(58, 975), (59, 975), (60, 975)]);
    assert_eq!(after.challenge().ledger(), &expected);
    assert_eq!(
        codec().decode(after.canonical_bytes(), next).unwrap(),
        *after
    );
    assert_eq!(b.canonical_bytes(), original);
    assert_eq!(
        codec().prepare_card_challenge(after, actor(), entry(), fact(), true),
        Err(AdventureAccountCodecError::WrongScope)
    );
}

#[test]
fn challenge_already_finished_has_no_account_revision_advance() {
    let mut c = challenge();
    c.finished.extend([(58, 1), (59, 2), (60, 3)]);
    let bytes = codec()
        .encode_observed(scope(), observation(&progress(), &retained(), &c))
        .unwrap();
    let b = codec().decode(&bytes, scope()).unwrap();
    assert_eq!(
        codec().prepare_card_challenge(&b, actor(), entry(), fact(), true),
        Ok(AdventureCardPreparation::Unchanged(scope()))
    );
}

#[test]
fn wrong_entry_actor_source_receipt_or_inactive_evidence_rejected() {
    use AdventureAccountCodecError as E;
    let b = before();
    let f = fact();
    assert_eq!(
        codec().prepare_card_challenge(&b, actor(), NonZeroU64::new(18).unwrap(), f, true),
        Err(E::UnsupportedCard)
    );
    for source in [
        GoldFactSource::ExplicitQuestHandIn,
        GoldFactSource::Unknown,
        GoldFactSource::GroundPickup {
            entry: entry(),
            drop_key: 1,
        },
    ] {
        assert_eq!(
            codec().prepare_card_challenge(
                &b,
                actor(),
                entry(),
                ObservedDungeonGoldFact { source, ..f },
                true
            ),
            Err(E::UnsupportedCard)
        );
    }
    assert_eq!(
        codec().prepare_card_challenge(&b, actor(), entry(), f, false),
        Err(E::UnverifiedOrdinaryEffects)
    );
    assert_eq!(
        codec().prepare_card_challenge(
            &b,
            actor(),
            entry(),
            ObservedDungeonGoldFact {
                unconsumed_receipt_observed: false,
                ..f
            },
            true
        ),
        Err(E::GoldPlan(GainGoldPlanError::UnverifiedReceipt))
    );
    assert_eq!(
        codec().prepare_card_challenge(
            &b,
            actor(),
            entry(),
            ObservedDungeonGoldFact {
                original_credit_candidate_verified: false,
                ..f
            },
            true
        ),
        Err(E::GoldPlan(GainGoldPlanError::UnverifiedReceipt))
    );
    assert_eq!(
        codec().prepare_card_challenge(
            &b,
            ChallengeGoldActorScope {
                role_revision: 99,
                ..actor()
            },
            entry(),
            f,
            true
        ),
        Err(E::WrongScope)
    );
    assert_eq!(
        NativeAdventureAccountCodec::new(NonZeroU64::new(2).unwrap()).prepare_card_challenge(
            &b,
            actor(),
            entry(),
            f,
            true
        ),
        Err(E::WrongGeneration)
    );
}

#[test]
fn unknown_or_unsupported_observations_never_default_to_null() {
    use AdventureAccountCodecError as E;
    let p = progress();
    let r = retained();
    let c = challenge();
    let o = observation(&p, &r, &c);
    let encode = |x| codec().encode_observed(scope(), x);
    assert_eq!(
        encode(CompleteAdventureAccountObservation {
            complete: false,
            ..o
        }),
        Err(E::UnknownObservation)
    );
    assert_eq!(
        encode(CompleteAdventureAccountObservation {
            source_period_normalized: false,
            ..o
        }),
        Err(E::UnnormalizedPeriod)
    );
    assert_eq!(
        encode(CompleteAdventureAccountObservation {
            progress: None,
            ..o
        }),
        Err(E::UnknownObservation)
    );
    assert_eq!(
        encode(CompleteAdventureAccountObservation {
            retained: None,
            ..o
        }),
        Err(E::UnknownObservation)
    );
    assert_eq!(
        encode(CompleteAdventureAccountObservation {
            challenge: CompleteChallengeObservation {
                ledger: None,
                ..o.challenge
            },
            ..o
        }),
        Err(E::Challenge(ChallengeCodecError::UnknownObservation))
    );
    fn check(
        p: &ObservedAdventureProgressFields,
        r: &ObservedAdventureRetainedFields,
        c: &ObservedChallengeLedger,
        v: ObservedNullField,
        e: E,
    ) {
        let base = codec();
        let mut changed = r.clone();
        changed.display = v;
        assert_eq!(
            base.encode_observed(scope(), observation(p, &changed, c)),
            Err(e)
        );
        changed.display = ObservedNullField::Null;
        changed.purchases = v;
        assert_eq!(
            base.encode_observed(scope(), observation(p, &changed, c)),
            Err(e)
        );
        changed.purchases = ObservedNullField::Null;
        changed.mastery_by_character = v;
        assert_eq!(
            base.encode_observed(scope(), observation(p, &changed, c)),
            Err(e)
        );
        changed.mastery_by_character = ObservedNullField::Null;
        changed.weekly_dungeons = v;
        assert_eq!(
            base.encode_observed(scope(), observation(p, &changed, c)),
            Err(e)
        );
        changed.weekly_dungeons = ObservedNullField::Null;
        changed.palace_purchases = v;
        assert_eq!(
            base.encode_observed(scope(), observation(p, &changed, c)),
            Err(e)
        );
        changed.palace_purchases = ObservedNullField::Null;
        changed.expedition = v;
        assert_eq!(
            base.encode_observed(scope(), observation(p, &changed, c)),
            Err(e)
        );
        changed.expedition = ObservedNullField::Null;
        changed.emotes = v;
        assert_eq!(
            base.encode_observed(scope(), observation(p, &changed, c)),
            Err(e)
        );
        changed.emotes = ObservedNullField::Null;
        changed.festival_raid_wins = v;
        assert_eq!(
            base.encode_observed(scope(), observation(p, &changed, c)),
            Err(e)
        );
        changed.festival_raid_wins = ObservedNullField::Null;
        changed.recommended_wins = v;
        assert_eq!(
            base.encode_observed(scope(), observation(p, &changed, c)),
            Err(e)
        );
        changed.recommended_wins = ObservedNullField::Null;
        changed.epic_pieces = v;
        assert_eq!(
            base.encode_observed(scope(), observation(p, &changed, c)),
            Err(e)
        );
        changed.epic_pieces = ObservedNullField::Null;
        assert_eq!(&changed, r);
    }
    check(
        &p,
        &r,
        &c,
        ObservedNullField::Missing,
        E::UnknownObservation,
    );
    check(
        &p,
        &r,
        &c,
        ObservedNullField::NonNull,
        E::UnsupportedCollection,
    );
}

#[test]
fn bounds_corruption_scope_and_nested_revision_fail_closed() {
    use AdventureAccountCodecError as E;
    let p = progress();
    let mut r = retained();
    let c = challenge();
    r.arad_state = "a".repeat(MAX_ADVENTURE_OPAQUE_BYTES + 1);
    assert_eq!(
        codec().encode_observed(scope(), observation(&p, &r, &c)),
        Err(E::Oversized)
    );
    r.arad_state = "a".repeat(MAX_ADVENTURE_OPAQUE_BYTES);
    r.elite_state = "b".repeat(MAX_ADVENTURE_OPAQUE_BYTES);
    assert_eq!(
        codec().encode_observed(scope(), observation(&p, &r, &c)),
        Err(E::Oversized)
    );
    let invalid = vec![0; MAX_NATIVE_ADVENTURE_ACCOUNT_BYTES + 1];
    assert_eq!(codec().decode(&invalid, scope()), Err(E::Oversized));
    let b = before();
    let bytes = b.canonical_bytes();
    let stale = AdventureChallengeScope {
        revision: 2,
        ..scope()
    };
    assert_eq!(codec().decode(bytes, stale), Err(E::WrongScope));
    assert_eq!(
        codec().decode(
            bytes,
            AdventureChallengeScope {
                owner: AccountId::new(9).unwrap(),
                ..scope()
            }
        ),
        Err(E::WrongScope)
    );
    assert_eq!(
        codec().decode(
            bytes,
            AdventureChallengeScope {
                realm: NativeRealmKey::new(NonZeroU64::new(9).unwrap()),
                ..scope()
            }
        ),
        Err(E::WrongScope)
    );
    assert_eq!(
        NativeAdventureAccountCodec::new(NonZeroU64::new(2).unwrap()).decode(bytes, scope()),
        Err(E::WrongGeneration)
    );
    let mut corrupt = bytes.to_vec();
    corrupt[70] ^= 1;
    assert_eq!(codec().decode(&corrupt, scope()), Err(E::Checksum));
    assert!(codec().decode(&bytes[..bytes.len() - 1], scope()).is_err());
    let mut trailing = bytes.to_vec();
    trailing.push(0);
    assert!(codec().decode(&trailing, scope()).is_err());
    let r = retained();
    let o = observation(&p, &r, &c);
    assert_eq!(
        codec().encode_observed(
            scope(),
            CompleteAdventureAccountObservation {
                challenge: CompleteChallengeObservation {
                    scope: stale,
                    ..o.challenge
                },
                ..o
            }
        ),
        Err(E::WrongScope)
    );
}

#[test]
fn complete_nonzero_history_preserves_every_supported_field() {
    let mut p = progress();
    let mut r = retained();
    let mut c = challenge();
    // Independent synthetic field witnesses, not an account initializer.
    p.retired = 11;
    p.extra = 12;
    p.redeemed = 13;
    p.capsule = 14;
    p.settled = 15;
    p.crystals = 17;
    p.glory = 18;
    p.coins = 19;
    p.materials.event_ticket = 31;
    p.materials.special_ticket = 32;
    p.materials.ticket = 33;
    p.materials.gem = 34;
    p.materials.other_gem = 35;
    p.materials.undying = 36;
    p.materials.compass_a = 37;
    p.materials.compass_s = 38;
    p.materials.compass_ss = 39;
    p.materials.compass_sss = 40;
    p.materials.festival.leaves = 41;
    p.materials.festival.opal = 42;
    p.materials.festival.emerald = 43;
    p.materials.festival.topaz = 44;
    p.materials.festival.sapphire = 45;
    p.materials.festival.ruby = 46;
    p.materials.festival.amethyst = 47;
    p.materials.festival.diamond = 48;
    p.materials.festival.danjin_coin = 49;
    p.materials.festival.pixel_pieces = 50;
    p.materials.festival.anniversary_seals = 51;
    p.materials.festival.chaos_seals = 52;
    p.materials.festival.panda_coin = 53;
    p.materials.festival.bamboo_coin = 54;
    p.materials.festival.jar_fragment = 55;
    p.materials.festival.sanctuary_mark = 56;
    p.materials.festival.destiny_owned = 57;
    p.materials.festival.world_tree_fruit = 58;
    p.materials.festival.neo_essence = 59;
    p.materials.festival.neo_fragments = 60;
    r.capsule_week = -8;
    r.month = -7;
    r.login_day = -6;
    r.login_days = -5;
    r.created_date = -4;
    r.featured_challenge = -3;
    r.revelation_week = -2;
    r.revelation_rewards = -1;
    r.song_earned = 0;
    r.revelation_entries = 1;
    r.tree_quests = 2;
    r.sanctuary_quests = 3;
    r.sanctuary_day = 4;
    r.sanctuary_entries = 5;
    r.sanctuary_kills = 6;
    r.neo_quests = 7;
    r.record.recommended = 71;
    r.record.fiend = 72;
    r.record.prey = 73;
    r.record.sirocco = 74;
    r.record.ozma = 75;
    r.journey_dismantled = i64::MAX;
    r.elite_state = "原样\ntext".to_owned();
    r.song_week = "source song".to_owned();
    r.hope_album_week = "source hope".to_owned();
    c.distinct.insert(999, BTreeSet::from([7, 8]));
    c.gathering_teams.insert(99, BTreeSet::from([1, 6]));
    c.gathering_week = 77;
    c.gathering_streak = 9;
    c.finished.insert(100, 14);
    c.claimed.insert(100);
    c.daily_day = 5;
    c.daily_streak = 6;
    let bytes = codec()
        .encode_observed(scope(), observation(&p, &r, &c))
        .unwrap();
    let decoded = codec().decode(&bytes, scope()).unwrap();
    assert_eq!(decoded.progress(), &p);
    assert_eq!(decoded.retained(), &r);
    assert_eq!(decoded.challenge().ledger(), &c);
}

fn recheck_outer_crc(bytes: &mut [u8]) {
    let end = bytes.len() - 4;
    let mut crc = u32::MAX;
    for &byte in &bytes[..end] {
        crc ^= u32::from(byte);
        for _ in 0..8 {
            crc = (crc >> 1) ^ if crc & 1 == 1 { 0xedb8_8320 } else { 0 };
        }
    }
    bytes[end..].copy_from_slice(&(!crc).to_le_bytes());
}
#[test]
fn valid_outer_checksum_does_not_accept_nested_stale_or_invalid_structure() {
    use AdventureAccountCodecError as E;
    let b = before();
    let mut relabeled = b.canonical_bytes().to_vec();
    let next = AdventureChallengeScope {
        revision: 4,
        ..scope()
    };
    relabeled[30..38].copy_from_slice(&next.revision.to_le_bytes());
    recheck_outer_crc(&mut relabeled);
    assert_eq!(
        codec().decode(&relabeled, next),
        Err(E::Challenge(ChallengeCodecError::WrongScope))
    );
    let mut nonnull = b.canonical_bytes().to_vec();
    nonnull[214] = 1; // first explicit null field after fixed progress operands
    recheck_outer_crc(&mut nonnull);
    assert_eq!(
        codec().decode(&nonnull, scope()),
        Err(E::UnsupportedCollection)
    );
    let mut malformed = b.canonical_bytes().to_vec();
    malformed[292] = 0xff; // first byte of length-prefixed opaque AradState
    recheck_outer_crc(&mut malformed);
    assert_eq!(codec().decode(&malformed, scope()), Err(E::InvalidUtf8));
}

fn read_scope(
    account: &ValidatedAdventureAccount,
    world: u64,
    role_revision: u64,
) -> dof100_storage::native_adventure_account_progress::AdventureAccountProgressReadScope {
    use dof100_storage::native_adventure_account_progress::AdventureAccountProgressReadScope;
    AdventureAccountProgressReadScope {
        account: AdventureProgressScope {
            realm: account.scope().realm,
            owner: account.scope().owner,
            world_revision: world,
            roster_revision: 7,
            account_revision: account.scope().revision,
        },
        rules_generation: generation(),
        role: actor().role,
        role_revision,
        selection_generation: actor().selection_generation,
    }
}
fn roster_member(
    read: dof100_storage::native_adventure_account_progress::AdventureAccountProgressReadScope,
    xp: u64,
) -> ObservedAdventureMember {
    ObservedAdventureMember {
        scope: read.account,
        role: read.role,
        role_revision: read.role_revision,
        cumulative_experience: xp,
    }
}

#[test]
fn actual_story_xp_and_card_challenge_join_use_same_observed_account() {
    use dof100_storage::native_adventure_account_progress::*;
    let initial = before();
    // Ordinary isolated original C46/C42/C34 observable source XP/world,
    // not a reconstruction of actual Rust stored role or account revisions.
    let AdventureCardPreparation::Changed(card) = codec()
        .prepare_card_challenge(&initial, actor(), entry(), fact(), true)
        .unwrap()
    else {
        panic!("expected card challenge candidate")
    };
    let after_card = card.after();
    for (account, world, xp, team) in [
        (&initial, 54, 6604, 1981),
        (&initial, 55, 7972, 2391),
        (after_card, 56, 7972, 2391),
        (after_card, 57, 9640, 2892),
        (after_card, 60, 10258, 3077),
    ] {
        let read = read_scope(account, world, world);
        let members = [roster_member(read, xp)];
        let result = project_observed_adventure_account_progress(
            read,
            account,
            CompleteAdventureRosterRead {
                scope: read,
                complete: true,
                members: Some(&members),
            },
        )
        .unwrap();
        assert_eq!(result.scope(), read);
        assert_eq!(
            (
                result.progress().level,
                result.progress().experience,
                result.progress().next
            ),
            (1, team, 500_000_000)
        );
        assert_eq!(result.progress().materials, account.progress().materials);
    }
    assert_eq!(initial.scope().revision, 3);
    assert_eq!(after_card.scope().revision, 4);
}

#[test]
fn same_owner_other_roles_contribute_and_foreign_rows_are_rejected() {
    use dof100_storage::native_adventure_account_progress::*;
    let account = before();
    let read = read_scope(&account, 54, 22);
    let selected = roster_member(read, 6604);
    let other = ObservedAdventureMember {
        role: CharacterId::new(18).unwrap(),
        role_revision: 6,
        cumulative_experience: 7005,
        ..selected
    };
    let members = [selected, other];
    let by_roster = project_observed_adventure_account_progress(
        read,
        &account,
        CompleteAdventureRosterRead {
            scope: read,
            complete: true,
            members: Some(&members),
        },
    )
    .unwrap();
    assert_eq!(by_roster.progress().experience, 4082);
    let duplicate = [selected, other, other];
    assert_eq!(
        project_observed_adventure_account_progress(
            read,
            &account,
            CompleteAdventureRosterRead {
                scope: read,
                complete: true,
                members: Some(&duplicate)
            }
        ),
        Err(AdventureAccountProgressReadError::Projection(
            AdventureProgressError::DuplicateRole
        ))
    );
    let foreign = [
        selected,
        ObservedAdventureMember {
            scope: AdventureProgressScope {
                owner: AccountId::new(99).unwrap(),
                ..read.account
            },
            ..other
        },
    ];
    assert_eq!(
        project_observed_adventure_account_progress(
            read,
            &account,
            CompleteAdventureRosterRead {
                scope: read,
                complete: true,
                members: Some(&foreign)
            }
        ),
        Err(AdventureAccountProgressReadError::WrongScope)
    );
}

#[test]
fn missing_selected_stale_role_unknown_roster_and_world_scope_fail_closed() {
    use AdventureAccountProgressReadError as E;
    use dof100_storage::native_adventure_account_progress::*;
    let account = before();
    let read = read_scope(&account, 54, 22);
    let selected = roster_member(read, 6604);
    let members = [selected];
    let obs = CompleteAdventureRosterRead {
        scope: read,
        complete: true,
        members: Some(&members),
    };
    assert_eq!(
        project_observed_adventure_account_progress(
            read,
            &account,
            CompleteAdventureRosterRead {
                complete: false,
                ..obs
            }
        ),
        Err(E::UnknownRoster)
    );
    assert_eq!(
        project_observed_adventure_account_progress(
            read,
            &account,
            CompleteAdventureRosterRead {
                members: None,
                ..obs
            }
        ),
        Err(E::UnknownRoster)
    );
    assert_eq!(
        project_observed_adventure_account_progress(
            read,
            &account,
            CompleteAdventureRosterRead {
                members: Some(&[]),
                ..obs
            }
        ),
        Err(E::SelectedRoleMissing)
    );
    let wrong = [ObservedAdventureMember {
        role: CharacterId::new(18).unwrap(),
        ..selected
    }];
    assert_eq!(
        project_observed_adventure_account_progress(
            read,
            &account,
            CompleteAdventureRosterRead {
                members: Some(&wrong),
                ..obs
            }
        ),
        Err(E::SelectedRoleMissing)
    );
    let old = [ObservedAdventureMember {
        role_revision: 21,
        ..selected
    }];
    assert_eq!(
        project_observed_adventure_account_progress(
            read,
            &account,
            CompleteAdventureRosterRead {
                members: Some(&old),
                ..obs
            }
        ),
        Err(E::StaleSelectedRole)
    );
    for wrong in [
        AdventureAccountProgressReadScope {
            account: AdventureProgressScope {
                world_revision: 53,
                ..read.account
            },
            ..read
        },
        AdventureAccountProgressReadScope {
            account: AdventureProgressScope {
                roster_revision: 6,
                ..read.account
            },
            ..read
        },
        AdventureAccountProgressReadScope {
            account: AdventureProgressScope {
                account_revision: 2,
                ..read.account
            },
            ..read
        },
        AdventureAccountProgressReadScope {
            selection_generation: NonZeroU64::new(99).unwrap(),
            ..read
        },
    ] {
        assert_eq!(
            project_observed_adventure_account_progress(
                read,
                &account,
                CompleteAdventureRosterRead {
                    scope: wrong,
                    ..obs
                }
            ),
            Err(E::WrongScope)
        );
    }
    let old_world = [ObservedAdventureMember {
        scope: AdventureProgressScope {
            world_revision: 53,
            ..read.account
        },
        ..selected
    }];
    assert_eq!(
        project_observed_adventure_account_progress(
            read,
            &account,
            CompleteAdventureRosterRead {
                members: Some(&old_world),
                ..obs
            }
        ),
        Err(E::WrongScope)
    );
}

#[test]
fn current_account_revision_and_rules_generation_cannot_be_substituted() {
    use AdventureAccountProgressReadError as E;
    use dof100_storage::native_adventure_account_progress::*;
    let account = before();
    let read = read_scope(&account, 54, 22);
    let members = [roster_member(read, 6604)];
    let wrong_rules = AdventureAccountProgressReadScope {
        rules_generation: NonZeroU64::new(2).unwrap(),
        ..read
    };
    assert_eq!(
        project_observed_adventure_account_progress(
            wrong_rules,
            &account,
            CompleteAdventureRosterRead {
                scope: wrong_rules,
                complete: true,
                members: Some(&members)
            }
        ),
        Err(E::Account(AdventureAccountCodecError::WrongGeneration))
    );
    let wrong_revision = AdventureAccountProgressReadScope {
        account: AdventureProgressScope {
            account_revision: 4,
            ..read.account
        },
        ..read
    };
    assert_eq!(
        project_observed_adventure_account_progress(
            wrong_revision,
            &account,
            CompleteAdventureRosterRead {
                scope: wrong_revision,
                complete: true,
                members: Some(&members)
            }
        ),
        Err(E::WrongScope)
    );
}
