//! First-load elite binding and the trace-run deployment observation.
use crate::{
    adventure_account::{account_challenges, normalized_account},
    store::{CharacterRecord, NativeAccountSnapshot, StoreError},
};
use dof100_domain::FatigueDay;
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, BTreeSet};
fn invalid() -> StoreError {
    StoreError::InvalidRecord
}
#[derive(Clone, Default, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(default, rename_all = "PascalCase")]
pub struct EliteMember {
    pub character: i32,
    pub skills: Option<Vec<i32>>,
}
#[derive(Clone, Default, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(default, rename_all = "PascalCase")]
pub struct EliteParty {
    pub group: i32,
    pub members: Option<Vec<Option<EliteMember>>>,
}
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "PascalCase")]
pub struct DarkDeployment {
    pub floor: i32,
    pub source_dungeon: u32,
    pub first_map: u32,
    pub character: i32,
    pub checked_deployment: bool,
    pub deployed: Option<EliteParty>,
}
pub struct EliteDeploymentContext<'a> {
    pub account: &'a str,
    pub dungeon_id: u32,
    pub map_id: u32,
    pub elite_owner: i32,
    pub party_id: u32,
    /// The source SoloRaidSquad result, including real paid admission identity.
    pub solo_raid_squad: bool,
    pub loaded: Option<&'a EliteParty>,
    pub dark: Option<&'a DarkDeployment>,
}
pub struct EliteDeploymentPlan {
    pub globals: Value,
    pub changed: bool,
    pub dark: Option<DarkDeployment>,
}
pub fn group_of(dungeon: u32) -> i32 {
    match dungeon {
        9650 | 100000342 | 100000548 | 400000897..=400000916 => 1,
        100000447..=100000476 | 100000527 | 400001556..=400001560 => 2,
        _ => 0,
    }
}
fn grow(row: &CharacterRecord) -> Result<u8, StoreError> {
    let state = row.state()?;
    let mut grow = state
        .get("grow_type")
        .map_or(Some(0), Value::as_u64)
        .and_then(|v| u8::try_from(v).ok())
        .ok_or_else(invalid)?;
    if matches!(row.job, 9 | 10) && grow & 15 == 1 {
        grow &= 0xf0;
    }
    Ok(grow)
}
pub fn career_key(row: &CharacterRecord) -> Result<i32, StoreError> {
    let branch = if matches!(row.job, 9 | 10) {
        1
    } else {
        grow(row)? & 15
    };
    Ok(i32::from(row.job) * 16 + i32::from(branch))
}
pub fn eligible_key(row: &CharacterRecord) -> Result<Option<i32>, StoreError> {
    const FLAGS: [u8; 16] = [62, 30, 62, 62, 30, 30, 30, 30, 62, 2, 2, 62, 30, 30, 30, 30];
    if row.level != 100 || usize::from(row.job) >= FLAGS.len() {
        return Ok(None);
    }
    let grow = grow(row)?;
    let branch = if matches!(row.job, 9 | 10) {
        1
    } else {
        grow & 15
    };
    Ok((matches!(grow >> 4 & 7, 2 | 3)
        && i32::from(FLAGS[usize::from(row.job)]) & (1 << branch) != 0)
        .then_some(i32::from(row.job) * 16 + i32::from(branch)))
}
fn decimal_key(key: &str) -> Result<i32, StoreError> {
    let digits = key
        .strip_prefix('-')
        .or_else(|| key.strip_prefix('+'))
        .unwrap_or(key);
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return Err(invalid());
    }
    key.parse().map_err(|_| invalid())
}
fn pairs<T: DeserializeOwned>(value: Option<&Value>) -> Result<Option<Vec<(i32, T)>>, StoreError> {
    let Some(value) = value else {
        return Ok(Some(Vec::new()));
    };
    if value.is_null() {
        return Ok(None);
    }
    let mut rows: Vec<(i32, T)> = Vec::new();
    for (key, value) in value.as_object().ok_or_else(invalid)? {
        let key = decimal_key(key)?;
        let value = serde_json::from_value(value.clone()).map_err(|_| invalid())?;
        if let Some(prior) = rows.iter_mut().find(|p| p.0 == key) {
            prior.1 = value;
        } else {
            rows.push((key, value));
        }
    }
    Ok(Some(rows))
}
struct Selections {
    groups: Option<Vec<(i32, Option<EliteParty>)>>,
    day: i32,
    deployed: Option<Vec<(i32, i32)>>,
}
impl Selections {
    fn read(raw: Option<&Value>, today: i32) -> Result<Self, StoreError> {
        let text = raw
            .filter(|v| !v.is_null())
            .map_or(Ok(""), |v| v.as_str().ok_or_else(invalid))?;
        let mut root = if text.is_empty() {
            json!({})
        } else {
            serde_json::from_str(text).map_err(|_| invalid())?
        };
        if root.is_null() {
            root = json!({});
        }
        root.as_object().ok_or_else(invalid)?;
        let mut state = Self {
            groups: pairs(root.get("Groups"))?,
            day: root
                .get("Day")
                .map_or(Some(0), Value::as_i64)
                .and_then(|v| i32::try_from(v).ok())
                .ok_or_else(invalid)?,
            deployed: pairs(root.get("Deployed"))?,
        };
        if state.day < today {
            state.day = today;
            state.deployed.as_mut().ok_or_else(invalid)?.clear();
        }
        Ok(state)
    }
    fn serialize(&self) -> Result<String, StoreError> {
        fn map<T: Serialize>(rows: &Option<Vec<(i32, T)>>) -> Result<Value, StoreError> {
            let Some(rows) = rows else {
                return Ok(Value::Null);
            };
            let mut map = Map::new();
            for (key, value) in rows {
                map.insert(
                    key.to_string(),
                    serde_json::to_value(value).map_err(|_| invalid())?,
                );
            }
            Ok(Value::Object(map))
        }
        Ok(
            json!({"Groups":map(&self.groups)?,"Day":self.day,"Deployed":map(&self.deployed)?})
                .to_string(),
        )
    }
    fn visible(&self, candidates: &BTreeMap<i32, i32>) -> Result<Vec<EliteParty>, StoreError> {
        let mut parties = Vec::new();
        let mut used = BTreeSet::new();
        let groups = self.groups.as_ref().ok_or_else(invalid)?;
        for group in 1..=2 {
            let mut members = vec![None; 3];
            let mut jobs = BTreeSet::new();
            if let Some((_, saved)) = groups.iter().find(|p| p.0 == group) {
                let saved = saved.as_ref().ok_or_else(invalid)?;
                let saved = saved.members.as_ref().ok_or_else(invalid)?;
                for (index, member) in saved.iter().take(3).enumerate() {
                    let Some(member) = member else {
                        continue;
                    };
                    let Some(&job) = candidates.get(&member.character) else {
                        continue;
                    };
                    let deployed = self
                        .deployed
                        .as_ref()
                        .ok_or_else(invalid)?
                        .iter()
                        .find(|p| p.0 == member.character)
                        .map_or(group, |p| p.1);
                    if deployed != group || used.contains(&member.character) || !jobs.insert(job) {
                        continue;
                    }
                    used.insert(member.character);
                    members[index] = Some(member.clone());
                }
            }
            parties.push(EliteParty {
                group,
                members: Some(members),
            });
        }
        Ok(parties)
    }
}
pub fn visible_parties(
    snapshot: &NativeAccountSnapshot,
    now: i64,
) -> Result<Vec<EliteParty>, StoreError> {
    let accounts = snapshot.globals.get("AdventureAccounts");
    if accounts.is_some_and(|v| !v.is_object()) {
        return Err(invalid());
    }
    let previous = accounts
        .and_then(|a| a.get(&snapshot.account.id))
        .filter(|v| !v.is_null());
    let account = normalized_account(previous, now)?;
    let today = i32::try_from(FatigueDay::from_unix_seconds(now).ordinal() + 719_162)
        .map_err(|_| invalid())?;
    let state = Selections::read(account.get("EliteState"), today)?;
    let mut candidates = BTreeMap::new();
    for row in snapshot
        .characters
        .iter()
        .filter(|r| r.account_id == snapshot.account.id)
    {
        if let Some(key) = eligible_key(row)?
            && candidates.insert(i32::from(row.id), key).is_some()
        {
            return Err(invalid());
        }
    }
    state.visible(&candidates)
}
/// Original N1762, including holes and dictionary-only legacy records that do
/// not belong to either visible group. The source does not compact APC slots.
pub fn elite1762_body(snapshot: &NativeAccountSnapshot, now: i64) -> Result<Vec<u8>, StoreError> {
    let parties = visible_parties(snapshot, now)?;
    let mut out = vec![0; 1 + parties.len() * 0x213];
    out[0] = parties.len() as u8;
    for (index, party) in parties.iter().enumerate() {
        let block = &mut out[1 + index * 0x213..1 + (index + 1) * 0x213];
        block[13..15].copy_from_slice(&(party.group as u16).to_le_bytes());
        block[35..51].fill(255);
        let members = party.members.as_ref().ok_or_else(invalid)?;
        for slot in 1..=3usize {
            let Some(member) = members.get(slot - 1).ok_or_else(invalid)?.as_ref() else {
                continue;
            };
            block[35 + slot * 4..39 + slot * 4].copy_from_slice(&member.character.to_le_bytes());
            for (index, skill) in member
                .skills
                .as_ref()
                .ok_or_else(invalid)?
                .iter()
                .take(30)
                .enumerate()
            {
                let at = 51 + 4 * (slot * 30 + index);
                block[at..at + 4].copy_from_slice(&skill.to_le_bytes());
            }
        }
    }
    Ok(out)
}
fn same_deployment(saved: Option<&EliteParty>, current: Option<&EliteParty>) -> bool {
    let (Some(saved), Some(current)) = (saved, current) else {
        return false;
    };
    let (Some(saved_members), Some(current_members)) = (&saved.members, &current.members) else {
        return false;
    };
    saved.group == 1
        && current.group == 1
        && saved_members.len() == 3
        && current_members.len() == 3
        && saved_members.iter().all(Option::is_some)
        && saved_members
            .iter()
            .map(|m| m.as_ref().map_or(0, |m| m.character))
            .eq(current_members
                .iter()
                .map(|m| m.as_ref().map_or(0, |m| m.character)))
}
fn observe(
    context: &EliteDeploymentContext<'_>,
    owner: Option<&CharacterRecord>,
    validated: Option<&EliteParty>,
) -> Option<DarkDeployment> {
    context.dark.map(|source| {
        let mut next = source.clone();
        if next.floor != 0 || next.source_dungeon != 9650 {
            return next;
        }
        if !next.checked_deployment {
            next.checked_deployment = true;
            if context.map_id == next.first_map
                && owner.is_some_and(|r| i32::from(r.id) == next.character)
            {
                next.deployed = validated.cloned();
            }
        }
        if !same_deployment(next.deployed.as_ref(), validated) {
            next.deployed = None;
        }
        next
    })
}
/// Only the C37 first-load caller invokes this hook. A preset alone does not
/// establish loading, and an old service day alone is not a persisted write.
pub fn plan_elite_deployment(
    snapshot: &NativeAccountSnapshot,
    owner: Option<&CharacterRecord>,
    context: &EliteDeploymentContext<'_>,
    now: i64,
) -> Result<EliteDeploymentPlan, StoreError> {
    let group = group_of(context.dungeon_id);
    let mut result = EliteDeploymentPlan {
        globals: snapshot.globals.clone(),
        changed: false,
        dark: None,
    };
    let valid = group != 0
        && context.loaded.is_some_and(|loaded| loaded.group == group)
        && owner.is_some_and(|owner| {
            owner.account_id == context.account
                && owner.account_id == snapshot.account.id
                && context.elite_owner == i32::from(owner.id)
        })
        && (context.party_id == 0 || context.solo_raid_squad);
    if !valid {
        result.dark = observe(context, owner, None);
        return Ok(result);
    }
    let owner = owner.ok_or_else(invalid)?;
    let loaded = context.loaded.ok_or_else(invalid)?;
    let accounts = snapshot.globals.get("AdventureAccounts");
    if accounts.is_some_and(|v| !v.is_object()) {
        return Err(invalid());
    }
    let previous = accounts
        .and_then(|accounts| accounts.get(&owner.account_id))
        .filter(|v| !v.is_null());
    let mut account = normalized_account(previous, now)?;
    let today = i32::try_from(FatigueDay::from_unix_seconds(now).ordinal() + 719_162)
        .map_err(|_| invalid())?;
    let mut state = Selections::read(account.get("EliteState"), today)?;
    let mut candidates = BTreeMap::new();
    for row in snapshot
        .characters
        .iter()
        .filter(|r| r.account_id == owner.account_id)
    {
        if let Some(key) = eligible_key(row)?
            && candidates.insert(i32::from(row.id), key).is_some()
        {
            return Err(invalid());
        }
    }
    let visible = state.visible(&candidates)?;
    let saved = &visible[group as usize - 1];
    let mut present = 0;
    for (index, member) in saved
        .members
        .as_ref()
        .ok_or_else(invalid)?
        .iter()
        .enumerate()
    {
        let Some(member) = member else {
            continue;
        };
        let loaded_member = loaded
            .members
            .as_ref()
            .ok_or_else(invalid)?
            .get(index)
            .ok_or_else(invalid)?
            .as_ref();
        if loaded_member.is_none_or(|m| m.character != member.character)
            || candidates[&member.character] == career_key(owner)?
        {
            continue;
        }
        if member.character != i32::from(owner.id) {
            present += 1;
        }
        let deployed = state.deployed.as_mut().ok_or_else(invalid)?;
        if !deployed.iter().any(|p| p.0 == member.character) {
            deployed.push((member.character, group));
            result.changed = true;
        }
    }
    if result.changed {
        account["EliteState"] = json!(state.serialize()?);
        account = account_challenges(previous, &account, now)?;
        let globals = result.globals.as_object_mut().ok_or_else(invalid)?;
        let accounts = globals
            .entry("AdventureAccounts")
            .or_insert_with(|| json!({}))
            .as_object_mut()
            .ok_or_else(invalid)?;
        accounts.insert(owner.account_id.clone(), account);
    }
    result.dark = observe(
        context,
        Some(owner),
        (group == 1 && present == 3).then_some(loaded),
    );
    Ok(result)
}

