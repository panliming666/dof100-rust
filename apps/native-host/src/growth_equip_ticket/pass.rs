//! Only CommitWithPassFact(type=13), its required refresh and login fact30.
//! Claims, purchases, rewards and unrelated mission facts stay with their owners.
use crate::store::StoreError;
use base64::{Engine, engine::general_purpose::STANDARD};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use serde_json::{Map, Value};
use std::sync::OnceLock;

#[derive(Clone, Default, Deserialize, Serialize)]
#[serde(default, rename_all = "PascalCase")]
struct MissionRow {
    id: i32,
    count: i32,
    ready: bool,
    claimed: bool,
}
#[derive(Clone, Default, Deserialize, Serialize)]
#[serde(default, rename_all = "PascalCase")]
struct RaidReceipt {
    entered: i64,
    r#type: i32,
    param: i32,
}
fn read_claimed<'de, D: Deserializer<'de>>(input: D) -> Result<Option<Vec<u8>>, D::Error> {
    let value = Option::<String>::deserialize(input)?;
    value
        .map(|value| {
            // Original Utf8JsonReader accepts exactly TAB/LF/CR/SPACE here.
            let value = value
                .bytes()
                .filter(|b| !matches!(b, 9 | 10 | 13 | 32))
                .collect::<Vec<_>>();
            STANDARD.decode(value).map_err(serde::de::Error::custom)
        })
        .transpose()
}
fn write_claimed<S: Serializer>(value: &Option<Vec<u8>>, output: S) -> Result<S::Ok, S::Error> {
    value
        .as_ref()
        .map(|value| STANDARD.encode(value))
        .serialize(output)
}
fn read_reserved<'de, D: Deserializer<'de>>(
    input: D,
) -> Result<Option<Map<String, Value>>, D::Error> {
    let value = Option::<Map<String, Value>>::deserialize(input)?;
    value
        .map(|value| {
            let mut result = Map::new();
            for (key, value) in value {
                let key = key
                    .parse::<i32>()
                    .map_err(serde::de::Error::custom)?
                    .to_string();
                let value = if value.is_null() {
                    Value::Null
                } else {
                    let record: RaidReceipt =
                        serde_json::from_value(value).map_err(serde::de::Error::custom)?;
                    serde_json::to_value(record).map_err(serde::de::Error::custom)?
                };
                result.insert(key, value);
            }
            Ok(result)
        })
        .transpose()
}
#[derive(Clone, Deserialize, Serialize)]
#[serde(default, rename_all = "PascalCase")]
struct State {
    account_id: Option<String>,
    revision: i64,
    level: i32,
    experience: i32,
    premium: bool,
    luxury_purchased: bool,
    #[serde(deserialize_with = "read_claimed", serialize_with = "write_claimed")]
    claimed: Option<Vec<u8>>,
    weekly_anchor: i64,
    anchor_day: i64,
    day: i64,
    week: i64,
    last_login_day: i64,
    last_clear_character: i32,
    last_clear_entry: i64,
    #[serde(deserialize_with = "read_reserved")]
    reserved_raid: Option<Map<String, Value>>,
    daily: Option<Vec<Option<MissionRow>>>,
    weekly: Option<Vec<Option<MissionRow>>>,
    seasonal: Option<Vec<Option<MissionRow>>>,
}
impl Default for State {
    fn default() -> Self {
        Self {
            account_id: Some(String::new()),
            revision: 0,
            level: 1,
            experience: 0,
            premium: false,
            luxury_purchased: false,
            claimed: Some(vec![0; 28]),
            weekly_anchor: -1,
            anchor_day: -1,
            day: -1,
            week: -1,
            last_login_day: -1,
            last_clear_character: 0,
            last_clear_entry: 0,
            reserved_raid: Some(Map::new()),
            daily: Some(Vec::new()),
            weekly: Some(Vec::new()),
            seasonal: Some(Vec::new()),
        }
    }
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Mission {
    id: i32,
    required: i32,
    r#type: i32,
    param: i32,
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Catalog {
    missions: Vec<Mission>,
    daily: Vec<Vec<i32>>,
    weekly: Vec<Vec<i32>>,
    seasonal: Vec<i32>,
    weekly_claim_limit: usize,
}
fn catalog() -> Result<&'static Catalog, StoreError> {
    static DATA: OnceLock<Result<Catalog, StoreError>> = OnceLock::new();
    DATA.get_or_init(|| {
        let root: Value = serde_json::from_str(include_str!(
            "../../resources/native-entry/growth-equip-pass-catalog.json"
        ))
        .map_err(|_| StoreError::InvalidRecord)?;
        if root["Schema"] != 1 || root["SourceCommit"] != "fd72e69992bcdf9cf46257469944832420df8a28"
        {
            return Err(StoreError::InvalidRecord);
        };
        let data: Catalog = serde_json::from_value(root["Production"].clone())
            .map_err(|_| StoreError::InvalidRecord)?;
        if data.daily.len() != 127
            || data.weekly.len() != 18
            || data.seasonal.len() != 32
            || data
                .daily
                .iter()
                .chain(&data.weekly)
                .any(|rows| rows.len() != 6)
            || data.missions.len() != 2
            || data.missions.iter().any(|m| {
                !matches!(
                    (m.id, m.required, m.r#type, m.param),
                    (10, 1, 13, -1) | (23, 3, 30, -1)
                )
            })
        {
            return Err(StoreError::InvalidRecord);
        };
        Ok(data)
    })
    .as_ref()
    .map_err(Clone::clone)
}
pub fn day(seconds: i64) -> i64 {
    seconds.wrapping_add(7200) / 86400
}
fn week(day: i64) -> i64 {
    day.wrapping_sub(day % 7)
}
fn allowed(state: &State, day: i64) -> bool {
    state.day <= day && state.last_login_day <= day
}
fn valid(state: &State) -> bool {
    state
        .claimed
        .as_ref()
        .is_some_and(|value| value.len() == 28)
        && state.daily.is_some()
        && state.weekly.is_some()
        && state.seasonal.is_some()
}
fn new_rows(ids: &[i32]) -> Vec<Option<MissionRow>> {
    ids.iter()
        .map(|&id| {
            Some(MissionRow {
                id,
                ..MissionRow::default()
            })
        })
        .collect()
}
fn row_refs(values: &Option<Vec<Option<MissionRow>>>) -> Result<Vec<&MissionRow>, StoreError> {
    values
        .as_ref()
        .ok_or(StoreError::InvalidRecord)?
        .iter()
        .map(|row| row.as_ref().ok_or(StoreError::InvalidRecord))
        .collect()
}
fn apply(state: &mut State, kind: i32, count: i32) -> Result<bool, StoreError> {
    if count <= 0 {
        return Ok(false);
    };
    if state.daily.is_none() || state.weekly.is_none() || state.seasonal.is_none() {
        return Err(StoreError::InvalidRecord);
    }
    let catalog = catalog()?;
    let mut changed = false;
    for row in state
        .daily
        .iter_mut()
        .chain(&mut state.weekly)
        .chain(&mut state.seasonal)
        .flatten()
    {
        let row = row.as_mut().ok_or(StoreError::InvalidRecord)?;
        if row.claimed {
            continue;
        };
        let Some(mission) = catalog
            .missions
            .iter()
            .find(|mission| mission.id == row.id && mission.r#type == kind && mission.param == -1)
        else {
            continue;
        };
        let next = i64::from(mission.required).min(i64::from(row.count) + i64::from(count)) as i32;
        if next != row.count {
            row.count = next;
            row.ready = next >= mission.required;
            changed = true;
        }
    }
    Ok(changed)
}
fn refresh(state: &mut State, today: i64) -> Result<bool, StoreError> {
    if !allowed(state, today) {
        return Ok(false);
    };
    let catalog = catalog()?;
    let current_week = week(today);
    let mut changed = false;
    if state.anchor_day < 0 {
        state.anchor_day = current_week;
        state.weekly_anchor = current_week;
        changed = true;
    } else if state.weekly_anchor < 0 {
        let rounds = (state.week.wrapping_sub(state.anchor_day) / 7).max(0);
        if state.week >= 0 && state.day >= 0 {
            state.week = week(state.day);
        }
        state.weekly_anchor = (if state.week >= 0 {
            state.week
        } else {
            current_week
        })
        .wrapping_sub(7 * (rounds % catalog.weekly.len() as i64));
        changed = true;
    }
    if state.day < today {
        let index = today
            .wrapping_sub(state.anchor_day)
            .rem_euclid(catalog.daily.len() as i64) as usize;
        state.daily = Some(new_rows(&catalog.daily[index]));
        state.day = today;
        changed = true;
    }
    if state.week < current_week {
        let index = (current_week.wrapping_sub(state.weekly_anchor) / 7)
            .rem_euclid(catalog.weekly.len() as i64) as usize;
        state.weekly = Some(new_rows(&catalog.weekly[index]));
        state.week = current_week;
        changed = true;
    }
    if state
        .seasonal
        .as_ref()
        .ok_or(StoreError::InvalidRecord)?
        .is_empty()
    {
        state.seasonal = Some(new_rows(&catalog.seasonal));
        changed = true;
    }
    if state.last_login_day < today {
        apply(state, 30, 1)?;
        state.last_login_day = today;
        changed = true;
    }
    Ok(changed)
}
fn committed_fact(state: &mut State, count: i32, seconds: i64) -> Result<bool, StoreError> {
    if !valid(state) || !allowed(state, day(seconds)) {
        return Ok(false);
    };
    let refreshed = refresh(state, day(seconds))?;
    Ok(apply(state, 13, count)? || refreshed)
}
/// Actual type13 staging; return unchanged globals for the source's early
/// guards/no-change branches. A real caller saves these globals with its row
/// in the same existing transaction, so a rejected row cannot keep a fact.
pub fn stage(
    globals: &Value,
    owner: &str,
    count: i32,
    enabled: bool,
    seconds: i64,
) -> Result<Value, StoreError> {
    if !enabled || count <= 0 {
        return Ok(globals.clone());
    };
    let root = globals.as_object().ok_or(StoreError::InvalidRecord)?;
    let old = match root.get("BattlePass") {
        None => None,
        Some(book) => book
            .as_object()
            .ok_or(StoreError::InvalidRecord)?
            .get(owner),
    };
    let mut state = match old.filter(|old| !old.is_null()) {
        None => State {
            account_id: Some(owner.to_owned()),
            ..State::default()
        },
        Some(old) => {
            serde_json::from_value::<State>(old.clone()).map_err(|_| StoreError::InvalidRecord)?
        }
    };
    if state.account_id.as_deref() != Some(owner)
        || state.revision == i64::MAX
        || !valid(&state)
        || !allowed(&state, day(seconds))
    {
        return Ok(globals.clone());
    };
    if !committed_fact(&mut state, count, seconds)? {
        return Ok(globals.clone());
    };
    state.revision = state.revision.wrapping_add(1);
    let mut next = globals.clone();
    let root = next.as_object_mut().ok_or(StoreError::InvalidRecord)?;
    let book = root
        .entry("BattlePass")
        .or_insert_with(|| Value::Object(Map::new()))
        .as_object_mut()
        .ok_or(StoreError::InvalidRecord)?;
    book.insert(
        owner.to_owned(),
        serde_json::to_value(state).map_err(|_| StoreError::InvalidRecord)?,
    );
    Ok(next)
}
/// Original pure ApplyCommittedPassFact comparison entry; no revision bump or
/// storage is claimed here. Kept separate from the guard/staging API above.
pub fn apply_source(raw: &str, count: i32, seconds: i64) -> Result<(bool, String), StoreError> {
    let mut state: State = serde_json::from_str(raw).map_err(|_| StoreError::InvalidRecord)?;
    let changed = committed_fact(&mut state, count, seconds)?;
    Ok((
        changed,
        crate::source_state_json::state(
            &serde_json::to_value(state).map_err(|_| StoreError::InvalidRecord)?,
        )?,
    ))
}
pub fn canonical_source(raw: &str) -> Result<String, StoreError> {
    let state: State = serde_json::from_str(raw).map_err(|_| StoreError::InvalidRecord)?;
    crate::source_state_json::state(
        &serde_json::to_value(state).map_err(|_| StoreError::InvalidRecord)?,
    )
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ViewMarker {
    pub character: u16,
    pub day: i64,
    pub revision: i64,
}
pub struct ViewPlan {
    pub globals: Value,
    pub needs_save: bool,
    pub marker: ViewMarker,
    pub first: bool,
    state: State,
}
pub fn login_recorded(globals: &Value, owner: &str, seconds: i64) -> Result<bool, StoreError> {
    let Some(raw) = globals.get("BattlePass").and_then(|book| book.get(owner)) else {
        return Ok(false);
    };
    let state: State =
        serde_json::from_value(raw.clone()).map_err(|_| StoreError::InvalidRecord)?;
    let today = day(seconds);
    Ok(state.day >= today && state.last_login_day >= today && state.weekly_anchor >= 0)
}
/// C507's original post-dispatch RefreshPassView. A required independent
/// SaveBattlePass is kept visible; callers must not send its view if CAS fails.
pub fn view(
    globals: &Value,
    owner: &str,
    character: u16,
    previous: Option<&ViewMarker>,
    seconds: i64,
) -> Result<Option<ViewPlan>, StoreError> {
    let today = day(seconds);
    let book = globals
        .get("BattlePass")
        .map(|book| book.as_object().ok_or(StoreError::InvalidRecord))
        .transpose()?;
    let raw = book.and_then(|book| book.get(owner));
    let current_revision = match raw {
        None => -1,
        Some(value) => {
            if value.is_null() {
                return Err(StoreError::InvalidRecord);
            };
            value
                .get("Revision")
                .map_or(Some(0), Value::as_i64)
                .ok_or(StoreError::InvalidRecord)?
        }
    };
    if previous.is_some_and(|shown| {
        shown.character == character && shown.day == today && shown.revision == current_revision
    }) {
        return Ok(None);
    };
    let mut state = match raw {
        None => State {
            account_id: Some(owner.to_owned()),
            ..State::default()
        },
        Some(value) => {
            serde_json::from_value::<State>(value.clone()).map_err(|_| StoreError::InvalidRecord)?
        }
    };
    if state.account_id.as_deref() != Some(owner)
        || state.claimed.as_ref().is_none_or(|value| value.len() != 28)
        || !allowed(&state, today)
    {
        return Ok(None);
    };
    let refreshed = refresh(&mut state, today)?;
    let lengths = (
        state.daily.as_ref().ok_or(StoreError::InvalidRecord)?.len(),
        state
            .weekly
            .as_ref()
            .ok_or(StoreError::InvalidRecord)?
            .len(),
        state
            .seasonal
            .as_ref()
            .ok_or(StoreError::InvalidRecord)?
            .len(),
    );
    if lengths != (6, 6, 32) {
        return Ok(None);
    };
    if refreshed
        && (!(1..=100).contains(&state.level) || state.experience < 0 || state.revision == i64::MAX)
    {
        return Ok(None);
    };
    let mut next = globals.clone();
    if refreshed {
        state.revision = state
            .revision
            .checked_add(1)
            .ok_or(StoreError::InvalidRecord)?;
        let root = next.as_object_mut().ok_or(StoreError::InvalidRecord)?;
        let book = root
            .entry("BattlePass")
            .or_insert_with(|| Value::Object(Map::new()))
            .as_object_mut()
            .ok_or(StoreError::InvalidRecord)?;
        book.insert(
            owner.to_owned(),
            serde_json::to_value(&state).map_err(|_| StoreError::InvalidRecord)?,
        );
    }
    Ok(Some(ViewPlan {
        globals: next,
        needs_save: refreshed,
        marker: ViewMarker {
            character,
            day: state.day,
            revision: state.revision,
        },
        first: previous.is_none_or(|shown| shown.character != character || shown.day != state.day),
        state,
    }))
}
impl ViewPlan {
    pub fn hint_packets(
        &self,
        neo_dimension_enabled: bool,
    ) -> Result<Vec<crate::town_entry::EntryPacket>, StoreError> {
        self.first_hints(neo_dimension_enabled)?
            .into_iter()
            .map(|text| {
                Ok(crate::town_entry::EntryPacket {
                    class: 0,
                    opcode: 488,
                    body: crate::town_entry::activity_body(&text, false)?,
                    compressed: false,
                })
            })
            .collect()
    }
    /// Build one body at its send boundary; a malformed later row must retain
    /// the preceding successful packets and leave the view mark unchanged.
    pub fn packet(&self, index: usize) -> Result<crate::town_entry::EntryPacket, StoreError> {
        let (opcode, body) = match index {
            0 => {
                let mut body = vec![0; 21];
                body[0] = u8::from(self.state.premium);
                body[4..8].copy_from_slice(&(self.state.level as u32).to_le_bytes());
                body[8..12].copy_from_slice(&(self.state.experience as u32).to_le_bytes());
                (1850, body)
            }
            1 => {
                let mut body = vec![0; 529];
                let mut offset = 0;
                for row in self
                    .state
                    .daily
                    .iter()
                    .chain(&self.state.weekly)
                    .chain(&self.state.seasonal)
                    .flatten()
                {
                    let row = row.as_ref().ok_or(StoreError::InvalidRecord)?;
                    body[offset..offset + 2].copy_from_slice(&(row.id as u16).to_le_bytes());
                    body[offset + 4..offset + 8].copy_from_slice(&(row.count as u32).to_le_bytes());
                    body[offset + 8] = u8::from(row.ready);
                    body[offset + 9] = u8::from(row.claimed);
                    offset += 12;
                }
                let claimed = self
                    .state
                    .weekly
                    .as_ref()
                    .ok_or(StoreError::InvalidRecord)?
                    .iter()
                    .map(|row| {
                        row.as_ref()
                            .map(|row| usize::from(row.claimed))
                            .ok_or(StoreError::InvalidRecord)
                    })
                    .sum::<Result<usize, _>>()?;
                body[528] = u8::from(claimed >= catalog()?.weekly_claim_limit);
                (1851, body)
            }
            2 => (
                1852,
                self.state
                    .claimed
                    .clone()
                    .ok_or(StoreError::InvalidRecord)?,
            ),
            _ => return Err(StoreError::InvalidRecord),
        };
        Ok(crate::town_entry::EntryPacket {
            class: 0,
            opcode,
            body,
            compressed: false,
        })
    }
    /// Invoke only after adopting marker following the third packet.
    pub fn first_hints(&self, neo_dimension_enabled: bool) -> Result<Vec<String>, StoreError> {
        if !self.first {
            return Ok(Vec::new());
        };
        let daily = row_refs(&self.state.daily)?;
        let weekly = row_refs(&self.state.weekly)?;
        let seasonal = row_refs(&self.state.seasonal)?;
        let mut result = Vec::new();
        if let Some(row) = daily
            .iter()
            .find(|row| row.id == 14 && !row.claimed && !row.ready)
        {
            result.push(format!(
                "探险记 · 公会贡献度 {}/150，单人通关推荐地下城每次计 10 点，不需要加入公会。",
                row.count
            ));
        }
        if daily
            .iter()
            .any(|row| row.id == 19 && !row.claimed && !row.ready)
        {
            result.push(
                "探险记 · 进入公会大厅也可单人完成。解锁赫顿玛尔后，从城镇走进月光酒馆即可。"
                    .to_owned(),
            );
        }
        if !neo_dimension_enabled {
            let week = weekly
                .iter()
                .any(|row| row.id == 85 && !row.claimed && !row.ready)
                && weekly.iter().filter(|row| row.claimed).count() < catalog()?.weekly_claim_limit;
            let season = seasonal
                .iter()
                .any(|row| matches!(row.id, 86 | 87) && !row.claimed && !row.ready);
            if week || season {
                result.push(format!(
                    "探险记 · 魂·异界尚未开启。{}{}",
                    if week {
                        "每周任务可选其他项目。"
                    } else {
                        ""
                    },
                    if season {
                        "相关赛季任务需等该活动开启后通关。"
                    } else {
                        ""
                    }
                ));
            }
        }
        Ok(result)
    }
}

/// A disabled pass is not refreshed or rewritten on C4. Admission here covers
/// retained, well-formed original ledgers only; all bytes stay in the world.
pub(crate) fn retained_closed_ledger(value: &Value, owner: &str) -> Result<(), StoreError> {
    let state: State =
        serde_json::from_value(value.clone()).map_err(|_| StoreError::InvalidRecord)?;
    if state.account_id.as_deref() != Some(owner)
        || state.revision < 0
        || !(1..=100).contains(&state.level)
        || state.experience < 0
        || state.claimed.as_ref().is_none_or(|bytes| bytes.len() != 28)
        || state.daily.as_ref().is_none_or(|rows| rows.len() != 6)
        || state.weekly.as_ref().is_none_or(|rows| rows.len() != 6)
        || state.seasonal.as_ref().is_none_or(|rows| rows.len() != 32)
        || state.reserved_raid.is_none()
    {
        return Err(StoreError::InvalidRecord);
    }
    for row in state
        .daily
        .iter()
        .chain(&state.weekly)
        .chain(&state.seasonal)
        .flatten()
    {
        let row = row.as_ref().ok_or(StoreError::InvalidRecord)?;
        if row.count < 0
            || !catalog()?
                .missions
                .iter()
                .any(|mission| mission.id == row.id)
        {
            return Err(StoreError::InvalidRecord);
        }
    }
    Ok(())
}
