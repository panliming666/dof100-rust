//! Actual original isolated before-C46 observed account fixture, not genesis.
use dof100_domain::{
    AccountId, NativeRealmKey,
    native_adventure_gain_gold::{
        AdventureChallengeScope, CompleteChallengeObservation, ObservedChallengeLedger,
    },
    native_adventure_progress::{
        ObservedAdventureMaterials, ObservedAdventureProgressFields, ObservedFestivalMaterials,
    },
};
use dof100_storage::native_adventure_account_codec::*;
use std::{
    collections::{BTreeMap, BTreeSet},
    num::NonZeroU64,
};

fn observed_progress() -> ObservedAdventureProgressFields {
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
fn observed_retained() -> ObservedAdventureRetainedFields {
    // Original raw and normalized each contained all42 fields, with no
    // differences in values. Opaque string is retained byte-for-byte.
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
        arad_state: r#"{"Roster":{"Heroes":[{"Id":1,"Job":9,"Grow":1,"Grade":5,"Exp":0,"RewardLevel":0,"BasePower":16}],"Mercenaries":[],"Presets":[],"Capsules":0,"LastGoldDay":-1,"LoginPartialDay":-1,"LoginPaid":0,"NextId":1},"Current":null,"ActivePlayer":0,"Campaign":{"Day":20812,"Week":2973,"Best":{},"DailyAttributes":{"1":[5,16,21],"2":[10,17,23],"3":[8,18,21],"4":[9,17,21],"5":[13,17,23],"6":[12,16,21],"7":[3,15,21],"8":[14,18,22],"30001":[6,18,22],"30002":[6,15,22],"30003":[9,18,23],"30004":[2,17,21],"30005":[13,19,21],"30006":[2,18,23],"30007":[9,19,22,13,8],"30008":[2,16,21],"30009":[5,16,21],"30010":[3,18,21],"30011":[3,15,23],"30012":[7,18,21],"30013":[13,16,21],"30014":[7,17,22,23,12]},"LimitClears":0,"LimitDungeon":0,"LimitRegion":5,"SessionCoins":0,"LastCleared":0,"ConquerArea":0,"Cleared":[],"SettledConquests":[],"Claims":{},"Formation":{"1":143,"2":0},"RestCount":{},"RestUntil":{},"Runs":[]},"Gabriel":{"Day":739974,"Opens":0,"Item":0,"Sold":false},"Skills":[0,0,0,0],"ConnectDay":-1,"TutorialGift":false,"Recruited":false,"FirstAdventure":0}"#.to_owned(),
        elite_state: r#""#.to_owned(),
        song_week: r#""#.to_owned(),
        hope_album_week: r#""#.to_owned(),
        record:ObservedAdventureRecord {
            recommended: 0,
            fiend: 0,
            prey: 0,
            sirocco: 0,
            ozma: 0,
        },
        journey_dismantled:0,
    }
}
fn observed_challenge() -> ObservedChallengeLedger {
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
fn scope(owner: u64) -> AdventureChallengeScope {
    // Synthetic fixture scope, not the real C# identity or version.
    AdventureChallengeScope {
        realm: NativeRealmKey::new(NonZeroU64::new(20001).unwrap()),
        owner: AccountId::new(owner).unwrap(),
        revision: 1,
    }
}
fn decode_hex(s: &str) -> Vec<u8> {
    let s = s.trim();
    assert_eq!(s.len() % 2, 0);
    (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap())
        .collect()
}

#[test]
fn source_exact_explicit_existing_accounts_are_independently_scope_encoded() {
    let codec = NativeAdventureAccountCodec::new(NonZeroU64::new(1).unwrap());
    let progress = observed_progress();
    let retained = observed_retained();
    let ledger = observed_challenge();
    for (owner, hex) in [
        (
            1,
            include_str!("fixture_pinned_job9_adventure_v20_owner1.hex"),
        ),
        (
            5,
            include_str!("fixture_pinned_job9_adventure_v20_owner5.hex"),
        ),
    ] {
        let expected = scope(owner);
        let raw_bytes = decode_hex(hex);
        assert_eq!(raw_bytes.len(), 1533);
        let observed = CompleteAdventureAccountObservation {
            scope: expected,
            complete: true,
            source_period_normalized: true,
            progress: Some(&progress),
            retained: Some(&retained),
            challenge: CompleteChallengeObservation {
                scope: expected,
                complete: true,
                ledger: Some(&ledger),
            },
        };
        assert_eq!(
            codec.encode_observed(expected, observed).unwrap(),
            raw_bytes
        );
        let decoded = codec.decode(&raw_bytes, expected).unwrap();
        assert_eq!(decoded.scope(), expected);
        assert_eq!(decoded.progress(), &progress);
        assert_eq!(decoded.retained(), &retained);
        assert_eq!(decoded.challenge().ledger(), &ledger);
        assert_eq!(decoded.canonical_bytes(), raw_bytes);
        let foreign = scope(if owner == 1 { 5 } else { 1 });
        assert_eq!(
            codec.decode(&raw_bytes, foreign),
            Err(AdventureAccountCodecError::WrongScope)
        );
    }
}

#[test]
fn missing_optional_pair_is_not_the_original_fixture_or_an_initial_account() {
    let codec = NativeAdventureAccountCodec::new(NonZeroU64::new(1).unwrap());
    // Owner7 SQL fixture is intentionally NULL pair. No codec invocation
    // can synthesize a value: the read-side transaction must reject it.
    let observed = CompleteAdventureAccountObservation {
        scope: scope(7),
        complete: false,
        source_period_normalized: false,
        progress: None,
        retained: None,
        challenge: CompleteChallengeObservation {
            scope: scope(7),
            complete: false,
            ledger: None,
        },
    };
    assert_eq!(
        codec.encode_observed(scope(7), observed),
        Err(AdventureAccountCodecError::UnknownObservation)
    );
    assert!(codec.decode(&[], scope(7)).is_err());
}
