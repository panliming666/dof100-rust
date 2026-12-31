//! Offline structure/consistency validation only. No game, database, eligibility,
//! ownership, authorization, inventory, task completion, or reward operations.
//! A successful result reports aggregate counts, never quest IDs or actions.
use serde::{Deserialize, Deserializer};
use std::collections::BTreeSet;

const MAX_BYTES: usize = 8 * 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Counts(pub usize, pub usize, pub usize, pub usize);
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct InvalidManifest;

fn require(ok: bool) -> Result<(), InvalidManifest> {
    if ok { Ok(()) } else { Err(InvalidManifest) }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct V1 {
    lists: Lists,
    excluded: Vec<Excluded>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Lists {
    main: Vec<Main>,
    achievement: Vec<Achievement>,
}
#[derive(Deserialize)]
#[serde(untagged)]
enum Target {
    Text(String),
    Number(i64),
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Main {
    id: u32,
    job: Vec<String>,
    level: u8,
    name: String,
    path: String,
    target: Vec<Vec<Target>>,
}
fn string_if_present<'de, D: Deserializer<'de>>(d: D) -> Result<Option<String>, D::Error> {
    String::deserialize(d).map(Some)
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Achievement {
    id: u32,
    job: Vec<String>,
    level: u8,
    #[serde(default, deserialize_with = "string_if_present")]
    name: Option<String>,
    path: String,
    reward_type: Vec<String>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Excluded {
    id: u32,
    path: String,
    reason: String,
}

// This is a projection of coupon-relevant v2 fields only. Unrelated
// bundle, rental, and product metadata is deliberately not validated here.
// Relevant fields use typed serde structs, which reject duplicate known keys.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct V2 {
    version: u8,
    level_cap: u8,
    coupons: Coupons,
    protected_quest_ids: Vec<u32>,
    runtime_filter: String,
    exclude_all_custom_stage_quests: bool,
    never_set_account_stage_unlock: bool,
    no_repeated_starter_claim_or_reward_replay: bool,
    left_right_unlock_must_persist_slot_flag: bool,
    transactional_consume_and_grant: bool,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Coupons {
    main: Rule,
    achievement: Rule,
    left: Slot,
    right: Slot,
    first_awakening: First,
    second_awakening: Second,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Rule {
    id: u32,
    quest_ids: Vec<u32>,
    mode: String,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Slot {
    id: u32,
    quest_ids: Vec<u32>,
    slot: String,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct First {
    id: u32,
    minimum_level: u8,
    action: (String, i64, i64),
    requires_class_advancement: bool,
    requires_not_already_awakened: bool,
    support_native_self_awakening: bool,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Second {
    id: u32,
    minimum_level: u8,
    action: (String, i64, i64),
    requires_first_awakening: bool,
    requires_not_already_second_awakened: bool,
    support_native_self_awakening: bool,
}

fn ids(
    values: impl IntoIterator<Item = u32>,
    count: usize,
) -> Result<BTreeSet<u32>, InvalidManifest> {
    let mut set = BTreeSet::new();
    for id in values {
        require(id != 0 && set.insert(id))?;
    }
    require(set.len() == count)?;
    Ok(set)
}
fn token(v: &str) -> bool {
    v.len() > 2 && v.starts_with('[') && v.ends_with(']')
}
fn job(v: &[String]) -> bool {
    v.len() <= 1 && v.iter().all(|s| token(s))
}
fn path(v: &str) -> bool {
    !v.is_empty()
        && !v.starts_with('/')
        && !v.contains('\\')
        && !v.contains('\0')
        && v.ends_with(".qst")
        && v.split('/').all(|p| !p.is_empty() && p != "..")
}
fn targets(v: &[Vec<Target>]) -> bool {
    v.len() <= 1
        && v.iter().all(|g| {
            !g.is_empty()
                && g.len() % 3 == 0
                && g.chunks_exact(3).all(|part| match part {
                    [Target::Text(t), Target::Number(a), Target::Number(b)] => {
                        token(t) && (-1..=5).contains(a) && (-1..=5).contains(b)
                    }
                    _ => false,
                })
        })
}

pub(crate) fn audit(v1: &[u8], v2: &[u8], counts: Counts) -> Result<Counts, InvalidManifest> {
    require(v1.len() <= MAX_BYTES && v2.len() <= MAX_BYTES)?;
    let a: V1 = serde_json::from_slice(v1).map_err(|_| InvalidManifest)?;
    let b: V2 = serde_json::from_slice(v2).map_err(|_| InvalidManifest)?;
    require(
        b.version == 2
            && b.level_cap == 86
            && b.runtime_filter == "character_job_growth_and_applicability"
            && b.exclude_all_custom_stage_quests
            && b.never_set_account_stage_unlock
            && b.no_repeated_starter_claim_or_reward_replay
            && b.left_right_unlock_must_persist_slot_flag
            && b.transactional_consume_and_grant,
    )?;
    let mut paths = BTreeSet::new();
    for r in &a.lists.main {
        require(
            (1..=86).contains(&r.level)
                && !r.name.is_empty()
                && job(&r.job)
                && targets(&r.target)
                && path(&r.path)
                && paths.insert(&r.path),
        )?;
    }
    for r in &a.lists.achievement {
        require(
            (10..=86).contains(&r.level)
                && r.name.as_ref().is_none_or(|n| !n.is_empty())
                && job(&r.job)
                && r.reward_type == ["[item]"]
                && path(&r.path)
                && paths.insert(&r.path),
        )?;
    }
    for r in &a.excluded {
        require(
            path(&r.path)
                && paths.insert(&r.path)
                && matches!(
                    r.reason.as_str(),
                    "above86_or_unknown"
                        | "event_job_or_repeat_scope"
                        | "job_skill_or_slot_side_effect"
                        | "protected_claim_slots_or_stage"
                ),
        )?;
    }
    let main = ids(a.lists.main.iter().map(|r| r.id), counts.0)?;
    let achievement = ids(a.lists.achievement.iter().map(|r| r.id), counts.1)?;
    let excluded = ids(a.excluded.iter().map(|r| r.id), counts.2)?;
    require(
        main.is_disjoint(&achievement)
            && main.is_disjoint(&excluded)
            && achievement.is_disjoint(&excluded),
    )?;
    let c = b.coupons;
    require(
        c.main.mode == "mark_only_no_exp_gold_items"
            && c.achievement.mode == "original_achievement_title_only_no_other_rewards",
    )?;
    require(
        ids(c.main.quest_ids, counts.0)? == main
            && ids(c.achievement.quest_ids, counts.1)? == achievement,
    )?;
    let protected = ids(b.protected_quest_ids, counts.3)?;
    require(
        protected.is_subset(&excluded)
            && ids(
                a.excluded
                    .iter()
                    .filter(|r| r.reason == "protected_claim_slots_or_stage")
                    .map(|r| r.id),
                counts.3,
            )? == protected,
    )?;
    let left = ids(c.left.quest_ids, 2)?;
    let right = ids(c.right.quest_ids, 2)?;
    require(
        !c.left.slot.is_empty()
            && !c.right.slot.is_empty()
            && c.left.slot != c.right.slot
            && left.is_disjoint(&right)
            && left.is_subset(&protected)
            && right.is_subset(&protected),
    )?;
    let f = c.first_awakening;
    let s = c.second_awakening;
    require(
        f.minimum_level == 50
            && !f.action.0.is_empty()
            && f.requires_class_advancement
            && f.requires_not_already_awakened
            && f.support_native_self_awakening
            && s.minimum_level == 75
            && !s.action.0.is_empty()
            && s.requires_first_awakening
            && s.requires_not_already_second_awakened
            && s.support_native_self_awakening,
    )?;
    ids(
        [
            c.main.id,
            c.achievement.id,
            c.left.id,
            c.right.id,
            f.id,
            s.id,
        ],
        6,
    )?;
    Ok(counts)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json};
    use std::io::Read;
    const SYNTHETIC: Counts = Counts(1, 1, 4, 4);
    fn sample() -> (Value, Value) {
        (
            json!({"lists":{"main":[{"id":101,"job":[],"level":1,"name":"example","path":"a.qst","target":[]}],"achievement":[{"id":102,"job":["[all]"],"level":10,"path":"b.qst","rewardType":["[item]"]}]},"excluded":(201..205).map(|i|json!({"id":i,"path":format!("z{i}.qst"),"reason":"protected_claim_slots_or_stage"})).collect::<Vec<_>>() }),
            json!({"version":2,"levelCap":86,"runtimeFilter":"character_job_growth_and_applicability","excludeAllCustomStageQuests":true,"neverSetAccountStageUnlock":true,"noRepeatedStarterClaimOrRewardReplay":true,"leftRightUnlockMustPersistSlotFlag":true,"transactionalConsumeAndGrant":true,"protectedQuestIds":[201,202,203,204],"coupons":{"main":{"id":301,"questIds":[101],"mode":"mark_only_no_exp_gold_items"},"achievement":{"id":302,"questIds":[102],"mode":"original_achievement_title_only_no_other_rewards"},"left":{"id":303,"questIds":[201,202],"slot":"example_left"},"right":{"id":304,"questIds":[203,204],"slot":"example_right"},"firstAwakening":{"id":305,"minimumLevel":50,"action":["example",1,2],"requiresClassAdvancement":true,"requiresNotAlreadyAwakened":true,"supportNativeSelfAwakening":true},"secondAwakening":{"id":306,"minimumLevel":75,"action":["example",1,2],"requiresFirstAwakening":true,"requiresNotAlreadySecondAwakened":true,"supportNativeSelfAwakening":true}}}),
        )
    }
    fn check(a: &Value, b: &Value) -> Result<Counts, InvalidManifest> {
        audit(
            &serde_json::to_vec(a).unwrap(),
            &serde_json::to_vec(b).unwrap(),
            SYNTHETIC,
        )
    }
    #[test]
    fn typed_private_manifest_rejects_bad_structure() {
        let (a, b) = sample();
        assert_eq!(check(&a, &b), Ok(SYNTHETIC));
        for case in 0..16 {
            let (mut a, mut b) = sample();
            match case {
                0 => a["lists"]["main"][0]["id"] = json!(true),
                1 => a["lists"]["main"][0]["level"] = json!(87),
                2 => a["lists"]["main"][0]["path"] = json!("../a.qst"),
                3 => a["lists"]["main"][0]["target"] = json!([["[all]", -1]]),
                4 => a["lists"]["achievement"][0]["id"] = json!(101),
                5 => b["coupons"]["main"]["questIds"] = json!([102]),
                6 => b["coupons"]["main"]["mode"] = json!("reward"),
                7 => b["coupons"]["right"]["questIds"] = json!([201, 203]),
                8 => b["protectedQuestIds"][0] = json!(101),
                9 => b["neverSetAccountStageUnlock"] = json!(false),
                10 => b["coupons"]["firstAwakening"]["requiresClassAdvancement"] = json!(false),
                11 => b["coupons"]["secondAwakening"]["id"] = json!(305),
                12 => a["lists"]["achievement"][0]["name"] = Value::Null,
                13 => b["coupons"]["right"]["slot"] = json!("example_left"),
                14 => a["lists"]["main"][0]["unexpected"] = json!(true),
                _ => b["coupons"]["main"]["unexpected"] = json!(true),
            };
            assert_eq!(check(&a, &b), Err(InvalidManifest));
        }
        assert_eq!(
            audit(
                br#"{"lists":{"main":[],"main":[],"achievement":[]},"excluded":[]}"#,
                &serde_json::to_vec(&b).unwrap(),
                SYNTHETIC
            ),
            Err(InvalidManifest)
        );
    }
    #[test]
    fn v2_projection_ignores_unrelated_but_rejects_duplicate_relevant_fields() {
        let (a, mut b) = sample();
        b["unrelatedProductRule"] = json!({"example":true});
        assert_eq!(check(&a, &b), Ok(SYNTHETIC));
        let raw = serde_json::to_vec(&a).unwrap();
        let v = serde_json::to_string(&b).unwrap();
        let dup = format!("{},\"version\":2}}", v.strip_suffix('}').unwrap());
        assert_eq!(audit(&raw, dup.as_bytes(), SYNTHETIC), Err(InvalidManifest));
        let nested = v.replace(
            "\"mode\":\"mark_only_no_exp_gold_items\"",
            "\"mode\":\"mark_only_no_exp_gold_items\",\"mode\":\"mark_only_no_exp_gold_items\"",
        );
        assert_ne!(nested, v);
        assert_eq!(
            audit(&raw, nested.as_bytes(), SYNTHETIC),
            Err(InvalidManifest)
        );
        assert_eq!(
            audit(&[b' '; 1], &vec![b' '; MAX_BYTES + 1], SYNTHETIC),
            Err(InvalidManifest)
        );
    }

    // This is an explicit local-only test opt-in. Default tests do not open
    // any path or read any private environment variable. No manifest data,
    // private paths, parser details, or IDs are printed, including on error.
    fn read_private(var: &str) -> Vec<u8> {
        let path =
            std::env::var_os(var).unwrap_or_else(|| panic!("private manifest path required"));
        let file =
            std::fs::File::open(path).unwrap_or_else(|_| panic!("private manifest unavailable"));
        let mut data = Vec::new();
        file.take((MAX_BYTES as u64) + 1)
            .read_to_end(&mut data)
            .unwrap_or_else(|_| panic!("private manifest read failed"));
        assert!(data.len() <= MAX_BYTES, "private manifest too large");
        data
    }
    #[test]
    #[ignore = "explicit private local paths only; no CI or resource publication"]
    fn private_pair_aggregate_only() {
        let a = read_private("STARTER_COUPON_AUDIT_V1");
        let b = read_private("STARTER_COUPON_AUDIT_V2");
        let expected = Counts(671, 208, 1925, 18);
        let Counts(main, achievement, excluded, protected) = audit(&a, &b, expected)
            .unwrap_or_else(|_| panic!("private coupon manifest inconsistent"));
        println!(
            "STARTER_COUPON_STRUCTURE_PASS main={main} achievement={achievement} excluded={excluded} protected={protected}"
        );
    }
}
