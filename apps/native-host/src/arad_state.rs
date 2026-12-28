//! Native Arad state restoration, preserving runs, receipts and unknown fields.
//! This model does not advance campaigns, grant rewards or publish entry.
use crate::store::StoreError;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "PascalCase")]
pub struct AradAccountState {
    pub roster: AradRosterState,
    pub current: Option<AradPreset>,
    pub active_player: i32,
    pub campaign: AradCampaignState,
    pub gabriel: AradGabrielState,
    pub skills: [i32; 4],
    pub connect_day: i32,
    pub tutorial_gift: bool,
    pub recruited: bool,
    pub first_adventure: i32,
    #[serde(flatten)]
    pub other: BTreeMap<String, Value>,
}
impl Default for AradAccountState {
    fn default() -> Self {
        Self {
            roster: AradRosterState::default(),
            current: None,
            active_player: 0,
            campaign: AradCampaignState::default(),
            gabriel: AradGabrielState::default(),
            skills: [0; 4],
            connect_day: -1,
            tutorial_gift: false,
            recruited: false,
            first_adventure: 0,
            other: BTreeMap::new(),
        }
    }
}
impl AradAccountState {
    pub fn read_native(stored: Option<&str>) -> Result<Self, StoreError> {
        match stored.filter(|s| !s.is_empty()) {
            None => Ok(Self::default()),
            Some(value) => serde_json::from_str(value).map_err(|_| StoreError::InvalidRecord),
        }
    }
    /// The source uses System.Text.Json's default encoder for this nested JSON
    /// string. Preserve its escaped UTF-16 representation on physical writes.
    pub fn write_native(&self) -> Result<String, StoreError> {
        let json = serde_json::to_string(self).map_err(|_| StoreError::InvalidRecord)?;
        let mut escaped = String::with_capacity(json.len());
        let mut chars = json.chars();
        let mut in_string = false;
        while let Some(ch) = chars.next() {
            match ch {
                '"' => {
                    in_string = !in_string;
                    escaped.push(ch);
                }
                '\\' if in_string => {
                    let next = chars.next().ok_or(StoreError::InvalidRecord)?;
                    if next == '"' {
                        escaped.push_str("\\u0022");
                    } else {
                        escaped.push(ch);
                        escaped.push(next);
                        if next == 'u' {
                            for _ in 0..4 {
                                escaped.push(
                                    chars
                                        .next()
                                        .ok_or(StoreError::InvalidRecord)?
                                        .to_ascii_uppercase(),
                                );
                            }
                        }
                    }
                }
                c if in_string
                    && (!c.is_ascii()
                        || c == '\u{7f}'
                        || matches!(c, '<' | '>' | '&' | '\'' | '+' | '\x60')) =>
                {
                    use std::fmt::Write;
                    for unit in c.encode_utf16(&mut [0; 2]) {
                        write!(&mut escaped, "\\u{unit:04X}")
                            .map_err(|_| StoreError::InvalidRecord)?;
                    }
                }
                c => escaped.push(c),
            }
        }
        Ok(escaped)
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "PascalCase")]
pub struct AradRosterState {
    pub heroes: Vec<AradUnit>,
    pub mercenaries: Vec<AradUnit>,
    pub presets: Vec<AradPreset>,
    pub capsules: i32,
    pub last_gold_day: i32,
    pub login_partial_day: i32,
    pub login_paid: i32,
    pub next_id: i32,
    #[serde(flatten)]
    pub other: BTreeMap<String, Value>,
}
impl Default for AradRosterState {
    fn default() -> Self {
        Self {
            heroes: Vec::new(),
            mercenaries: Vec::new(),
            presets: Vec::new(),
            capsules: 0,
            last_gold_day: -1,
            login_partial_day: -1,
            login_paid: 0,
            next_id: 1,
            other: BTreeMap::new(),
        }
    }
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "PascalCase")]
pub struct AradUnit {
    pub id: i32,
    pub job: i32,
    pub grow: i32,
    pub grade: i32,
    pub exp: i32,
    pub reward_level: i32,
    pub base_power: i32,
    #[serde(flatten)]
    pub other: BTreeMap<String, Value>,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "PascalCase")]
pub struct AradSeat {
    pub character: u32,
    pub mercenary: u32,
    pub region: u32,
    #[serde(flatten)]
    pub other: BTreeMap<String, Value>,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "PascalCase")]
pub struct AradPreset {
    pub index: u32,
    pub name: String,
    pub seats: Vec<AradSeat>,
    #[serde(flatten)]
    pub other: BTreeMap<String, Value>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "PascalCase")]
pub struct AradCampaignState {
    pub day: i32,
    pub week: i32,
    pub best: BTreeMap<i32, i32>,
    pub daily_attributes: BTreeMap<i32, Vec<i32>>,
    pub limit_clears: i32,
    pub limit_dungeon: i32,
    pub limit_region: i32,
    pub session_coins: i32,
    pub last_cleared: i32,
    pub conquer_area: i32,
    pub cleared: BTreeSet<i32>,
    pub settled_conquests: BTreeSet<i32>,
    pub claims: BTreeMap<i32, i32>,
    pub formation: BTreeMap<i32, i32>,
    pub rest_count: BTreeMap<i32, i32>,
    pub rest_until: BTreeMap<i32, i64>,
    pub runs: Vec<AradRun>,
    #[serde(flatten)]
    pub other: BTreeMap<String, Value>,
}
impl Default for AradCampaignState {
    fn default() -> Self {
        Self {
            day: -1,
            week: -1,
            best: BTreeMap::new(),
            daily_attributes: BTreeMap::new(),
            limit_clears: 0,
            limit_dungeon: 0,
            limit_region: 0,
            session_coins: 0,
            last_cleared: 0,
            conquer_area: 0,
            cleared: BTreeSet::new(),
            settled_conquests: BTreeSet::new(),
            claims: BTreeMap::new(),
            formation: BTreeMap::new(),
            rest_count: BTreeMap::new(),
            rest_until: BTreeMap::new(),
            runs: Vec::new(),
            other: BTreeMap::new(),
        }
    }
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "PascalCase")]
pub struct AradRun {
    pub dungeon: i32,
    pub day: i32,
    pub week: i32,
    pub power: i32,
    pub matches: i32,
    pub matched_members: i32,
    pub score: i32,
    pub rank: i32,
    pub monster: i32,
    pub seats: Vec<AradSeat>,
    pub attributes: Vec<i32>,
    pub buffs: BTreeMap<String, i32>,
    pub started_at: i64,
    pub last_at: i64,
    pub ends_at: i64,
    pub online_seconds: i64,
    pub ready: bool,
    #[serde(flatten)]
    pub other: BTreeMap<String, Value>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "PascalCase")]
pub struct AradGabrielState {
    pub day: i32,
    pub opens: i32,
    pub item: u32,
    pub sold: bool,
    #[serde(flatten)]
    pub other: BTreeMap<String, Value>,
}
impl Default for AradGabrielState {
    fn default() -> Self {
        Self {
            day: -1,
            opens: 0,
            item: 0,
            sold: false,
            other: BTreeMap::new(),
        }
    }
}
