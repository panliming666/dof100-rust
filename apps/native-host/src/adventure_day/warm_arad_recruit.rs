//! Ordinary C1801 single recruit paid by one existing welcome summoning ticket.
//! The current warm/solitary account gate is reused. The source's other draw
//! kinds/currencies, pending campaign transitions and award boundaries remain
//! separate. No admission, ticket, or random input is inferred from the client.
use super::*;
use crate::{
    adventure_session::{AdventureCommandContext, after_tutorial_command},
    arad_state::AradUnit,
    ordinary3_combat::{DrawKind, LootRandom, TrustedLootRandom},
};
use std::collections::BTreeSet;

// fd72 and original 68 have identical AradRoster.Pvf.cs (8fb2ec324676),
// AradRoster.cs (f1c046820fa2), AradAccount.cs (afdff9719dcc), and
// CharStore.Arad.cs (a1e75fb7f140). These are the original kind-0 values.
const RATES: [i64; 4] = [8100, 1720, 150, 30];
const DUPLICATES: [i32; 4] = [1, 4, 8, 12];
const CAPSULE_LIMIT: i32 = 10_000;
const COST: i32 = 1;

#[derive(Clone, Debug, PartialEq)]
struct Pick {
    unit: AradUnit,
    duplicate: bool,
    capsules: i32,
}
impl Pick {
    fn ack(&self) -> Vec<u8> {
        // Source Packets.AradPicks, singleton only. Capsules are reflected in
        // N1883, not an extra field of the pick acknowledgment.
        let mut ack = vec![1];
        ack.extend(1u32.to_le_bytes());
        for n in [
            self.unit.id,
            self.unit.grade - 1,
            self.unit.job,
            self.unit.grow,
        ] {
            ack.extend((n as u32).to_le_bytes());
        }
        ack.push(u8::from(self.duplicate));
        ack
    }
}
#[derive(Debug, PartialEq)]
enum Decline {
    Unsupported,
    CapsuleSpace,
    NoMaterials,
    RosterCapacity,
}
impl Decline {
    fn notice(&self) -> Option<&'static str> {
        match self {
            Self::CapsuleSpace => Some("冒险经验胶囊空间不足，请先使用一些胶囊再召唤。"),
            Self::NoMaterials => Some("召唤券和宝石不足，未扣除材料。"),
            Self::RosterCapacity => Some("佣兵列表已满，未扣除召唤费用。"),
            Self::Unsupported => None,
        }
    }
}
enum RecruitPlan {
    Drawn {
        data: Value,
        state: Box<AradAccountState>,
        pick: Pick,
    },
    Declined(Decline),
}
fn invalid() -> StoreError {
    StoreError::InvalidRecord
}
fn input_count(data: &Value, name: &str) -> Result<i32, StoreError> {
    data["Materials"][name]
        .as_i64()
        .and_then(|n| i32::try_from(n).ok())
        .filter(|&n| n >= 0)
        .ok_or_else(invalid)
}
fn ordinary_ticket_recruit(
    data: &Value,
    body: &[u8],
    catalog: &AradCatalog,
    challenges: &ChallengeCatalog,
    now: i64,
    random: &mut impl LootRandom,
) -> Result<RecruitPlan, StoreError> {
    if body != [0, 0, 0, 0] {
        return Ok(RecruitPlan::Declined(Decline::Unsupported));
    }
    let mut state = AradAccountState::read_native(data["AradState"].as_str())?;
    let roster = &mut state.roster;
    if !(0..=CAPSULE_LIMIT - DUPLICATES[3]).contains(&roster.capsules) {
        return Ok(RecruitPlan::Declined(Decline::CapsuleSpace));
    }
    // One ordinary ticket can pay only when the source's higher-priority
    // EventTicket and SpecialTicket are absent. No gem fallback or gold is
    // admitted by this independent path. Never create the welcome gift here.
    let event = input_count(data, "EventTicket")?;
    let special = input_count(data, "SpecialTicket")?;
    let ordinary = input_count(data, "Ticket")?;
    let gem = input_count(data, "Gem")?;
    let other = input_count(data, "OtherGem")?;
    if !state.tutorial_gift || event != 0 || special != 0 {
        return Ok(RecruitPlan::Declined(Decline::Unsupported));
    }
    if ordinary < COST {
        return Ok(RecruitPlan::Declined(if gem == 0 && other == 0 {
            Decline::NoMaterials
        } else {
            Decline::Unsupported
        }));
    }
    // Validate the pinned source roster before drawing. Normal/special both
    // contain 63 explicit original templates; not a generated numeric range.
    if catalog.arad_roster.draw_costs != [10319277, 10316892, 10316385, 10316361, 10316410]
        || catalog.arad_roster.normal.len() != 63
        || catalog.arad_roster.special.len() != 63
    {
        return Err(invalid());
    }
    let mut ids = BTreeSet::new();
    let mut units = BTreeSet::new();
    if roster.mercenaries.iter().any(|u| {
        u.id <= 0
            || !(1..=4).contains(&u.grade)
            || catalog.template(u).is_none()
            || !ids.insert(u.id)
            || !units.insert((u.grade, u.job, u.grow))
    }) {
        return Ok(RecruitPlan::Declined(Decline::Unsupported));
    }
    let highest = roster.mercenaries.iter().map(|u| u.id).max().unwrap_or(0);
    if highest >= i32::MAX - 1 || roster.next_id > i32::MAX - 1 {
        return Ok(RecruitPlan::Declined(Decline::RosterCapacity));
    }
    // This path cannot deliver a newly completed challenge award. Check
    // the worst possible single draw *before* randomness; never discard or
    // reroll only a particular winning result. The user's resources stay put.
    if !challenges.single_recruit_without_new_completion(data)? {
        return Ok(RecruitPlan::Declined(Decline::Unsupported));
    }
    let total = RATES.iter().sum();
    let mut roll = random.draw(DrawKind::NextMax, 0, total)?;
    if !(0..total).contains(&roll) {
        return Err(invalid());
    }
    let mut grade = 1;
    for rate in RATES {
        if roll < rate {
            break;
        }
        roll -= rate;
        grade += 1;
    }
    let pool = if grade == 4 {
        &catalog.arad_roster.special
    } else {
        &catalog.arad_roster.normal
    };
    let count = i64::try_from(pool.len()).map_err(|_| invalid())?;
    let index = random.draw(DrawKind::NextMax, 0, count)?;
    if !(0..count).contains(&index) {
        return Err(invalid());
    }
    let actor = &pool[index as usize];
    roster.next_id = (highest + 1).max(roster.next_id.max(1));
    let pick = if let Some(unit) = roster
        .mercenaries
        .iter()
        .find(|u| u.grade == grade && u.job == actor.job && u.grow == actor.grow)
    {
        // Original duplicates credit capsules on the existing unit, never
        // create another unit or consume its already-earned XP/reward state.
        let capsules = (CAPSULE_LIMIT - roster.capsules).min(DUPLICATES[(grade - 1) as usize]);
        roster.capsules += capsules;
        Pick {
            unit: unit.clone(),
            duplicate: true,
            capsules,
        }
    } else {
        let unit = AradUnit {
            id: roster.next_id,
            job: actor.job,
            grow: actor.grow,
            grade,
            ..AradUnit::default()
        };
        roster.next_id += 1;
        roster.mercenaries.push(unit.clone());
        Pick {
            unit,
            duplicate: false,
            capsules: 0,
        }
    };
    state.recruited = true;
    let mut next = data.clone();
    next["Materials"]["Ticket"] = json!(ordinary - COST);
    next["AradState"] = json!(state.write_native()?);
    // Source WithAradChallenges is part of the same durable paid draw,
    // not a later display-time reward. Existing claims remain unchanged.
    next = challenges.observe_recruit_only(&next, &state.roster.mercenaries, catalog, now)?;
    Ok(RecruitPlan::Drawn {
        data: next,
        state: Box::new(state),
        pick,
    })
}

