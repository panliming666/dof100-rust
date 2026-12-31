//! Offline validation of derived ordinary-public stage metadata.
//! No runtime caller, permission, StageManifest conversion, or route activation.
//! The input remains metadata: all native source gates remain independent.
use serde::{
    Deserialize, Deserializer,
    de::{self, MapAccess, Visitor},
};
use std::{
    collections::{BTreeMap, BTreeSet},
    fmt,
};

const MAX_BYTES: usize = 16 * 1024 * 1024;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct InvalidOpenList;

type Checked<T> = Result<T, InvalidOpenList>;

fn need(ok: bool) -> Checked<()> {
    if ok { Ok(()) } else { Err(InvalidOpenList) }
}

fn required_option<'de, D: Deserializer<'de>, T: Deserialize<'de>>(
    d: D,
) -> Result<Option<T>, D::Error> {
    Option::<T>::deserialize(d)
}

#[derive(Clone, Eq, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Region {
    worldmap_id: u32,
    path: String,
    minimum_account_stage: u8,
}

#[derive(Clone, Eq, PartialEq, Ord, PartialOrd, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Worldmap {
    worldmap_id: u32,
    #[serde(deserialize_with = "required_option")]
    required_quest_id: Option<i64>,
}

#[derive(Clone, Eq, PartialEq, Deserialize)]
#[serde(untagged)]
enum ScriptAtom {
    Int(i64),
    Text(String),
}

type ScriptFields = BTreeMap<String, Vec<Vec<ScriptAtom>>>;

fn script_fields<'de, D: Deserializer<'de>>(d: D) -> Result<ScriptFields, D::Error> {
    struct Unique;
    impl<'de> Visitor<'de> for Unique {
        type Value = ScriptFields;
        fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.write_str("unique script fields")
        }
        fn visit_map<M: MapAccess<'de>>(self, mut m: M) -> Result<Self::Value, M::Error> {
            let mut out = BTreeMap::new();
            while let Some((k, v)) = m.next_entry::<String, Vec<Vec<ScriptAtom>>>()? {
                if out.insert(k, v).is_some() {
                    return Err(de::Error::custom("duplicate script field"));
                }
            }
            Ok(out)
        }
    }
    d.deserialize_map(Unique)
}

#[derive(Clone, Eq, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Entry {
    id: u32,
    path: String,
    name: String,
    minimum_required_level: u8,
    basis_level: u8,
    recommended_level: Vec<u8>,
    dungeon_type: Vec<String>,
    required_item_sections: Vec<Vec<i64>>,
    precondition_tags: Vec<String>,
    worldmap_entries: Vec<Worldmap>,
    named_normal_raid: bool,
    challenge: bool,
    #[serde(deserialize_with = "script_fields")]
    script_fields: ScriptFields,
    minimum_account_stage: u8,
    ordinary_public_entries: Vec<Worldmap>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Stage {
    account_stage: u8,
    character_level_cap: u8,
    cumulative: bool,
    allowed_dungeon_ids: Vec<u32>,
    entries: Vec<Entry>,
    blocked_public_dungeon_ids: Vec<u32>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Application {
    account_tier_must_come_from_persistent_account_stage: bool,
    actual_character_must_meet_native_minimum_level: bool,
    preserve_native_quest_job_growth_item_difficulty_and_party_conditions: bool,
    coupon_completion_does_not_grant_account_stages: bool,
    unlisted_dungeon_handling: String,
    special_and_raid_handlers_remain_separate: bool,
    do_not_use_basis_level_as_admission_level: bool,
    #[serde(rename = "stage90IncludesStage86Maps")]
    stage90_includes_stage86_maps: bool,
}

// Preserve all parsed metadata, but expose only aggregate counts. In particular
// do not implement Debug, Serialize, or a conversion into any effective policy.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct RawOpenList {
    schema_version: u32,
    generated: String,
    source_sha256: String,
    status: String,
    scope: String,
    previously_approved_per_dungeon_whitelist: bool,
    not_an_unconditional_unlock_list: bool,
    ordinary_classifier: String,
    ordinary_worldmap_regions: Vec<Region>,
    application: Application,
    stage86: Stage,
    stage90: Stage,
    #[serde(rename = "newlyAllowedAt90Ids")]
    newly_allowed_at90_ids: Vec<u32>,
    clarification: String,
    native_worldmap_preconditions_file: String,
    full_dungeon_metadata_file: String,
    normal_daily_and_other_special_modes_file: String,
}

