//! Explicit local operator launch policy. Read-only parsing/file loading only.
//! No live registration, client config, account proof, route activation or writer.
//! A parsed rule can only classify existing source-known domain content; it
//! is never original eligibility or a permission to enter.
use dof100_domain::{
    content_stage::ContentStage,
    native_stage_manifest::{StageContentKey, StageManifest, StageManifestError, StageRule},
    native_stage_ordinary_catalog::{CLASSIFICATION_VERSION, OrdinaryDungeonIdentity},
    raid_admission::RaidMode,
    stage_cap_progression::stage_chain_spec,
    stage_launch_policy::StageLaunch,
};
use serde::{Deserialize, Serialize};
#[path = "stage_realm_continuity.rs"]
pub mod continuity;
use std::{fs::File, io::Read, path::Path};

const SCHEMA_VERSION: u32 = 1;
const MAX_BYTES: usize = 262_144;
const MAX_RULES: usize = 4096;

/// An error is explicitly not historical/default mode. The startup owner
/// must retain the failure and not activate staged business behavior.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LaunchConfigError {
    ReadUnavailable,
    NotRegularFile,
    TooLarge,
    TooManyRules,
    Malformed,
    UnsupportedVersion,
    UnsupportedRelease,
    UnsupportedRequirement,
    InvalidManifest(StageManifestError),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StagedRuntimePending;

/// Immutable parsed configuration. No public rule/stage mutation or
/// constructor from arbitrary client input exists.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LaunchConfig {
    launch: StageLaunch,
    rule_version: Option<u32>,
    manifest: StageManifest,
    continuity: Option<continuity::ManifestCommitment>,
}

impl LaunchConfig {
    pub fn launch(&self) -> StageLaunch {
        self.launch
    }

    pub fn rule_version(&self) -> Option<u32> {
        self.rule_version
    }

    pub fn manifest(&self) -> &StageManifest {
        &self.manifest
    }

    /// Temporary startup readiness boundary. Until the reviewed staged
    /// account lifecycle and all ordinary restrictions are wired, an explicit
    /// staged config MUST NOT launch live legacy gameplay.
    pub fn require_live_startup_ready(&self) -> Result<(), StagedRuntimePending> {
        match self.launch {
            StageLaunch::Legacy => Ok(()),
            StageLaunch::Staged { .. } => Err(StagedRuntimePending),
        }
    }

    pub(crate) fn historical() -> Self {
        Self {
            launch: StageLaunch::Legacy,
            rule_version: None,
            manifest: StageManifest::default(),
            continuity: None,
        }
    }
}