pub struct WarmAradRecruitScope<'a> {
    pub row: &'a CharacterRecord,
    pub cache: &'a AdventureSession,
    pub body: &'a [u8],
    pub now: i64,
    pub runtime: &'a crate::room_loading::RoomRuntime,
    pub guild: (u32, u32),
}
pub struct PreparedWarmAradRecruit {
    pub saved: Option<(NativeAccountSnapshot, AdventureSession)>,
    pub packets: Vec<EntryPacket>,
}
fn decline_packets(reason: Decline) -> Result<Vec<EntryPacket>, StoreError> {
    let mut packets = vec![EntryPacket {
        class: 1,
        opcode: 1801,
        body: vec![0, 1, 0],
        compressed: false,
    }];
    if let Some(notice) = reason.notice() {
        crate::mailbox_commands::activity(&mut packets, notice, true)?;
    }
    Ok(packets)
}
pub fn warm_arad_recruit(
    store: &NativeMysqlStore,
    snapshot: &NativeAccountSnapshot,
    scope: WarmAradRecruitScope<'_>,
) -> Result<Option<PreparedWarmAradRecruit>, StoreError> {
    warm_arad_recruit_with_random(store, snapshot, scope, &mut TrustedLootRandom)
}
fn warm_arad_recruit_with_random(
    store: &NativeMysqlStore,
    snapshot: &NativeAccountSnapshot,
    scope: WarmAradRecruitScope<'_>,
    random: &mut impl LootRandom,
) -> Result<Option<PreparedWarmAradRecruit>, StoreError> {
    let WarmAradRecruitScope {
        row,
        cache,
        body,
        now,
        runtime,
        guild,
    } = scope;
    if runtime.phase != "Town"
        || warm_owner_overview_coin_operations(snapshot, row, cache, now)?.is_none()
    {
        return Ok(None);
    }
    let previous = account(snapshot).ok_or_else(invalid)?;
    let data = normalized_account(Some(previous), now)?;
    let catalog = AradCatalog::pinned()?;
    let challenge_catalog = ChallengeCatalog::pinned()?;
    let (data, state, pick) =
        match ordinary_ticket_recruit(&data, body, catalog, challenge_catalog, now, random)? {
            RecruitPlan::Drawn { data, state, pick } => (data, state, pick),
            RecruitPlan::Declined(reason) => {
                return Ok(Some(PreparedWarmAradRecruit {
                    saved: None,
                    packets: decline_packets(reason)?,
                }));
            }
        };
    let committed = globals(snapshot, account_challenges(Some(previous), &data, now)?);
    let mut planned = snapshot.clone();
    planned.globals = committed.clone();
    let post = after_tutorial_command(
        &planned,
        row,
        &AdventureCommandContext {
            before: row,
            runtime,
            cache,
            now,
            guild,
        },
    )?;
    // Existing warm proof + pre-draw challenge capacity excludes unrelated
    // changed state and auto-claims. Do not substitute a new write or a new
    // eligibility assumption for the original successful paid transaction.
    if post.globals != committed
        || challenge_catalog
            .has_unclaimed_outside_coin_milestones(account(&planned).ok_or_else(invalid)?)?
    {
        return Err(invalid());
    }
    let overview = AradOverview {
        state: &state,
        characters: &snapshot.characters,
        team_level: i32::from(post.cache.progress.level),
        team_coins: post.cache.progress.coins,
        today: crate::journey::service_day(now)?,
        region: 0,
    };
    let mut packets = post.packets;
    packets.push(packet(1882, overview.members(catalog, false, false)?));
    packets.push(packet(1883, overview.status()));
    packets.push(EntryPacket {
        class: 1,
        opcode: 1801,
        body: pick.ack(),
        compressed: false,
    });
    let physical = snapshot
        .characters
        .iter()
        .find(|r| r.id == row.id && r.account_id == row.account_id)
        .ok_or_else(invalid)?;
    // The original single SaveAdventureData commits the ticket, roster and
    // recruit challenge ledger together. World revision and exact owner
    // physical row are compared under the existing write lock. Source sends
    // begin only after this succeeds; no retry of an unknown commit outcome.
    let saved = match store.save_ordinary3_adventure(snapshot, physical, &committed) {
        Ok(saved) => saved,
        Err(StoreError::RevisionConflict) => {
            return Ok(Some(PreparedWarmAradRecruit {
                saved: None,
                packets: {
                    let mut packets = decline_packets(Decline::Unsupported)?;
                    crate::mailbox_commands::activity(
                        &mut packets,
                        "角色信息已变化，请重新打开冒险团后重试。",
                        true,
                    )?;
                    packets
                },
            }));
        }
        Err(error) => return Err(error),
    };
    Ok(Some(PreparedWarmAradRecruit {
        saved: Some((saved.snapshot, post.cache)),
        packets,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    const NOW: i64 = 1798300000;
    const KIND: [u8; 4] = [0; 4];
    struct Draws(Vec<(i64, i64)>);
    impl LootRandom for Draws {
        fn draw(&mut self, kind: DrawKind, min: i64, max: i64) -> Result<i64, StoreError> {
            assert_eq!(kind, DrawKind::NextMax);
            assert_eq!(min, 0);
            let (bound, value) = self.0.remove(0);
            assert_eq!(max, bound);
            Ok(value)
        }
    }
    fn source_gift() -> Value {
        let empty = json!({"Coins":0,"ChallengeState":"","AradState":"",
            "Materials":{"EventTicket":0,"SpecialTicket":0,"Ticket":0,"Gem":0,"OtherGem":0}});
        // Use the existing ordinary source intro reward planner: never seed
        // a positive ticket or a recruit counter to obtain a passing draw.
        let (next, state, _) =
            super::super::warm_arad_reward::reward_plan(&empty, 1800, &[0], 1000)
                .unwrap()
                .unwrap();
        assert!(state.tutorial_gift);
        assert_eq!(next["Materials"]["Ticket"], 10);
        next
    }
    fn run(data: &Value, body: &[u8], random: &mut Draws) -> RecruitPlan {
        ordinary_ticket_recruit(
            data,
            body,
            AradCatalog::pinned().unwrap(),
            ChallengeCatalog::pinned().unwrap(),
            NOW,
            random,
        )
        .unwrap()
    }
    fn draw(data: &Value, grade_roll: i64, actor_index: i64) -> (Value, AradAccountState, Pick) {
        let mut random = Draws(vec![(10000, grade_roll), (63, actor_index)]);
        let RecruitPlan::Drawn { data, state, pick } = run(data, &KIND, &mut random) else {
            panic!("expected ordinary ticket draw")
        };
        assert!(random.0.is_empty());
        (data, *state, pick)
    }
    fn replace_state(data: &mut Value, apply: impl FnOnce(&mut AradAccountState)) {
        let mut s = AradAccountState::read_native(data["AradState"].as_str()).unwrap();
        apply(&mut s);
        data["AradState"] = json!(s.write_native().unwrap());
    }
    #[test]
    fn original_grade_boundary_actor_pools_and_duplicate_capsules() {
        let catalog = AradCatalog::pinned().unwrap();
        let before = source_gift();
        for (roll, grade) in [
            (0, 1),
            (8099, 1),
            (8100, 2),
            (9819, 2),
            (9820, 3),
            (9969, 3),
            (9970, 4),
            (9999, 4),
        ] {
            let pool = if grade == 4 {
                &catalog.arad_roster.special
            } else {
                &catalog.arad_roster.normal
            };
            for index in [0, 62] {
                let (one, state, pick) = draw(&before, roll, index);
                assert_eq!(one["Materials"]["Ticket"], 9);
                assert_eq!(state.roster.mercenaries.len(), 1);
                assert_eq!(
                    (pick.unit.grade, pick.unit.job, pick.unit.grow),
                    (grade, pool[index as usize].job, pool[index as usize].grow)
                );
                assert_eq!(pick.unit.id, 1);
                assert_eq!(state.roster.next_id, 2);
                assert!(state.recruited);
                assert!(!pick.duplicate);
                assert_eq!(pick.capsules, 0);
                assert_eq!(pick.ack().len(), 22);
                assert_eq!(pick.ack()[21], 0);
                let (two, duplicate, second) = draw(&one, roll, index);
                assert_eq!(two["Materials"]["Ticket"], 8);
                assert_eq!(duplicate.roster.mercenaries, state.roster.mercenaries);
                assert_eq!(duplicate.roster.next_id, 2);
                assert_eq!(second.unit, pick.unit);
                assert!(second.duplicate);
                assert_eq!(second.capsules, DUPLICATES[(grade - 1) as usize]);
                assert_eq!(duplicate.roster.capsules, second.capsules);
                assert_eq!(second.ack()[21], 1);
                assert_eq!(
                    one["ChallengeState"], two["ChallengeState"],
                    "duplicate is not a new recruit type"
                );
                assert_eq!(one["Coins"], before["Coins"]);
                assert_eq!(two["Coins"], before["Coins"]);
            }
        }
        assert_eq!(before["Materials"]["Ticket"], 10);
    }
    #[test]
    fn genuine_intro_tickets_are_spent_once_per_draw_with_no_free_repeat() {
        let mut data = source_gift();
        for index in 1..=10 {
            let (next, state, pick) = draw(&data, 0, 0);
            assert_eq!(next["Materials"]["Ticket"], 10 - index);
            assert_eq!(state.roster.mercenaries.len(), 1);
            assert_eq!(pick.duplicate, index > 1);
            assert_eq!(state.roster.capsules, index - 1);
            data = next;
        }
        let before = data.clone();
        let mut none = Draws(vec![]);
        assert!(matches!(
            run(&data, &KIND, &mut none),
            RecruitPlan::Declined(Decline::NoMaterials)
        ));
        assert_eq!(data, before);
    }
    #[test]
    fn challenge_distinct_order_is_original_insert_order_not_sorted_or_replayed() {
        let first = source_gift();
        let (second, _, a) = draw(&first, 0, 62);
        let (third, _, b) = draw(&second, 0, 0);
        let ledger: Value =
            serde_json::from_str(third["ChallengeState"].as_str().unwrap()).unwrap();
        assert_eq!(ledger["Counts"]["108"], 2);
        assert_eq!(
            ledger["Distinct"]["108"],
            json!([a.unit.job * 16 + a.unit.grow, b.unit.job * 16 + b.unit.grow])
        );
        assert_ne!(a.unit.id, b.unit.id);
        let (fourth, _, _) = draw(&third, 0, 62);
        assert_eq!(fourth["ChallengeState"], third["ChallengeState"]);
    }
    #[test]
    fn unsupported_currency_capacity_and_recruit_award_boundary_do_not_sample() {
        let original = source_gift();
        let mut none = Draws(vec![]);
        for body in [&[][..], &[1, 0, 0, 0], &[2, 0, 0, 0], &[0, 0, 0]] {
            assert!(matches!(
                run(&original, body, &mut none),
                RecruitPlan::Declined(Decline::Unsupported)
            ));
        }
        for field in ["EventTicket", "SpecialTicket"] {
            let mut data = original.clone();
            data["Materials"][field] = json!(1);
            assert!(matches!(
                run(&data, &KIND, &mut none),
                RecruitPlan::Declined(Decline::Unsupported)
            ));
        }
        let mut data = original.clone();
        replace_state(&mut data, |s| s.roster.capsules = 9989);
        assert!(matches!(
            run(&data, &KIND, &mut none),
            RecruitPlan::Declined(Decline::CapsuleSpace)
        ));
        let mut data = original.clone();
        replace_state(&mut data, |s| s.roster.next_id = i32::MAX);
        assert!(matches!(
            run(&data, &KIND, &mut none),
            RecruitPlan::Declined(Decline::RosterCapacity)
        ));
        let mut data = original.clone();
        // Earn nine grade3 distinct recruits through the ordinary draw path,
        // leaving exactly one genuine ticket. Do not seed a threshold count.
        for index in 0..9 {
            data = draw(&data, 9820, index).0;
        }
        assert_eq!(data["Materials"]["Ticket"], 1);
        let before = data.clone();
        assert!(
            matches!(
                run(&data, &KIND, &mut none),
                RecruitPlan::Declined(Decline::Unsupported)
            ),
            "no draw on potentially unhandled reward, irrespective of outcome"
        );
        assert_eq!(data, before);
    }
    #[test]
    fn original_worst_case_capsule_space_and_invalid_rng_are_atomic() {
        let original = source_gift();
        let (mut data, _, _) = draw(&original, 9970, 0);
        // Synthetic pre-existing capacity threshold, only a detached boundary
        // of earned roster state. The unit itself came from the paid draw.
        replace_state(&mut data, |s| s.roster.capsules = 9988);
        let (next, state, pick) = draw(&data, 9970, 0);
        assert_eq!(state.roster.capsules, 10000);
        assert!(pick.duplicate);
        assert_eq!(next["Materials"]["Ticket"], 8);
        let mut bad = Draws(vec![(10000, 10000)]);
        let before = data.clone();
        assert!(
            ordinary_ticket_recruit(
                &data,
                &KIND,
                AradCatalog::pinned().unwrap(),
                ChallengeCatalog::pinned().unwrap(),
                NOW,
                &mut bad
            )
            .is_err()
        );
        assert_eq!(data, before);
        let mut bad = Draws(vec![(10000, 0), (63, 63)]);
        assert!(
            ordinary_ticket_recruit(
                &data,
                &KIND,
                AradCatalog::pinned().unwrap(),
                ChallengeCatalog::pinned().unwrap(),
                NOW,
                &mut bad
            )
            .is_err()
        );
        assert_eq!(data, before);
    }
    #[test]
    #[ignore = "source-warmed isolated MariaDB service; dedicated Actions schema only"]
    fn source_warm_intro_then_paid_recruit_rollback() {
        source_recruit_fixture(false);
    }

    #[test]
    #[ignore = "actual fd72 native intro, paid duplicate, and first earned capsule upgrade; dedicated isolated schema"]
    fn source_paid_duplicate_then_capsule_upgrade() {
        source_recruit_fixture(true);
    }

    fn source_recruit_fixture(upgrade: bool) {
        use crate::store::{AccountRecord, NativeMysqlConfig};
        use mysql::{Conn, OptsBuilder, params, prelude::Queryable};
        eprintln!("ARAD_RECRUIT_STAGE:fixture-load");
        let source: Value = serde_json::from_slice(
            &std::fs::read(std::env::var("CSHARP_ARAD_INTRO_REWARD_JSON").unwrap()).unwrap(),
        )
        .unwrap();
        // Business intro is source-identical, but the complete account
        // projection must use the selected exact source pin, including C4.
        // Historical fixtures retain their default 68 mode.
        let expected_source = match std::env::var("ARAD_INTRO_SOURCE_MODE") {
            Err(std::env::VarError::NotPresent) => "68d38fbd5e2a26e6cbef6a500325a27299ddac1f",
            Ok(mode) if mode == "fd72" => "fd72e69992bcdf9cf46257469944832420df8a28",
            _ => panic!("unsupported Arad intro source mode"),
        };
        assert_eq!(source["SourceCommit"], expected_source);
        if upgrade {
            assert_eq!(expected_source, "fd72e69992bcdf9cf46257469944832420df8a28");
        }
        assert_eq!(source["RustCommit"], std::env::var("RUST_COMMIT").unwrap());
        assert_eq!(source["Complete"], true);
        eprintln!("ARAD_RECRUIT_STAGE:fixture-pin");
        let owner = source["Owner"].as_str().unwrap();
        assert_eq!(owner, std::env::var("CN100_TEST_GAME_OWNER").unwrap());
        assert_eq!(
            source["Entries"]
                .as_array()
                .unwrap()
                .iter()
                .find(|e| e["Label"] == "first-entry")
                .unwrap()["SourceWarm"],
            true
        );
        let source_case = source["Cases"]
            .as_array()
            .unwrap()
            .iter()
            .find(|c| c["Label"] == "intro-first")
            .unwrap();
        eprintln!("ARAD_RECRUIT_STAGE:fixture-warm-trace");
        // The existing proven native test actually logs in, selects, opens
        // the owner's Arad view, consumes the source intro command and
        // compares its frames and world to the fixed original source. Its
        // private native result is the only positive ticket fixture here.
        eprintln!("ARAD_RECRUIT_STAGE:native-intro-evidence");
        let native: Value = serde_json::from_slice(
            &std::fs::read(std::env::var("RUST_ARAD_INTRO_REWARD_EVIDENCE").unwrap()).unwrap(),
        )
        .unwrap();
        assert_eq!(native["SourceCommit"], source["SourceCommit"]);
        assert_eq!(native["RustCommit"], source["RustCommit"]);
        assert_eq!(native["Complete"], true);
        assert_eq!(native["Cases"].as_array().unwrap().len(), 9);
        let native_case = native["Cases"]
            .as_array()
            .unwrap()
            .iter()
            .find(|c| c["Label"] == "intro-first")
            .unwrap();
        let before = &native_case["After"];
        let world = |state: &Value| -> Value {
            serde_json::from_str(state["Globals"].as_str().unwrap()).unwrap()
        };
        let old_world = world(&native_case["Before"]);
        let paid_world = world(before);
        assert_eq!(old_world, world(&source_case["Before"]));
        assert_eq!(paid_world, world(&source_case["After"]));
        let old_data = &old_world["AdventureAccounts"][owner];
        let paid_data = &paid_world["AdventureAccounts"][owner];
        assert_eq!(old_data["Materials"]["Ticket"], 0);
        assert_eq!(paid_data["Materials"]["Ticket"], 10);
        assert!(
            !AradAccountState::read_native(old_data["AradState"].as_str())
                .unwrap()
                .tutorial_gift
        );
        assert!(
            AradAccountState::read_native(paid_data["AradState"].as_str())
                .unwrap()
                .tutorial_gift
        );
        for field in ["Accounts", "Characters", "Documents"] {
            assert_eq!(before[field], native_case["Before"][field]);
        }
        assert!(
            before["Revision"].as_i64().unwrap()
                > native_case["Before"]["Revision"].as_i64().unwrap()
        );
        assert_eq!(
            before["Revision"].as_i64().unwrap()
                - native_case["Before"]["Revision"].as_i64().unwrap(),
            source_case["After"]["Revision"].as_i64().unwrap()
                - source_case["Before"]["Revision"].as_i64().unwrap()
        );
        let now = (source_case["Now"].as_u64().unwrap() / 1000) as i64;
        let (database_env, prefix) = if upgrade {
            ("RUST_ARAD_UPGRADE_DATABASE", "dnf100_arad_upgrade_rust_")
        } else {
            ("RUST_ARAD_RECRUIT_DATABASE", "dnf100_arad_recruit_rust_")
        };
        let database = std::env::var(database_env).unwrap();
        assert!(
            database
                .strip_prefix(prefix)
                .is_some_and(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
        );
        let password = std::env::var("RUST_AUTH_TEST_PASSWORD").unwrap();
        let db_user = std::env::var("RUST_AUTH_TEST_USER").unwrap();
        eprintln!("ARAD_RECRUIT_STAGE:schema-init");
        let store = NativeMysqlStore::initialize_empty(
            NativeMysqlConfig::local(
                "127.0.0.1:33360".parse().unwrap(),
                &database,
                &db_user,
                password.clone(),
            )
            .unwrap(),
        )
        .unwrap();
        let mut sql = Conn::new(
            OptsBuilder::new()
                .ip_or_hostname(Some("127.0.0.1"))
                .tcp_port(33360)
                .prefer_socket(false)
                .db_name(Some(database))
                .user(Some(db_user))
                .pass(Some(password)),
        )
        .unwrap();
        // Preserve the complete native post-intro physical snapshot in a
        // separate disposable schema. No ticket/role/world field is edited.
        eprintln!("ARAD_RECRUIT_STAGE:source-seed");
        for (ordinal, raw) in before["Accounts"].as_array().unwrap().iter().enumerate() {
            let raw = raw.as_str().unwrap();
            let account: AccountRecord = serde_json::from_str(raw).unwrap();
            sql.exec_drop("INSERT INTO cn100_accounts(account_id,ordinal_value,snapshot_json) VALUES(:id,:ordinal,:row)",
                params!{"id"=> &account.id,"ordinal"=>ordinal as i32,"row"=>raw}).unwrap();
        }
        for (ordinal, raw) in before["Characters"].as_array().unwrap().iter().enumerate() {
            let raw = raw.as_str().unwrap();
            let row: CharacterRecord = serde_json::from_str(raw).unwrap();
            sql.exec_drop("INSERT INTO cn100_characters(character_id,account_id,slot_value,character_name,ordinal_value,snapshot_json) VALUES(:id,:owner,:slot,:name,:ordinal,:row)",
                params!{"id"=>row.id,"owner"=>&row.account_id,"slot"=>row.slot,"name"=>&row.name,"ordinal"=>ordinal as i32,"row"=>raw}).unwrap();
        }
        for doc in before["Documents"].as_array().unwrap() {
            sql.exec_drop("INSERT INTO cn100_documents(document_key,revision,payload) VALUES(:key,:revision,:raw)",
                params!{"key"=>doc["Key"].as_str().unwrap(),"revision"=>doc["Revision"].as_i64().unwrap(),"raw"=>doc["Raw"].as_str().unwrap()}).unwrap();
        }
        sql.exec_drop("UPDATE cn100_world SET revision=:revision,globals_json=:globals WHERE singleton=1",
            params!{"revision"=>before["Revision"].as_i64().unwrap(),"globals"=>before["Globals"].as_str().unwrap()}).unwrap();
        let capture = |sql: &mut Conn| -> Value {
            let accounts: Vec<String> = sql
                .query("SELECT snapshot_json FROM cn100_accounts ORDER BY ordinal_value,account_id")
                .unwrap();
            let characters: Vec<String> = sql.query("SELECT snapshot_json FROM cn100_characters ORDER BY ordinal_value,character_id").unwrap();
            let documents: Vec<(String, i64, String)> = sql.query("SELECT document_key,revision,payload FROM cn100_documents ORDER BY document_key").unwrap();
            let (revision, globals): (i64, String) = sql
                .query_first("SELECT revision,globals_json FROM cn100_world WHERE singleton=1")
                .unwrap()
                .unwrap();
            json!({"Revision":revision,"Globals":globals,"Accounts":accounts,"Characters":characters,
                "Documents":documents.into_iter().map(|(key,revision,raw)|json!({"Key":key,"Revision":revision,"Raw":raw})).collect::<Vec<_>>()})
        };
        eprintln!("ARAD_RECRUIT_STAGE:physical-seed");
        assert_eq!(capture(&mut sql), *before);
        eprintln!("ARAD_RECRUIT_STAGE:owner-read");
        let initial = store.account_snapshot(owner).unwrap();
        let physical = initial.characters.iter().find(|r| r.slot == 0).unwrap();
        let row = crate::selection_switch::source_selected_runtime(&initial, physical).unwrap();
        let cache = AdventureSession::from_snapshot(&initial, row.id, now).unwrap();
        let runtime = crate::room_loading::RoomRuntime {
            phase: "Town".into(),
            backpack_init_sent: true,
            ..Default::default()
        };
        let snapshot_data = |snapshot: &NativeAccountSnapshot| account(snapshot).unwrap().clone();
        eprintln!("ARAD_RECRUIT_STAGE:gift-source-match");
        let given = snapshot_data(&initial);
        assert_eq!(given, *paid_data);
        assert_eq!(given["Materials"]["Ticket"], 10);
        assert!(
            AradAccountState::read_native(given["AradState"].as_str())
                .unwrap()
                .tutorial_gift
        );
        // Check the exact existing warm-owner proof without admitting any
        // alternate state or changing the roster before the paid command.
        eprintln!("ARAD_RECRUIT_STAGE:paid-warm-owner");
        match warm_owner_overview_coin_operations(&initial, &row, &cache, now) {
            Ok(Some(_)) => {}
            Ok(None) => {
                eprintln!("ARAD_RECRUIT_SERVICE:warm-declined");
                panic!("native actual post-intro warm proof declined");
            }
            Err(error) => {
                eprintln!("ARAD_RECRUIT_SERVICE:warm-{error:?}");
                panic!("native actual post-intro warm proof error");
            }
        }
        let paid_before = capture(&mut sql);
        fn scope<'a>(
            row: &'a CharacterRecord,
            runtime: &'a crate::room_loading::RoomRuntime,
            cache: &'a AdventureSession,
            now: i64,
        ) -> WarmAradRecruitScope<'a> {
            WarmAradRecruitScope {
                row,
                cache,
                body: &KIND,
                now,
                runtime,
                guild: (0, 0),
            }
        }
        let make_draw = || Draws(vec![(10000, 0), (63, 0)]);
        eprintln!("ARAD_RECRUIT_STAGE:wrong-owner");
        let mut wrong_owner = cache.clone();
        wrong_owner.owner = row.id.wrapping_add(1);
        assert!(
            warm_arad_recruit_with_random(
                &store,
                &initial,
                scope(&row, &runtime, &wrong_owner, now),
                &mut Draws(vec![])
            )
            .unwrap()
            .is_none()
        );
        assert_eq!(capture(&mut sql), paid_before);
        // A failing durable write may consume private randomness but never
        // spends the real prior ticket, creates a unit, or publishes success.
        eprintln!("ARAD_RECRUIT_STAGE:rollback-fault");
        sql.query_drop("CREATE TRIGGER arad_recruit_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated recruit rollback'").unwrap();
        eprintln!("ARAD_RECRUIT_STAGE:rollback-service");
        let failed = warm_arad_recruit_with_random(
            &store,
            &initial,
            scope(&row, &runtime, &cache, now),
            &mut make_draw(),
        );
        eprintln!("ARAD_RECRUIT_STAGE:rollback-result");
        match failed {
            Err(error) => eprintln!("ARAD_RECRUIT_SERVICE:rollback-{error:?}"),
            Ok(_) => panic!("fault unexpectedly returned a plan"),
        }
        assert_eq!(capture(&mut sql), paid_before);
        sql.query_drop("DROP TRIGGER arad_recruit_fault").unwrap();
        eprintln!("ARAD_RECRUIT_STAGE:paid-service");
        let result = match warm_arad_recruit_with_random(
            &store,
            &initial,
            scope(&row, &runtime, &cache, now),
            &mut make_draw(),
        ) {
            Ok(Some(result)) => result,
            Ok(None) => {
                eprintln!("ARAD_RECRUIT_SERVICE:paid-declined");
                panic!("actual native warm owner paid request declined");
            }
            Err(error) => {
                eprintln!("ARAD_RECRUIT_SERVICE:paid-{error:?}");
                panic!("actual native warm owner paid request failed");
            }
        };
        eprintln!("ARAD_RECRUIT_STAGE:paid-publication");
        assert_eq!(
            result
                .packets
                .iter()
                .map(|p| (p.class, p.opcode))
                .collect::<Vec<_>>(),
            vec![
                (0, 1765),
                (0, 13),
                (0, 1331),
                (0, 1882),
                (0, 1883),
                (1, 1801)
            ]
        );
        eprintln!("ARAD_RECRUIT_STAGE:paid-state");
        let (one, one_cache) = result.saved.unwrap();
        let after = snapshot_data(&one);
        assert_eq!(after["Materials"]["Ticket"], 9);
        let arad = AradAccountState::read_native(after["AradState"].as_str()).unwrap();
        assert_eq!(arad.roster.mercenaries.len(), 1);
        let physical_one = capture(&mut sql);
        // A stale accepted paid snapshot is not a second valid request.
        eprintln!("ARAD_RECRUIT_STAGE:stale-request");
        let stale = warm_arad_recruit_with_random(
            &store,
            &initial,
            scope(&row, &runtime, &cache, now),
            &mut make_draw(),
        )
        .unwrap()
        .unwrap();
        assert!(stale.saved.is_none());
        assert_eq!(stale.packets[0].body, vec![0, 1, 0]);
        assert_eq!(capture(&mut sql), physical_one);
        eprintln!("ARAD_RECRUIT_STAGE:duplicate-request");
        let repeat = warm_arad_recruit_with_random(
            &store,
            &one,
            scope(&row, &runtime, &one_cache, now),
            &mut make_draw(),
        )
        .unwrap()
        .unwrap();
        assert_eq!(repeat.packets.last().unwrap().body[21], 1);
        eprintln!("ARAD_RECRUIT_STAGE:duplicate-state");
        let (two, two_cache) = repeat.saved.unwrap();
        let persisted = store.account_snapshot(owner).unwrap();
        assert_eq!(persisted.globals, two.globals);
        let data = snapshot_data(&persisted);
        assert_eq!(data["Materials"]["Ticket"], 8);
        let duplicate = AradAccountState::read_native(data["AradState"].as_str()).unwrap();
        assert_eq!(duplicate.roster.mercenaries, arad.roster.mercenaries);
        assert_eq!(duplicate.roster.capsules, arad.roster.capsules + 1);
        assert_eq!(data["ChallengeState"], after["ChallengeState"]);
        eprintln!("ARAD_RECRUIT_STAGE:unrelated-rows");
        let final_rows = capture(&mut sql);
        for key in ["Accounts", "Characters", "Documents"] {
            assert_eq!(final_rows[key], paid_before[key]);
        }
        eprintln!("ARAD_RECRUIT_STAGE:complete");
        if !upgrade {
            return;
        }

        // Only the actual previous ordinary paid duplicate above generated
        // this capsule. No additional fixture rows or reward counters are
        // initialized. Continue the same actual owner and current cache.
        eprintln!("ARAD_UPGRADE_STAGE:earned-capsule");
        use super::super::warm_arad_upgrade::{WarmAradUpgradeScope, warm_arad_upgrade};
        let catalog = AradCatalog::pinned().unwrap();
        assert_eq!(duplicate.roster.capsules, 1);
        let unit = duplicate.roster.mercenaries[0].clone();
        assert_eq!((unit.grade, unit.exp, unit.reward_level), (1, 0, 0));
        let request = |character: u32, merc: i32, count: i32| {
            let mut body = [0u8; 13];
            body[1..5].copy_from_slice(&character.to_le_bytes());
            body[5..9].copy_from_slice(&(merc as u32).to_le_bytes());
            body[9..13].copy_from_slice(&count.to_le_bytes());
            body
        };
        fn upgrade_scope<'a>(
            row: &'a CharacterRecord,
            runtime: &'a crate::room_loading::RoomRuntime,
            cache: &'a AdventureSession,
            body: &'a [u8],
            now: i64,
        ) -> WarmAradUpgradeScope<'a> {
            WarmAradUpgradeScope {
                row,
                cache,
                body,
                now,
                runtime,
                guild: (0, 0),
            }
        }
        let single = request(0, unit.id, 1);
        let old_coins = data["Coins"].as_i64().unwrap();
        let mut wrong_cache = two_cache.clone();
        wrong_cache.owner = row.id.wrapping_add(1);
        assert!(
            warm_arad_upgrade(
                &store,
                &two,
                upgrade_scope(&row, &runtime, &wrong_cache, &single, now)
            )
            .unwrap()
            .is_none()
        );
        for body in [
            request(0, unit.id, 0),
            request(0, unit.id, -1),
            request(0, unit.id, 2),
            request(0, unit.id + 1, 1),
            request(u32::from(row.id), unit.id, 1),
        ] {
            let result = warm_arad_upgrade(
                &store,
                &two,
                upgrade_scope(&row, &runtime, &two_cache, &body, now),
            )
            .unwrap()
            .unwrap();
            assert!(result.saved.is_none());
            assert_eq!(result.packets[0].body, vec![0, 1, 0]);
        }
        assert_eq!(capture(&mut sql), final_rows);
        eprintln!("ARAD_UPGRADE_STAGE:first-rollback");
        sql.query_drop("CREATE TRIGGER arad_upgrade_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated upgrade rollback'").unwrap();
        assert!(
            warm_arad_upgrade(
                &store,
                &two,
                upgrade_scope(&row, &runtime, &two_cache, &single, now)
            )
            .is_err()
        );
        assert_eq!(capture(&mut sql), final_rows);
        sql.query_drop("DROP TRIGGER arad_upgrade_fault").unwrap();
        eprintln!("ARAD_UPGRADE_STAGE:first-actual");
        let result = warm_arad_upgrade(
            &store,
            &two,
            upgrade_scope(&row, &runtime, &two_cache, &single, now),
        )
        .unwrap()
        .unwrap();
        assert_eq!(
            result
                .packets
                .iter()
                .map(|p| (p.class, p.opcode))
                .collect::<Vec<_>>(),
            vec![(0, 1880), (0, 1882), (0, 1883), (1, 1802)]
        );
        assert_eq!(result.packets.last().unwrap().body, [1]);
        // Only the already proven direct service response, paired with its
        // actual paid-duplicate physical receipt, may seed the route test.
        let route_path = std::env::var_os("RUST_ARAD_UPGRADE_ROUTE_EVIDENCE");
        let route_packets = route_path.as_ref().map(|_| {
            result
                .packets
                .iter()
                .map(|p| {
                    json!({
                        "Class": p.class, "Opcode": p.opcode, "Body": &p.body,
                        "Compressed": p.compressed,
                    })
                })
                .collect::<Vec<_>>()
        });
        let (mut current, mut current_cache) = result.saved.unwrap();
        let upgraded =
            AradAccountState::read_native(snapshot_data(&current)["AradState"].as_str()).unwrap();
        assert_eq!(upgraded.roster.capsules, 0);
        let first = &upgraded.roster.mercenaries[0];
        assert_eq!(first.id, unit.id);
        assert_eq!(
            (first.exp, catalog.unit_level(first), first.reward_level),
            (50000, 4, 0)
        );
        assert_eq!(snapshot_data(&current)["Coins"], old_coins);
        let physical_first = capture(&mut sql);
        let route_receipt = route_packets.map(|packets| {
            json!({
                "SourceCommit": source["SourceCommit"],
                "RustCommit": source["RustCommit"],
                "Complete": true, "Owner": owner, "Now": source_case["Now"],
                "Body": single, "Before": &final_rows, "After": &physical_first,
                "Packets": packets,
            })
        });
        let stale = warm_arad_upgrade(
            &store,
            &two,
            upgrade_scope(&row, &runtime, &two_cache, &single, now),
        )
        .unwrap()
        .unwrap();
        assert!(stale.saved.is_none());
        let exhausted = warm_arad_upgrade(
            &store,
            &current,
            upgrade_scope(&row, &runtime, &current_cache, &single, now),
        )
        .unwrap()
        .unwrap();
        assert!(exhausted.saved.is_none());
        assert_eq!(capture(&mut sql), physical_first);

        // Five further actual paid duplicate recruits using only the
        // remaining legitimate welcome tickets. The previous mercenary and
        // its earned experience remain intact; each genuine payment adds one
        // capsule. No fixed positive capsule state is created in the test.
        eprintln!("ARAD_UPGRADE_STAGE:five-paid-duplicates");
        for expected in 1..=5 {
            let paid = warm_arad_recruit_with_random(
                &store,
                &current,
                scope(&row, &runtime, &current_cache, now),
                &mut make_draw(),
            )
            .unwrap()
            .unwrap();
            assert_eq!(paid.packets.last().unwrap().body[21], 1);
            (current, current_cache) = paid.saved.unwrap();
            let state =
                AradAccountState::read_native(snapshot_data(&current)["AradState"].as_str())
                    .unwrap();
            assert_eq!(state.roster.capsules, expected);
            assert_eq!(state.roster.mercenaries, upgraded.roster.mercenaries);
        }
        let before_milestone = snapshot_data(&current);
        assert_eq!(before_milestone["Materials"]["Ticket"], 3);
        let five = request(0, unit.id, 5);
        let physical_milestone = capture(&mut sql);
        eprintln!("ARAD_UPGRADE_STAGE:milestone-rollback");
        sql.query_drop("CREATE TRIGGER arad_milestone_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated milestone rollback'").unwrap();
        assert!(
            warm_arad_upgrade(
                &store,
                &current,
                upgrade_scope(&row, &runtime, &current_cache, &five, now)
            )
            .is_err()
        );
        assert_eq!(capture(&mut sql), physical_milestone);
        sql.query_drop("DROP TRIGGER arad_milestone_fault").unwrap();
        eprintln!("ARAD_UPGRADE_STAGE:milestone-actual");
        let result = warm_arad_upgrade(
            &store,
            &current,
            upgrade_scope(&row, &runtime, &current_cache, &five, now),
        )
        .unwrap()
        .unwrap();
        let keys = result
            .packets
            .iter()
            .map(|p| (p.class, p.opcode))
            .collect::<Vec<_>>();
        assert!(keys.len() > 7);
        assert_eq!(keys.first(), Some(&(0, 1337)));
        assert!(keys[1..keys.len() - 6].iter().all(|&p| p == (0, 1765)));
        assert_eq!(
            &keys[keys.len() - 6..],
            &[
                (0, 1331),
                (0, 1880),
                (0, 1882),
                (0, 1883),
                (1, 1802),
                (0, 488)
            ]
        );
        let milestone_path = std::env::var_os("RUST_ARAD_MILESTONE_ROUTE_EVIDENCE");
        let milestone_packets = milestone_path.as_ref().map(|_| {
            result
                .packets
                .iter()
                .map(|p| {
                    json!({
                        "Class": p.class, "Opcode": p.opcode, "Body": &p.body,
                        "Compressed": p.compressed,
                    })
                })
                .collect::<Vec<_>>()
        });
        let (leveled, leveled_cache) = result.saved.unwrap();
        let final_data = snapshot_data(&leveled);
        let state = AradAccountState::read_native(final_data["AradState"].as_str()).unwrap();
        let success = &state.roster.mercenaries[0];
        assert_eq!(success.id, unit.id);
        assert_eq!(
            (
                success.exp,
                catalog.unit_level(success),
                success.reward_level
            ),
            (300000, 10, 10)
        );
        assert_eq!(state.roster.capsules, 0);
        assert_eq!(final_data["Materials"], before_milestone["Materials"]);
        assert_eq!(final_data["Coins"], old_coins + 50);
        let before_ledger: Value =
            serde_json::from_str(before_milestone["ChallengeState"].as_str().unwrap()).unwrap();
        let after_ledger: Value =
            serde_json::from_str(final_data["ChallengeState"].as_str().unwrap()).unwrap();
        assert_eq!(before_ledger["Distinct"], after_ledger["Distinct"]);
        for (id, goal) in [(66, 1000), (67, 2000), (68, 5000), (69, 10000), (70, 20000)] {
            let old = before_ledger["Counts"][id.to_string()]
                .as_i64()
                .unwrap_or(0);
            assert_eq!(after_ledger["Counts"][id.to_string()], (old + 50).min(goal));
        }
        let persisted = store.account_snapshot(owner).unwrap();
        assert_eq!(persisted.globals, leveled.globals);
        let physical_final = capture(&mut sql);
        let repeated = warm_arad_upgrade(
            &store,
            &leveled,
            upgrade_scope(&row, &runtime, &leveled_cache, &five, now),
        )
        .unwrap()
        .unwrap();
        assert!(repeated.saved.is_none());
        assert_eq!(capture(&mut sql), physical_final);
        for key in ["Accounts", "Characters", "Documents"] {
            assert_eq!(physical_final[key], paid_before[key]);
        }
        if let (Some(path), Some(receipt)) = (route_path, route_receipt) {
            // Keep the genuine paid receipt with the existing private
            // per-run evidence. Do not overwrite an existing file.
            let path = std::path::PathBuf::from(path);
            assert_eq!(
                path.file_name().and_then(|s| s.to_str()),
                Some("native-upgrade-route.json")
            );
            let intro_path = std::path::PathBuf::from(
                std::env::var_os("RUST_ARAD_INTRO_REWARD_EVIDENCE").unwrap(),
            );
            assert_eq!(
                std::fs::canonicalize(path.parent().unwrap()).unwrap(),
                std::fs::canonicalize(intro_path.parent().unwrap()).unwrap()
            );
            let mut file = std::fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(path)
                .unwrap();
            std::io::Write::write_all(&mut file, &serde_json::to_vec(&receipt).unwrap()).unwrap();
        }
        if let (Some(path), Some(packets)) = (milestone_path, milestone_packets) {
            // This exact genuine paid chain uses seven source-legal paid
            // draws, one initial capsule use, and five further held capsules.
            // The controlled source consumer imports this entire unedited
            // before-state, rather than inventing a stock or source RNG draw.
            let receipt = json!({
                "SourceCommit": source["SourceCommit"],
                "RustCommit": source["RustCommit"],
                "Complete": true, "Owner": owner, "Now": source_case["Now"],
                "PaidDraws": 7, "EarnedCapsules": 6, "EarlierUsedCapsules": 1,
                "Body": five, "Before": &physical_milestone, "After": &physical_final,
                "Packets": packets,
            });
            let path = std::path::PathBuf::from(path);
            assert_eq!(
                path.file_name().and_then(|s| s.to_str()),
                Some("native-milestone-route.json")
            );
            let intro_path = std::path::PathBuf::from(
                std::env::var_os("RUST_ARAD_INTRO_REWARD_EVIDENCE").unwrap(),
            );
            assert_eq!(
                std::fs::canonicalize(path.parent().unwrap()).unwrap(),
                std::fs::canonicalize(intro_path.parent().unwrap()).unwrap()
            );
            let mut file = std::fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(path)
                .unwrap();
            std::io::Write::write_all(&mut file, &serde_json::to_vec(&receipt).unwrap()).unwrap();
        }
        eprintln!("ARAD_UPGRADE_STAGE:complete");
    }
}