pub(crate) struct ValidatedOpenList(RawOpenList);

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct OpenListCounts {
    pub(crate) stage86: usize,
    pub(crate) stage90: usize,
    pub(crate) added90: usize,
}

impl ValidatedOpenList {
    pub(crate) fn counts(&self) -> OpenListCounts {
        OpenListCounts {
            stage86: self.0.stage86.entries.len(),
            stage90: self.0.stage90.entries.len(),
            added90: self.0.newly_allowed_at90_ids.len(),
        }
    }
}

fn ids(values: &[u32]) -> Checked<BTreeSet<u32>> {
    let unique: BTreeSet<_> = values.iter().copied().collect();
    need(unique.len() == values.len() && !unique.contains(&0))?;
    Ok(unique)
}

fn worldmaps(values: &[Worldmap]) -> Checked<BTreeSet<&Worldmap>> {
    let unique: BTreeSet<_> = values.iter().collect();
    need(!unique.is_empty() && unique.len() == values.len())?;
    need(values.iter().all(|w| {
        w.worldmap_id != 0
            && w.required_quest_id
                .is_none_or(|q| (-1..=i64::from(u32::MAX)).contains(&q))
    }))?;
    Ok(unique)
}

fn valid_text(s: &str) -> bool {
    !s.is_empty()
}

type Regions<'a> = BTreeMap<u32, &'a Region>;
type Entries<'a> = BTreeMap<u32, &'a Entry>;

fn audit_stage<'a>(
    s: &'a Stage,
    stage: u8,
    regions: &Regions<'_>,
) -> Checked<(Entries<'a>, BTreeSet<u32>)> {
    need(s.account_stage == stage && s.character_level_cap == stage && s.cumulative)?;
    let allowed = ids(&s.allowed_dungeon_ids)?;
    let blocked = ids(&s.blocked_public_dungeon_ids)?;
    let entries: Entries<'_> = s.entries.iter().map(|e| (e.id, e)).collect();
    need(entries.len() == s.entries.len())?;
    need(
        entries.keys().copied().collect::<BTreeSet<_>>() == allowed
            && allowed.is_disjoint(&blocked),
    )?;
    let mut paths = BTreeSet::new();
    for e in entries.values() {
        need(e.id != 0 && valid_text(&e.path) && valid_text(&e.name) && paths.insert(&e.path))?;
        need(
            (1..=100).contains(&e.minimum_required_level)
                && (1..=100).contains(&e.basis_level)
                && e.recommended_level.iter().all(|v| (1..=100).contains(v))
                && e.dungeon_type
                    .iter()
                    .chain(&e.precondition_tags)
                    .all(|s| valid_text(s))
                && e.script_fields.keys().all(|s| valid_text(s)),
        )?;
        // Source scripts and item-section integer rows remain uninterpreted metadata.
        let _item_sections = &e.required_item_sections;
        need(
            !e.named_normal_raid
                && !e.challenge
                && matches!(e.minimum_account_stage, 86 | 90)
                && e.minimum_account_stage <= stage,
        )?;
        let public = worldmaps(&e.ordinary_public_entries)?;
        let all = worldmaps(&e.worldmap_entries)?;
        need(public.is_subset(&all))?;
        let mut minimum_region = None;
        for w in public {
            let r = regions.get(&w.worldmap_id).ok_or(InvalidOpenList)?;
            minimum_region = Some(minimum_region.map_or(r.minimum_account_stage, |v: u8| {
                v.min(r.minimum_account_stage)
            }));
        }
        // Verify the supplied derived classification internally. This is not a
        // admission rule, does not interpret any quest, and ignores basisLevel.
        let required = e
            .minimum_required_level
            .max(minimum_region.ok_or(InvalidOpenList)?);
        need(
            required <= e.minimum_account_stage
                && e.minimum_account_stage == if required <= 86 { 86 } else { 90 },
        )?;
    }
    Ok((entries, blocked))
}