/// Original C1718 block reader. Position zero belongs to the owner and is not
/// validated by this command; only the three selectable positions are parsed.
pub fn read_elite_party(body: &[u8]) -> Option<EliteParty> {
    if body.len() != 0x213 {
        return None;
    }
    let group = i32::from(u16::from_le_bytes(body[13..15].try_into().ok()?));
    if !matches!(group, 1 | 2) {
        return None;
    }
    let mut members = Vec::new();
    for slot in 1..=3 {
        if body[15 + slot] != 0 {
            return None;
        }
        let at = 35 + slot * 4;
        let character = i32::from_le_bytes(body[at..at + 4].try_into().ok()?);
        if character == -1 {
            members.push(None);
            continue;
        }
        if character <= 0 {
            return None;
        }
        let mut skills = Vec::new();
        for index in 0..30 {
            let at = 51 + 4 * (slot * 30 + index);
            let skill = i32::from_le_bytes(body[at..at + 4].try_into().ok()?);
            if skill == 0 {
                continue;
            }
            if !(1..512).contains(&skill) {
                return None;
            }
            if !skills.contains(&skill) {
                skills.push(skill);
            }
        }
        members.push(Some(EliteMember {
            character,
            skills: Some(skills),
        }));
    }
    Some(EliteParty {
        group,
        members: Some(members),
    })
}