#[derive(Deserialize)]
#[serde(tag = "mode", rename_all = "snake_case", deny_unknown_fields)]
enum RawConfig {
    Historical {
        schema_version: u32,
    },
    Staged {
        schema_version: u32,
        rule_version: u32,
        catalog_version: u8,
        release_highest: u8,
        rules: Vec<RawRule>,
    },
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct RawRule {
    key: RawKey,
    required_stage: u8,
}

/// Exact closed identity set; no arbitrary string-to-route or ID-to-era
/// inference. The existing manifest validates source-known membership.
#[derive(Deserialize, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
enum RawKey {
    Tutorial { job: u8, dungeon: u32 },
    Story { quest: u16, dungeon: u32, maze: u8 },
    OrdinaryBase { dungeon: u32 },
    OrdinaryAntonHunt { dungeon: u32, maze: u8 },
    OrdinaryLukeHunt { dungeon: u32, maze: u8 },
    RaidFirstMap { mode: RawRaidMode, map: u32 },
    Hunt { quest: u16, dungeon: u32 },
    Clear { quest: u16, dungeon: u32 },
    ShopOffer { shop: u32, item: u32 },
    ProductionRecipe { recipe: u32 },
    QuestOffer { quest: u16 },
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
enum RawRaidMode {
    OzmaNormal,
    OzmaGuide,
    OzmaSquad,
    SiroccoNormal,
    SiroccoHard,
    SiroccoGuide,
    SiroccoSquad,
}

impl From<RawRaidMode> for RaidMode {
    fn from(mode: RawRaidMode) -> Self {
        match mode {
            RawRaidMode::OzmaNormal => Self::OzmaNormal,
            RawRaidMode::OzmaGuide => Self::OzmaGuide,
            RawRaidMode::OzmaSquad => Self::OzmaSquad,
            RawRaidMode::SiroccoNormal => Self::SiroccoNormal,
            RawRaidMode::SiroccoHard => Self::SiroccoHard,
            RawRaidMode::SiroccoGuide => Self::SiroccoGuide,
            RawRaidMode::SiroccoSquad => Self::SiroccoSquad,
        }
    }
}

impl From<RawKey> for StageContentKey {
    fn from(key: RawKey) -> Self {
        use OrdinaryDungeonIdentity as D;
        match key {
            RawKey::Tutorial { job, dungeon } => Self::Tutorial { job, dungeon },
            RawKey::Story {
                quest,
                dungeon,
                maze,
            } => Self::Story {
                quest,
                dungeon,
                maze,
            },
            RawKey::OrdinaryBase { dungeon } => Self::OrdinaryDungeon(D::Base { dungeon }),
            RawKey::OrdinaryAntonHunt { dungeon, maze } => {
                Self::OrdinaryDungeon(D::AntonHunt { dungeon, maze })
            }
            RawKey::OrdinaryLukeHunt { dungeon, maze } => {
                Self::OrdinaryDungeon(D::LukeHunt { dungeon, maze })
            }
            RawKey::RaidFirstMap { mode, map } => Self::RaidFirstMap {
                mode: mode.into(),
                map,
            },
            RawKey::Hunt { quest, dungeon } => Self::Hunt { quest, dungeon },
            RawKey::Clear { quest, dungeon } => Self::Clear { quest, dungeon },
            RawKey::ShopOffer { shop, item } => Self::ShopOffer { shop, item },
            RawKey::ProductionRecipe { recipe } => Self::ProductionRecipe { recipe },
            RawKey::QuestOffer { quest } => Self::QuestOffer { quest },
        }
    }
}

/// Parse trusted local configuration bytes. None means a genuinely absent
/// configured input, not an input read/parse error. The file adapter below
/// distinguishes those conditions. No rules are inferred even for known maps.
pub fn parse_local_launch_config(raw: Option<&[u8]>) -> Result<LaunchConfig, LaunchConfigError> {
    use LaunchConfigError as E;
    let Some(raw) = raw else {
        return Ok(LaunchConfig::historical());
    };
    if raw.len() > MAX_BYTES {
        return Err(E::TooLarge);
    }
    let raw: RawConfig = serde_json::from_slice(raw).map_err(|_| E::Malformed)?;
    match raw {
        RawConfig::Historical { schema_version } => {
            if schema_version != SCHEMA_VERSION {
                return Err(E::UnsupportedVersion);
            }
            Ok(LaunchConfig::historical())
        }
        RawConfig::Staged {
            schema_version,
            rule_version,
            catalog_version,
            release_highest,
            rules,
        } => {
            let rule86 = stage_chain_spec(ContentStage::Level86).ok_or(E::UnsupportedVersion)?;
            let rule90 = stage_chain_spec(ContentStage::Level90).ok_or(E::UnsupportedVersion)?;
            if schema_version != SCHEMA_VERSION
                || rule_version != rule86.rule_version()
                || rule_version != rule90.rule_version()
                || catalog_version != CLASSIFICATION_VERSION
            {
                return Err(E::UnsupportedVersion);
            }
            let release =
                ContentStage::try_from(release_highest).map_err(|_| E::UnsupportedRelease)?;
            if !matches!(release, ContentStage::Level86 | ContentStage::Level90) {
                // 95 and 100 are supported stage identities but not release
                // ceilings of the initially approved launch configuration.
                return Err(E::UnsupportedRelease);
            }
            if rules.len() > MAX_RULES {
                return Err(E::TooManyRules);
            }
            let commitment = continuity::commitment(
                schema_version,
                rule_version,
                catalog_version,
                release_highest,
                &rules,
            )
            .map_err(|_| E::Malformed)?;
            let rules = rules
                .into_iter()
                .map(|rule| {
                    Ok(StageRule {
                        key: rule.key.into(),
                        required_stage: ContentStage::try_from(rule.required_stage)
                            .map_err(|_| E::UnsupportedRequirement)?,
                    })
                })
                .collect::<Result<Vec<_>, E>>()?;
            let manifest = StageManifest::from_server_config(&rules).map_err(E::InvalidManifest)?;
            Ok(LaunchConfig {
                launch: StageLaunch::Staged {
                    release_highest: release,
                },
                rule_version: Some(rule_version),
                manifest,
                continuity: Some(commitment),
            })
        }
    }
}

/// Future startup code may supply only its explicitly configured, trusted
/// local path, never a path supplied by a game client. No path is historical;
/// an explicit path that cannot be read is an error (including NotFound).
/// No file is created or edited. No caller or startup activation is added.
pub fn load_local_launch_config(path: Option<&Path>) -> Result<LaunchConfig, LaunchConfigError> {
    use LaunchConfigError as E;
    let Some(path) = path else {
        return parse_local_launch_config(None);
    };
    let metadata = std::fs::metadata(path).map_err(|_| E::ReadUnavailable)?;
    if !metadata.is_file() {
        return Err(E::NotRegularFile);
    }
    if metadata.len() > MAX_BYTES as u64 {
        return Err(E::TooLarge);
    }
    let file = File::open(path).map_err(|_| E::ReadUnavailable)?;
    let metadata = file.metadata().map_err(|_| E::ReadUnavailable)?;
    if !metadata.is_file() {
        return Err(E::NotRegularFile);
    }
    let mut bytes = Vec::new();
    file.take(MAX_BYTES as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| E::ReadUnavailable)?;
    parse_local_launch_config(Some(&bytes))
}

#[cfg(test)]
mod tests {
    use super::*;
    use ContentStage::{Level86, Level90, Level95, Level100};
    use dof100_domain::stage_launch_policy::DungeonStageRestriction as D;