/// Read-only bounded bytes, strictly typed metadata. No actual route query,
/// source identifier output, runtime registration, or persisted policy change.
pub(crate) fn validate_open_list(raw: &[u8]) -> Checked<ValidatedOpenList> {
    need(raw.len() <= MAX_BYTES)?;
    let d: RawOpenList = serde_json::from_slice(raw).map_err(|_| InvalidOpenList)?;
    need(
        d.schema_version == 1
            && !d.previously_approved_per_dungeon_whitelist
            && d.not_an_unconditional_unlock_list
            && d.source_sha256.len() == 64
            && d.source_sha256
                .bytes()
                .all(|b| b.is_ascii_digit() || matches!(b, b'a'..=b'f')),
    )?;
    need(
        [
            &d.generated,
            &d.status,
            &d.scope,
            &d.ordinary_classifier,
            &d.clarification,
            &d.native_worldmap_preconditions_file,
            &d.full_dungeon_metadata_file,
            &d.normal_daily_and_other_special_modes_file,
        ]
        .into_iter()
        .all(|s| valid_text(s)),
    )?;
    let app = &d.application;
    need(
        app.account_tier_must_come_from_persistent_account_stage
            && app.actual_character_must_meet_native_minimum_level
            && app.preserve_native_quest_job_growth_item_difficulty_and_party_conditions
            && app.coupon_completion_does_not_grant_account_stages
            && app.special_and_raid_handlers_remain_separate
            && app.do_not_use_basis_level_as_admission_level
            && app.stage90_includes_stage86_maps
            && valid_text(&app.unlisted_dungeon_handling),
    )?;
    let regions: Regions<'_> = d
        .ordinary_worldmap_regions
        .iter()
        .map(|r| (r.worldmap_id, r))
        .collect();
    need(
        regions.len() == d.ordinary_worldmap_regions.len()
            && regions.values().all(|r| {
                r.worldmap_id != 0
                    && valid_text(&r.path)
                    && matches!(r.minimum_account_stage, 86 | 90)
            }),
    )?;
    let (a, a_blocked) = audit_stage(&d.stage86, 86, &regions)?;
    let (b, b_blocked) = audit_stage(&d.stage90, 90, &regions)?;
    need(a.iter().all(|(id, e)| b.get(id) == Some(e)))?;
    let added: BTreeSet<_> = b
        .keys()
        .filter(|&&id| !a.contains_key(&id))
        .copied()
        .collect();
    need(added == a_blocked && added == ids(&d.newly_allowed_at90_ids)? && b_blocked.is_empty())?;
    need(
        b.iter()
            .all(|(id, e)| e.minimum_account_stage == if a.contains_key(id) { 86 } else { 90 }),
    )?;
    Ok(ValidatedOpenList(d))
}

/// Independently reviewed operator pin. No client representation or permission.
#[derive(Clone, Copy)]
pub(crate) struct OpenListPin<'a> {
    pub(crate) artifact_sha256: &'a str,
    pub(crate) upstream_sha256: &'a str,
    pub(crate) schema_version: u32,
    pub(crate) catalog_version: u8,
}