pub struct EliteEditPlan {
    pub globals: Value,
    pub saved: bool,
    pub changed: bool,
}

/// The MySQL SaveEliteParty store operation. The C1718 caller must apply the
/// source CurrentPlayer/owner/Town guards before invoking this store writer.
/// A refused preset does not persist a lazy daily reset or normalized account.
pub fn plan_elite_edit(
    snapshot: &NativeAccountSnapshot,
    owner: &CharacterRecord,
    party: &EliteParty,
    now: i64,
) -> Result<EliteEditPlan, StoreError> {
    let mut result = EliteEditPlan {
        globals: snapshot.globals.clone(),
        saved: false,
        changed: false,
    };
    if !matches!(party.group, 1 | 2)
        || !snapshot
            .characters
            .iter()
            .any(|row| row.account_id == owner.account_id && row.id == owner.id)
    {
        return Ok(result);
    }
    if owner.account_id != snapshot.account.id {
        return Err(invalid());
    }
    let accounts = snapshot.globals.get("AdventureAccounts");
    if accounts.is_some_and(|v| !v.is_object()) {
        return Err(invalid());
    }
    let previous = accounts
        .and_then(|a| a.get(&owner.account_id))
        .filter(|v| !v.is_null());
    let mut account = normalized_account(previous, now)?;
    let today = i32::try_from(FatigueDay::from_unix_seconds(now).ordinal() + 719_162)
        .map_err(|_| invalid())?;
    let mut state = Selections::read(account.get("EliteState"), today)?;
    let mut candidates = BTreeMap::new();
    for row in snapshot
        .characters
        .iter()
        .filter(|row| row.account_id == owner.account_id)
    {
        if let Some(key) = eligible_key(row)?
            && candidates.insert(i32::from(row.id), key).is_some()
        {
            return Err(invalid());
        }
    }
    let visible = state.visible(&candidates)?;
    let mut used = visible
        .iter()
        .filter(|saved| saved.group != party.group)
        .filter_map(|saved| saved.members.as_ref())
        .flatten()
        .flatten()
        .map(|member| member.character)
        .collect::<BTreeSet<_>>();
    let mut jobs = BTreeSet::new();
    for member in party.members.as_ref().ok_or_else(invalid)?.iter().flatten() {
        let Some(&job) = candidates.get(&member.character) else {
            return Ok(result);
        };
        if !used.insert(member.character) || !jobs.insert(job) {
            return Ok(result);
        }
        let deployed = state
            .deployed
            .as_ref()
            .ok_or_else(invalid)?
            .iter()
            .find(|pair| pair.0 == member.character)
            .map_or(party.group, |pair| pair.1);
        if deployed != party.group {
            return Ok(result);
        }
    }
    let groups = state.groups.as_mut().ok_or_else(invalid)?;
    if let Some(prior) = groups.iter_mut().find(|pair| pair.0 == party.group) {
        prior.1 = Some(party.clone());
    } else {
        groups.push((party.group, Some(party.clone())));
    }
    let serialized = state.serialize()?;
    result.saved = true;
    if account.get("EliteState").and_then(Value::as_str) != Some(serialized.as_str()) {
        account["EliteState"] = json!(serialized);
        account = account_challenges(previous, &account, now)?;
        let accounts = result
            .globals
            .as_object_mut()
            .ok_or_else(invalid)?
            .entry("AdventureAccounts")
            .or_insert_with(|| json!({}))
            .as_object_mut()
            .ok_or_else(invalid)?;
        accounts.insert(owner.account_id.clone(), account);
        result.changed = true;
    }
    Ok(result)
}