    fn staged(release_highest: u8, rules: &str) -> String {
        format!(
            r#"{{"mode":"staged","schema_version":1,"rule_version":1,"catalog_version":1,"release_highest":{release_highest},"rules":{rules}}}"#
        )
    }

    fn parse(text: &str) -> Result<LaunchConfig, LaunchConfigError> {
        parse_local_launch_config(Some(text.as_bytes()))
    }

    const BASE: StageContentKey =
        StageContentKey::OrdinaryDungeon(OrdinaryDungeonIdentity::Base { dungeon: 3 });
    const ANTON: StageContentKey =
        StageContentKey::OrdinaryDungeon(OrdinaryDungeonIdentity::AntonHunt {
            dungeon: 9595,
            maze: 0,
        });
    const LUKE: StageContentKey =
        StageContentKey::OrdinaryDungeon(OrdinaryDungeonIdentity::LukeHunt {
            dungeon: 5054,
            maze: 0,
        });

    #[test]
    fn only_genuinely_absent_or_valid_explicit_historical_mode_is_legacy() {
        let absent = load_local_launch_config(None).unwrap();
        let explicit = parse(r#"{"mode":"historical","schema_version":1}"#).unwrap();
        assert_eq!(absent, explicit);
        assert_eq!(absent.launch(), StageLaunch::Legacy);
        assert_eq!(absent.rule_version(), None);
        assert_eq!(absent.manifest().configured_stage(BASE), None);
        for bad in [
            "",
            "{}",
            "null",
            r#"{"mode":"legacy","schema_version":1}"#,
            r#"{"mode":"historical","schema_version":1,"rules":[]}"#,
            r#"{"mode":"historical","schema_version":1,"schema_version":1}"#,
        ] {
            assert_eq!(parse(bad), Err(LaunchConfigError::Malformed));
        }
        assert_eq!(
            parse(r#"{"mode":"historical","schema_version":2}"#),
            Err(LaunchConfigError::UnsupportedVersion)
        );
    }

    #[test]
    fn exact_86_or_90_release_and_explicit_future_requirements_remain_restrictive() {
        let rules = r#"[
            {"key":{"kind":"ordinary_base","dungeon":3},"required_stage":86},
            {"key":{"kind":"ordinary_anton_hunt","dungeon":9595,"maze":0},"required_stage":90},
            {"key":{"kind":"ordinary_luke_hunt","dungeon":5054,"maze":0},"required_stage":95},
            {"key":{"kind":"raid_first_map","mode":"sirocco_guide","map":100000387},"required_stage":100}
        ]"#;
        for (number, release) in [(86, Level86), (90, Level90)] {
            let config = parse(&staged(number, rules)).unwrap();
            assert_eq!(config.rule_version(), Some(1));
            assert_eq!(
                config.launch(),
                StageLaunch::Staged {
                    release_highest: release
                }
            );
            assert_eq!(config.manifest().configured_stage(BASE), Some(Level86));
            assert_eq!(config.manifest().configured_stage(ANTON), Some(Level90));
            assert_eq!(config.manifest().configured_stage(LUKE), Some(Level95));
            assert_eq!(
                config
                    .manifest()
                    .configured_stage(StageContentKey::RaidFirstMap {
                        mode: RaidMode::SiroccoGuide,
                        map: 100000387,
                    }),
                Some(Level100)
            );
            assert_eq!(
                config.launch().evaluate_existing(
                    Some(Level100),
                    86,
                    config.manifest(),
                    LUKE,
                    true
                ),
                D::ReleaseNotOpen
            );
            assert_eq!(
                config.launch().evaluate_existing(
                    Some(Level86),
                    86,
                    config.manifest(),
                    BASE,
                    false
                ),
                D::ExistingDenied
            );
        }
        let empty = parse(&staged(90, "[]")).unwrap();
        assert_eq!(empty.manifest().configured_stage(BASE), None);
        assert_eq!(
            empty
                .launch()
                .evaluate_existing(Some(Level90), 86, empty.manifest(), BASE, true),
            D::UnknownDungeonRequirement
        );
        for release in [0, 85, 87, 91, 95, 100] {
            assert_eq!(
                parse(&staged(release, "[]")),
                Err(LaunchConfigError::UnsupportedRelease)
            );
        }
    }

    #[test]
    fn malformed_rules_unknown_identities_duplicates_and_versions_fail_closed() {
        let ordinary = r#"{"key":{"kind":"ordinary_base","dungeon":3},"required_stage":86}"#;
        assert!(matches!(
            parse(&staged(90, &format!("[{ordinary},{ordinary}]"))),
            Err(LaunchConfigError::InvalidManifest(
                StageManifestError::DuplicateKey(BASE)
            ))
        ));
        let wrong = r#"[{"key":{"kind":"ordinary_base","dungeon":9595},"required_stage":86}]"#;
        assert!(matches!(
            parse(&staged(90, wrong)),
            Err(LaunchConfigError::InvalidManifest(
                StageManifestError::UnknownSourceKey(_)
            ))
        ));
        for bad in [
            r#"[{"key":{"kind":"ordinary_base","dungeon":3,"maze":0},"required_stage":86}]"#,
            r#"[{"key":{"kind":"arbitrary","dungeon":3},"required_stage":86}]"#,
            r#"[{"key":{"kind":"ordinary_luke_hunt","dungeon":5054},"required_stage":86}]"#,
            r#"[{"key":{"kind":"raid_first_map","mode":"anton","map":210},"required_stage":86}]"#,
            r#"[{"key":{"kind":"ordinary_base","dungeon":3},"required_stage":"86"}]"#,
        ] {
            assert_eq!(parse(&staged(90, bad)), Err(LaunchConfigError::Malformed));
        }
        assert_eq!(
            parse(&staged(
                90,
                r#"[{"key":{"kind":"ordinary_base","dungeon":3},"required_stage":87}]"#
            )),
            Err(LaunchConfigError::UnsupportedRequirement)
        );
        for field in ["schema_version", "rule_version", "catalog_version"] {
            let invalid =
                staged(90, "[]").replace(&format!("\"{field}\":1"), &format!("\"{field}\":2"));
            assert_eq!(parse(&invalid), Err(LaunchConfigError::UnsupportedVersion));
        }
        assert_eq!(
            parse_local_launch_config(Some(&vec![b' '; MAX_BYTES + 1])),
            Err(LaunchConfigError::TooLarge)
        );
    }
    #[test]
    fn every_existing_nonordinary_key_kind_maps_without_inventing_identity() {
        use dof100_domain::{SERIA_SHOP, SeriaOffer};
        let item = SeriaOffer::ITEMS[0];
        let rules = serde_json::json!([
            {"key":{"kind":"tutorial","job":9,"dungeon":10001},"required_stage":86},
            {"key":{"kind":"story","quest":3581,"dungeon":91,"maze":0},"required_stage":86},
            {"key":{"kind":"hunt","quest":3520,"dungeon":80},"required_stage":90},
            {"key":{"kind":"clear","quest":6400,"dungeon":7601},"required_stage":95},
            {"key":{"kind":"shop_offer","shop":SERIA_SHOP,"item":item},"required_stage":86},
            {"key":{"kind":"production_recipe","recipe":5101},"required_stage":90},
            {"key":{"kind":"quest_offer","quest":4873},"required_stage":90}
        ]);
        let config = parse(&staged(90, &rules.to_string())).unwrap();
        for (key, stage) in [
            (
                StageContentKey::Tutorial {
                    job: 9,
                    dungeon: 10001,
                },
                Level86,
            ),
            (
                StageContentKey::Story {
                    quest: 3581,
                    dungeon: 91,
                    maze: 0,
                },
                Level86,
            ),
            (
                StageContentKey::Hunt {
                    quest: 3520,
                    dungeon: 80,
                },
                Level90,
            ),
            (
                StageContentKey::Clear {
                    quest: 6400,
                    dungeon: 7601,
                },
                Level95,
            ),
            (
                StageContentKey::ShopOffer {
                    shop: SERIA_SHOP,
                    item,
                },
                Level86,
            ),
            (StageContentKey::ProductionRecipe { recipe: 5101 }, Level90),
            (StageContentKey::QuestOffer { quest: 4873 }, Level90),
        ] {
            assert!(key.is_source_known());
            assert_eq!(config.manifest().configured_stage(key), Some(stage));
        }
    }

    #[test]
    fn valid_staged_configuration_is_not_yet_live_startup_ready() {
        assert_eq!(
            load_local_launch_config(None)
                .unwrap()
                .require_live_startup_ready(),
            Ok(())
        );
        assert_eq!(
            parse(r#"{"mode":"historical","schema_version":1}"#)
                .unwrap()
                .require_live_startup_ready(),
            Ok(())
        );
        for release in [86, 90] {
            let config = parse(&staged(release, "[]")).unwrap();
            assert_eq!(
                config.require_live_startup_ready(),
                Err(StagedRuntimePending)
            );
            assert_eq!(config.rule_version(), Some(1));
        }
    }
}