/// Verify exact artifact bytes and the independently pinned upstream declaration.
/// Catalog pairing is a trusted operator assertion, not an inferred route map.
/// The result is still opaque offline metadata, not a StageManifest or authority.
pub(crate) fn validate_pinned_open_list(
    raw: &[u8],
    pin: &OpenListPin<'_>,
) -> Checked<ValidatedOpenList> {
    use sha2::{Digest, Sha256};

    need(raw.len() <= MAX_BYTES)?;
    need(
        pin.schema_version == 1
            && pin.catalog_version
                == dof100_domain::native_stage_ordinary_catalog::CLASSIFICATION_VERSION,
    )?;
    need(format!("{:x}", Sha256::digest(raw)) == pin.artifact_sha256)?;
    let approved = validate_open_list(raw)?;
    need(
        approved.0.schema_version == pin.schema_version
            && approved.0.source_sha256 == pin.upstream_sha256,
    )?;
    Ok(approved)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json};

    // Two invented local metadata rows, no source catalog or actual policy.
    fn row(id: u32, stage: u8, region: u32) -> Value {
        let w = json!({"worldmapId":region,"requiredQuestId":null});
        json!({"id":id,"path":format!("fixture/{id}"),"name":"fixture","minimumRequiredLevel":1,
            "basisLevel":92,"recommendedLevel":[],"dungeonType":[],"requiredItemSections":[],
            "preconditionTags":[],"worldmapEntries":[w.clone()],"namedNormalRaid":false,
            "challenge":false,"scriptFields":{"fixture":[[1,"metadata"]]},"minimumAccountStage":stage,
            "ordinaryPublicEntries":[w]})
    }
    fn sample() -> Value {
        let a = row(1, 86, 1);
        let b = row(2, 90, 2);
        json!({
            "schemaVersion":1,"generated":"fixture","sourceSha256":"0".repeat(64),
            "status":"fixture","scope":"fixture","previouslyApprovedPerDungeonWhitelist":false,
            "notAnUnconditionalUnlockList":true,"ordinaryClassifier":"fixture",
            "ordinaryWorldmapRegions":[{"worldmapId":1,"path":"fixture1","minimumAccountStage":86},
                {"worldmapId":2,"path":"fixture2","minimumAccountStage":90}],
            "application":{"accountTierMustComeFromPersistentAccountStage":true,
                "actualCharacterMustMeetNativeMinimumLevel":true,
                "preserveNativeQuestJobGrowthItemDifficultyAndPartyConditions":true,
                "couponCompletionDoesNotGrantAccountStages":true,"unlistedDungeonHandling":"fixture",
                "specialAndRaidHandlersRemainSeparate":true,"doNotUseBasisLevelAsAdmissionLevel":true,
                "stage90IncludesStage86Maps":true},
            "stage86":{"accountStage":86,"characterLevelCap":86,"cumulative":true,
                "allowedDungeonIds":[1],"entries":[a.clone()],"blockedPublicDungeonIds":[2]},
            "stage90":{"accountStage":90,"characterLevelCap":90,"cumulative":true,
                "allowedDungeonIds":[1,2],"entries":[a,b],"blockedPublicDungeonIds":[]},
            "newlyAllowedAt90Ids":[2],"clarification":"fixture","nativeWorldmapPreconditionsFile":"fixture",
            "fullDungeonMetadataFile":"fixture","normalDailyAndOtherSpecialModesFile":"fixture"
        })
    }
    fn accepted(v: &Value) -> bool {
        validate_open_list(&serde_json::to_vec(v).unwrap()).is_ok()
    }

    #[test]
    fn cumulative_metadata_and_exact_original_fields() {
        let v = sample();
        let actual = validate_open_list(&serde_json::to_vec(&v).unwrap()).unwrap();
        assert_eq!(
            actual.counts(),
            OpenListCounts {
                stage86: 1,
                stage90: 2,
                added90: 1
            }
        );
        assert_eq!(actual.0.stage90.entries[0].basis_level, 92);
        assert_eq!(actual.0.stage90.entries[0].minimum_required_level, 1);
        assert!(
            actual.0.stage90.entries[1].ordinary_public_entries[0]
                .required_quest_id
                .is_none()
        );
        let mut sentinel = v;
        for stage in ["stage86", "stage90"] {
            sentinel[stage]["entries"][0]["worldmapEntries"][0]["requiredQuestId"] = json!(-1);
            sentinel[stage]["entries"][0]["ordinaryPublicEntries"][0]["requiredQuestId"] =
                json!(-1);
        }
        assert!(accepted(&sentinel));
    }

    #[test]
    fn rejects_inconsistent_or_ambiguous_metadata() {
        let v = sample();
        for (path, value) in [
            ("/stage90/allowedDungeonIds", json!([1, 2, 2])),
            ("/stage90/entries/0/name", json!("changed")),
            ("/stage86/blockedPublicDungeonIds", json!([])),
            ("/newlyAllowedAt90Ids", json!([])),
            (
                "/application/actualCharacterMustMeetNativeMinimumLevel",
                json!(false),
            ),
            ("/stage90/entries/1/namedNormalRaid", json!(true)),
            ("/stage90/entries/1/minimumAccountStage", json!(86)),
            (
                "/stage90/entries/1/ordinaryPublicEntries/0/worldmapId",
                json!(3),
            ),
            ("/stage90/entries/0/minimumRequiredLevel", json!(true)),
            ("/schemaVersion", json!(2)),
            ("/previouslyApprovedPerDungeonWhitelist", json!(true)),
            ("/notAnUnconditionalUnlockList", json!(false)),
            ("/stage90/characterLevelCap", json!(86)),
        ] {
            let mut bad = v.clone();
            *bad.pointer_mut(path).unwrap() = value;
            assert!(!accepted(&bad), "accepted inconsistent synthetic metadata");
        }
        let mut duplicate = v.clone();
        duplicate["stage90"]["entries"]
            .as_array_mut()
            .unwrap()
            .push(row(1, 86, 1));
        assert!(!accepted(&duplicate));
        let mut unknown = v.clone();
        unknown["stage90"]["entries"][0]["unknown"] = json!(true);
        assert!(!accepted(&unknown));
        let mut missing = v.clone();
        missing["stage90"]["entries"][1]["worldmapEntries"][0]
            .as_object_mut()
            .unwrap()
            .remove("requiredQuestId");
        assert!(!accepted(&missing));
        let raw = serde_json::to_string(&v).unwrap();
        assert!(
            validate_open_list(
                raw.replacen(
                    "\"schemaVersion\":1",
                    "\"schemaVersion\":1,\"schemaVersion\":1",
                    1
                )
                .as_bytes()
            )
            .is_err()
        );
        assert!(
            validate_open_list(
                raw.replacen(
                    "\"scriptFields\":{\"fixture\":[[1,\"metadata\"]]}",
                    "\"scriptFields\":{\"fixture\":[[1,\"metadata\"]],\"fixture\":[]}",
                    1
                )
                .as_bytes()
            )
            .is_err()
        );
    }

    #[test]
    fn independently_pinned_artifact_source_and_catalog() {
        use sha2::{Digest, Sha256};

        let v = sample();
        let raw = serde_json::to_vec(&v).unwrap();
        let hash = format!("{:x}", Sha256::digest(&raw));
        let source = "0".repeat(64);
        let pin = OpenListPin {
            artifact_sha256: &hash,
            upstream_sha256: &source,
            schema_version: 1,
            catalog_version: dof100_domain::native_stage_ordinary_catalog::CLASSIFICATION_VERSION,
        };
        assert_eq!(
            validate_pinned_open_list(&raw, &pin).unwrap().counts(),
            OpenListCounts {
                stage86: 1,
                stage90: 2,
                added90: 1,
            }
        );
        assert!(validate_pinned_open_list(&serde_json::to_vec_pretty(&v).unwrap(), &pin).is_err());
        let wrong_source = "1".repeat(64);
        assert!(
            validate_pinned_open_list(
                &raw,
                &OpenListPin {
                    upstream_sha256: &wrong_source,
                    ..pin
                }
            )
            .is_err()
        );
        assert!(
            validate_pinned_open_list(
                &raw,
                &OpenListPin {
                    schema_version: 2,
                    ..pin
                }
            )
            .is_err()
        );
        assert!(
            validate_pinned_open_list(
                &raw,
                &OpenListPin {
                    catalog_version: 0,
                    ..pin
                }
            )
            .is_err()
        );
    }

    #[test]
    #[ignore = "explicit private inputs and independent operator pins only; no policy or runtime"]
    fn actual_private_pinned_open_list_counts() {
        use std::io::Read;

        let path = std::env::var_os("DNF100_PRIVATE_OPEN_LIST_AUDIT_PATH")
            .expect("explicit private audit file required");
        let artifact = std::env::var("DNF100_PRIVATE_OPEN_LIST_ARTIFACT_SHA256")
            .expect("explicit artifact pin required");
        let upstream = std::env::var("DNF100_PRIVATE_OPEN_LIST_UPSTREAM_SHA256")
            .expect("explicit upstream pin required");
        let schema_version = std::env::var("DNF100_PRIVATE_OPEN_LIST_SCHEMA_VERSION")
            .ok()
            .and_then(|v| v.parse().ok())
            .expect("explicit schema pin required");
        let catalog_version = std::env::var("DNF100_PRIVATE_OPEN_LIST_CATALOG_VERSION")
            .ok()
            .and_then(|v| v.parse().ok())
            .expect("explicit catalog pin required");
        let pin = OpenListPin {
            artifact_sha256: &artifact,
            upstream_sha256: &upstream,
            schema_version,
            catalog_version,
        };
        let input = std::fs::File::open(path).expect("private audit file unreadable");
        let mut raw = Vec::new();
        input
            .take(MAX_BYTES as u64 + 1)
            .read_to_end(&mut raw)
            .expect("private audit file unreadable");
        let counts = validate_pinned_open_list(&raw, &pin)
            .expect("private metadata pin audit failed")
            .counts();
        println!(
            "NATIVE_ORDINARY_OPEN_LIST_PIN_AUDIT_PASS stage86={} stage90={} new90={}",
            counts.stage86, counts.stage90, counts.added90
        );
    }

    #[test]
    #[ignore = "explicit local private metadata audit only, never a runtime or policy test"]
    fn actual_private_open_list_counts() {
        use std::io::Read;
        let path = std::env::var_os("DNF100_PRIVATE_OPEN_LIST_AUDIT_PATH")
            .expect("explicit private audit file required");
        let input = std::fs::File::open(path).expect("private audit file unreadable");
        let mut raw = Vec::new();
        input
            .take(MAX_BYTES as u64 + 1)
            .read_to_end(&mut raw)
            .expect("private audit file unreadable");
        let counts = validate_open_list(&raw)
            .expect("private metadata audit failed")
            .counts();
        println!(
            "NATIVE_ORDINARY_OPEN_LIST_AUDIT_PASS stage86={} stage90={} new90={}",
            counts.stage86, counts.stage90, counts.added90
        );
    }
}
