//! Actual C# AdventureAccount and complete native owner-roster read model.
use crate::store::{CharacterRecord, NativeAccountSnapshot, StoreError, fatigue_day};
use dof100_domain::{
    FatigueDay,
    native_adventure_mastery_level_display::observe_mastery_level,
    native_adventure_progress::{
        ADVENTURE_CAPSULE_CAP, ADVENTURE_POINT_INTERVAL, ADVENTURE_POINT_LIMIT, ADVENTURE_REQUIRED,
        project_observed_team_level,
    },
    native_encoded_name::{VERIFIED_NATIVE_NAME_PROFILE_ID, VerifiedNativeNameProfile},
};
use serde_json::{Value, json};
use std::collections::BTreeMap;

mod display_edit;
pub use display_edit::{DisplayScope, warm_display_edit};

pub struct NativeAdventureProfile {
    pub name: String,
    pub level: u8,
    pub experience: u64,
    pub next: u64,
    pub capsule: u64,
    pub points: i32,
    since: u32,
    block: Vec<u8>,
}
fn unsigned(v: &Value, key: &str, default: u64) -> Result<u64, StoreError> {
    v.get(key)
        .map_or(Some(default), Value::as_u64)
        .ok_or(StoreError::InvalidRecord)
}
fn integer(v: &Value, key: &str, default: i32) -> Result<i32, StoreError> {
    v.get(key)
        .map_or(Some(i64::from(default)), Value::as_i64)
        .and_then(|n| i32::try_from(n).ok())
        .ok_or(StoreError::InvalidRecord)
}
fn raw_growth(row: &CharacterRecord) -> Result<u8, StoreError> {
    let mut grow = u8::try_from(unsigned(&row.state()?, "grow_type", 0)?)
        .map_err(|_| StoreError::InvalidRecord)?;
    if matches!(row.job, 9 | 10) && grow & 15 == 1 {
        grow &= 0xf0;
    }
    Ok(grow)
}
fn branch(row: &CharacterRecord) -> Result<u8, StoreError> {
    Ok(if matches!(row.job, 9 | 10) {
        1
    } else {
        raw_growth(row)? & 15
    })
}
fn stage(row: &CharacterRecord) -> Result<u8, StoreError> {
    Ok(raw_growth(row)? >> 4 & 7)
}
fn codec() -> Result<VerifiedNativeNameProfile, StoreError> {
    VerifiedNativeNameProfile::require(VERIFIED_NATIVE_NAME_PROFILE_ID)
        .map_err(|_| StoreError::InvalidRecord)
}
fn encoded_prefix(text: &str, limit: usize) -> Result<Vec<u8>, StoreError> {
    let codec = codec()?;
    let mut bytes = Vec::new();
    for c in text.chars() {
        let encoded = codec
            .encode_text(c.encode_utf8(&mut [0; 4]))
            .map_err(|_| StoreError::InvalidRecord)?;
        if bytes.len() + encoded.len() > limit {
            break;
        }
        bytes.extend(encoded);
    }
    Ok(bytes)
}
fn i32_at(out: &mut [u8], at: usize, value: i32) {
    out[at..at + 4].copy_from_slice(&value.to_le_bytes());
}
fn u32_at(out: &mut [u8], at: usize, value: u32) {
    out[at..at + 4].copy_from_slice(&value.to_le_bytes());
}
fn u64_at(out: &mut [u8], at: usize, value: u64) {
    out[at..at + 8].copy_from_slice(&value.to_le_bytes());
}

pub(crate) fn team_balance(
    globals: &Value,
    account: &str,
    roster: &[CharacterRecord],
) -> Result<u64, StoreError> {
    let empty = json!({});
    let data = globals
        .get("AdventureAccounts")
        .and_then(|v| v.get(account))
        .unwrap_or(&empty);
    let mut base = unsigned(data, "Retired", 0)?.saturating_add(unsigned(data, "Extra", 0)?);
    for row in roster.iter().filter(|r| r.account_id == account) {
        base = base.saturating_add(row.effective_experience()?);
    }
    let earned = base.saturating_sub(unsigned(data, "Redeemed", 0)?);
    Ok(earned / 100 * 30 + earned % 100 * 30 / 100)
}
pub(crate) fn team_level(mut balance: u64) -> u8 {
    let mut level = 1usize;
    while level < 40 && balance >= ADVENTURE_REQUIRED[level + 1] {
        level += 1;
        balance -= ADVENTURE_REQUIRED[level];
    }
    level as u8
}

// C1468 only displays the current account's eligible source members.
// This is independent of AdventureAccounts currency, display writes or rewards.
pub(crate) fn candidate_request(body: &[u8]) -> bool {
    body.len() == 2 && body[0] < 16
}

fn candidate_rows<'a>(
    rows: &'a [CharacterRecord],
    owner: &str,
    body: &[u8],
) -> Result<Vec<(&'a CharacterRecord, u8)>, StoreError> {
    if !candidate_request(body) || owner.is_empty() {
        return Err(StoreError::InvalidRecord);
    }
    if rows.iter().any(|row| row.account_id != owner) {
        return Err(StoreError::InvalidRecord);
    }
    let job = body[0];
    let minimum_stage = (body[1] >> 4) & 7;
    let wanted_branch = if matches!(job, 9 | 10) {
        1
    } else {
        body[1] & 15
    };
    const FLAGS: [u8; 16] = [62, 30, 62, 62, 30, 30, 30, 30, 62, 2, 2, 62, 30, 30, 30, 30];
    let mut found = Vec::new();
    for row in rows {
        if row.job != job || row.level < 90 {
            continue;
        }
        let b = branch(row)?;
        let s = stage(row)?;
        if b == wanted_branch
            && matches!(s, 2 | 3)
            && s >= minimum_stage
            && b < 8
            && FLAGS[usize::from(job)] & (1 << b) != 0
        {
            found.push((row, s));
        }
    }
    found.sort_by(|(a, sa), (b, sb)| {
        sb.cmp(sa)
            .then(b.level.cmp(&a.level))
            .then(a.slot.cmp(&b.slot))
            .then(a.id.cmp(&b.id))
    });
    Ok(found)
}

pub(crate) fn collectible(row: &CharacterRecord) -> Result<bool, StoreError> {
    const FLAGS: [u8; 16] = [62, 30, 62, 62, 30, 30, 30, 30, 62, 2, 2, 62, 30, 30, 30, 30];
    let b = branch(row)?;
    let s = stage(row)?;
    Ok(row.level >= 90
        && matches!(s, 2 | 3)
        && b < 8
        && FLAGS
            .get(usize::from(row.job))
            .is_some_and(|&v| v & (1 << b) != 0))
}

pub(crate) fn collection_weapon(row: &CharacterRecord, now: i64) -> Result<u32, StoreError> {
    let state = row.state()?;
    // Source GetEquipment ignores expired growth instances and only
    // projects the first actual equipped weapon, not a bag copy.
    Ok(state
        .get("equipment")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .find_map(|v| {
            let numbers = v
                .as_array()?
                .iter()
                .filter_map(Value::as_i64)
                .collect::<Vec<_>>();
            if numbers.len() != 2
                || numbers[0] != 11
                || numbers[1] <= 0
                || crate::craft::growth_expired(&state, 65547, numbers[1], now)
            {
                return None;
            }
            Some(numbers[1] as u32)
        })
        .unwrap_or(0))
}

pub(crate) fn candidates_body(
    rows: &[CharacterRecord],
    owner: &str,
    group: u8,
    body: &[u8],
    now: i64,
) -> Result<Vec<u8>, StoreError> {
    let found = candidate_rows(rows, owner, body)?;
    let job = body[0];
    let wanted_branch = if matches!(job, 9 | 10) {
        1
    } else {
        body[1] & 15
    };
    let count = found.len().min(usize::from(u8::MAX));
    if count == 0 {
        return Ok(vec![1, 0]);
    }
    let mut output = vec![1, 1, group, count as u8];
    for (row, s) in found.into_iter().take(count) {
        let mut entry = [0u8; 52];
        entry[0] = job;
        entry[1] = wanted_branch;
        let weapon = collection_weapon(row, now)?;
        u32_at(&mut entry, 4, weapon);
        i32_at(&mut entry, 8, i32::from(row.level));
        i32_at(&mut entry, 12, i32::from(row.id));
        let name = encoded_prefix(&row.name, 29)?;
        entry[20..20 + name.len()].copy_from_slice(&name);
        entry[50..52].copy_from_slice(&u16::from(s).to_le_bytes());
        output.extend_from_slice(&entry);
    }
    Ok(output)
}
pub(crate) fn publish_candidates(
    body: &[u8],
    send: impl FnOnce(&[u8]) -> std::io::Result<()>,
) -> std::io::Result<()> {
    send(body)
}

// C781/N705 is the account's own character name list. It does not read or
// modify the weekly dungeon ledger, nor accept a target account or character.
pub(crate) fn weekly_roster_body(
    rows: &[CharacterRecord],
    selected: &CharacterRecord,
    region: u8,
) -> Result<Vec<u8>, StoreError> {
    if selected.account_id.is_empty()
        || rows.is_empty()
        || rows.len() > usize::from(u8::MAX)
        || rows.iter().any(|row| row.account_id != selected.account_id)
        || !rows.iter().any(|row| row.id == selected.id)
    {
        return Err(StoreError::InvalidRecord);
    }
    let mut roster: Vec<_> = rows.iter().collect();
    roster.sort_by_key(|row| (row.slot, row.id));
    let codec = codec()?;
    let mut output = vec![region, roster.len() as u8];
    for row in roster {
        let name = codec
            .encode_text(&row.name)
            .map_err(|_| StoreError::InvalidRecord)?;
        if name.is_empty() || name.len() >= 30 || row.name.contains('\0') {
            return Err(StoreError::InvalidRecord);
        }
        output.extend_from_slice(&(name.len() as u32).to_le_bytes());
        output.extend_from_slice(&name);
        output.push(u8::from(row.id == selected.id));
        output.extend_from_slice(&u16::from(row.level.clamp(1, 100)).to_le_bytes());
        output.extend([row.job, branch(row)?, stage(row)?, 0]);
    }
    Ok(output)
}

pub(crate) fn publish_weekly_roster(
    body: Option<&[u8]>,
    send: impl FnOnce(&[u8]) -> std::io::Result<()>,
) -> std::io::Result<()> {
    if let Some(body) = body {
        send(body)?;
    }
    Ok(())
}

impl NativeAdventureProfile {
    pub fn from_snapshot(snapshot: &NativeAccountSnapshot, now: i64) -> Result<Self, StoreError> {
        if !(0..=253_402_271_999).contains(&now)
            || snapshot
                .characters
                .iter()
                .any(|r| r.account_id != snapshot.account.id)
        {
            return Err(StoreError::InvalidRecord);
        }
        let account = &snapshot.account.id;
        let name = snapshot
            .globals
            .get("AdventureGroups")
            .and_then(|v| v.get(account))
            .map_or(Some(""), Value::as_str)
            .ok_or(StoreError::InvalidRecord)?
            .to_owned();
        let empty = json!({});
        let data = snapshot
            .globals
            .get("AdventureAccounts")
            .and_then(|v| v.get(account))
            .unwrap_or(&empty);
        if !data.is_object() {
            return Err(StoreError::InvalidRecord);
        }
        let day = FatigueDay::from_unix_seconds(now).ordinal();
        let service_date = fatigue_day(day)
            .parse::<i32>()
            .map_err(|_| StoreError::InvalidRecord)?;
        let month = service_date / 100;
        let same_month = integer(data, "Month", 0)? == month;
        let week = (day - FatigueDay::from_unix_seconds(1_519_257_600).ordinal()) / 7;
        let capsule = if i64::from(integer(data, "CapsuleWeek", 0)?) == week {
            unsigned(data, "Capsule", 0)?.min(ADVENTURE_CAPSULE_CAP)
        } else {
            0
        };
        let balance = team_balance(&snapshot.globals, account, &snapshot.characters)?;
        let units = balance / ADVENTURE_POINT_INTERVAL;
        let held = integer(data, "Crystals", 0)?;
        if !(0..=ADVENTURE_POINT_LIMIT).contains(&held) {
            return Err(StoreError::InvalidRecord);
        }
        let points = ADVENTURE_POINT_LIMIT
            .min(held + units.saturating_sub(unsigned(data, "Settled", 0)?).min(250) as i32);
        let (level, experience, next) = project_observed_team_level(balance);
        let mut since = integer(data, "CreatedDate", 0)?;
        if since == 0 {
            let mut first = if snapshot.account.created > 0 && snapshot.account.created <= now {
                snapshot.account.created
            } else {
                now
            };
            for row in &snapshot.characters {
                let created = row
                    .state()?
                    .get("created")
                    .and_then(Value::as_i64)
                    .unwrap_or(0);
                if created > 0 && created <= now {
                    first = first.min(created);
                }
            }
            // Adventure registration date uses China midnight, not the fatigue boundary.
            since = fatigue_day(FatigueDay::from_unix_seconds(first + 6 * 3600).ordinal())
                .parse()
                .map_err(|_| StoreError::InvalidRecord)?;
        }
        let mut block = vec![0; 0x1d68];
        i32_at(&mut block, 0, level as i32);
        u64_at(&mut block, 8, experience);
        let record = data
            .get("Record")
            .filter(|v| !v.is_null())
            .unwrap_or(&empty);
        for (field, at) in [
            ("Recommended", 0x10),
            ("Fiend", 0x20),
            ("Prey", 0x24),
            ("Sirocco", 0x1d0c),
            ("Ozma", 0x1d10),
        ] {
            i32_at(&mut block, at, integer(record, field, 0)?);
        }
        i32_at(&mut block, 0x14, integer(data, "LoginDays", 0)?);
        let mut mastery = BTreeMap::new();
        const COUNTS: [u8; 16] = [6, 5, 6, 6, 5, 5, 5, 5, 6, 1, 1, 6, 5, 5, 5, 5];
        for row in &snapshot.characters {
            let b = branch(row)?;
            let eligible = row.level >= 100
                && if matches!(row.job, 9 | 10) {
                    stage(row)? >= 1
                } else {
                    b > 0 && COUNTS.get(usize::from(row.job)).is_some_and(|&n| b < n)
                };
            if eligible {
                let raw = data
                    .get("MasteryByCharacter")
                    .and_then(|v| v.get(row.id.to_string()))
                    .map_or(Some(0), Value::as_u64)
                    .ok_or(StoreError::InvalidRecord)?;
                mastery.insert(
                    row.id,
                    observe_mastery_level(Some(raw))
                        .map_err(|_| StoreError::InvalidRecord)?
                        .displayed_level,
                );
            }
        }
        let mut members = Vec::new();
        for row in &snapshot.characters {
            if collectible(row)? {
                members.push((row, stage(row)?));
            }
        }
        members.sort_by(|(a, sa), (b, sb)| {
            sb.cmp(sa)
                .then(b.level.cmp(&a.level))
                .then(a.slot.cmp(&b.slot))
                .then(a.id.cmp(&b.id))
        });
        let mut best = members.iter().map(|&(row, _)| row).collect::<Vec<_>>();
        best.sort_by_key(|row| {
            (
                std::cmp::Reverse(mastery.get(&row.id).copied().unwrap_or(0)),
                row.id,
            )
        });
        if let Some(row) = best.first() {
            let value = mastery.get(&row.id).copied().unwrap_or(0);
            if value > 0 {
                block[0x38] = row.job;
                block[0x39] = branch(row)?;
                u32_at(&mut block, 0x3c, value);
            }
        }
        let mut collection: BTreeMap<u16, Vec<&CharacterRecord>> = BTreeMap::new();
        for (row, _) in members {
            collection
                .entry(u16::from(row.job) * 16 + u16::from(branch(row)?))
                .or_default()
                .push(row);
        }
        block[0x44..0x46].copy_from_slice(
            &(snapshot.characters.len().min(usize::from(u16::MAX)) as u16).to_le_bytes(),
        );
        for (index, (key, rows)) in collection.iter().take(100).enumerate() {
            let chosen = data
                .get("Display")
                .and_then(|v| v.get(key.to_string()))
                .and_then(Value::as_u64);
            let row = rows
                .iter()
                .copied()
                .find(|r| Some(u64::from(r.id)) == chosen)
                .unwrap_or(rows[0]);
            let entry = &mut block[0x48 + index * 52..0x48 + (index + 1) * 52];
            entry[0] = row.job;
            entry[1] = branch(row)?;
            // Use the same source GetEquipment projection as the existing
            // own collection candidate view, including original expiry.
            u32_at(entry, 4, collection_weapon(row, now)?);
            i32_at(entry, 8, i32::from(row.id));
            let name = encoded_prefix(&row.name, 29)?;
            entry[12..12 + name.len()].copy_from_slice(&name);
            entry[42] = row.level.clamp(1, 100);
            entry[44..46].copy_from_slice(&u16::from(stage(row)?).to_le_bytes());
            u32_at(entry, 48, mastery.get(&row.id).copied().unwrap_or(0));
        }
        u64_at(&mut block, 0x1498, points as u64);
        u64_at(
            &mut block,
            0x14a0,
            if same_month {
                integer(data, "Glory", 0)? as u64
            } else {
                0
            },
        );
        u64_at(
            &mut block,
            0x14b0,
            if same_month {
                integer(data, "Coins", 0)? as u64
            } else {
                0
            },
        );
        if let Some(purchases) = data.get("Purchases").filter(|v| same_month && !v.is_null()) {
            let mut entries = BTreeMap::new();
            for (key, count) in purchases.as_object().ok_or(StoreError::InvalidRecord)? {
                entries.insert(
                    key.parse::<i32>().map_err(|_| StoreError::InvalidRecord)?,
                    count
                        .as_i64()
                        .and_then(|v| i32::try_from(v).ok())
                        .ok_or(StoreError::InvalidRecord)?,
                );
            }
            for (index, (id, count)) in entries.into_iter().take(256).enumerate() {
                i32_at(&mut block, 0x14c0 + index * 8, id);
                i32_at(&mut block, 0x14c4 + index * 8, count);
            }
        }
        for i in 0..20u8 {
            block[0x1cc0 + usize::from(i) * 3] = i;
        }
        u64_at(&mut block, 0x1d00, capsule);
        Ok(Self {
            name,
            level,
            experience,
            next,
            capsule,
            points,
            since: since as u32,
            block,
        })
    }
    pub fn info_body(&self, actor: u16, reply: bool) -> Result<Vec<u8>, StoreError> {
        let mut out = Vec::new();
        if reply {
            out.push(1);
        }
        out.extend(actor.to_le_bytes());
        out.extend(self.since.to_le_bytes());
        out.extend([0; 8]);
        out.extend((self.block.len() as u32).to_le_bytes());
        out.extend(&self.block);
        let name = encoded_prefix(&self.name, 16)?;
        out.extend((name.len() as u32).to_le_bytes());
        out.extend(name);
        out.extend([0; 9]);
        Ok(out)
    }
    /// C1395 to a visible other player is a public projection, not
    /// authorization to publish the owner's private shop/asset block.
    /// Start with a zeroed block and copy only reviewed visible fields.
    pub(crate) fn public_reply_body(&self, actor: u16) -> Result<Vec<u8>, StoreError> {
        if self.block.len() != 0x1d68 {
            return Err(StoreError::InvalidRecord);
        }
        let mut block = vec![0; self.block.len()];
        for range in [
            0x0..0x4,
            0x8..0x10,
            0x10..0x14,
            0x20..0x28,
            0x38..0x3a,
            0x3c..0x40,
            0x44..0x46,
            0x1d0c..0x1d14,
        ] {
            block[range.clone()].copy_from_slice(&self.block[range]);
        }
        for index in 0..100 {
            let offset = 0x48 + index * 52;
            for field in [0..2, 4..41, 42..43, 44..46, 48..52] {
                let range = offset + field.start..offset + field.end;
                block[range.clone()].copy_from_slice(&self.block[range]);
            }
        }
        for index in 0..20 {
            let slot = 0x1cc0 + index * 3;
            block[slot] = self.block[slot];
        }
        let mut out = vec![1];
        out.extend(actor.to_le_bytes());
        // Source owner body falls back to account creation date; do not
        // export this or the account login-day count to another player.
        out.extend([0; 12]);
        out.extend((block.len() as u32).to_le_bytes());
        out.extend(block);
        let name = encoded_prefix(&self.name, 16)?;
        out.extend((name.len() as u32).to_le_bytes());
        out.extend(name);
        out.extend([0; 9]);
        Ok(out)
    }
    pub fn name_body(&self) -> Result<Vec<u8>, StoreError> {
        let name = encoded_prefix(&self.name, 16)?;
        let mut out = (name.len() as u32).to_le_bytes().to_vec();
        out.extend(name);
        out.push(1);
        Ok(out)
    }
}

#[cfg(test)]
mod public_profile_tests {
    use super::*;

    #[test]
    fn owner_collection_projects_existing_effective_weapon() {
        use crate::store::AccountRecord;
        use dof100_domain::native_level_progression::experience_for_level;

        // An isolated in-memory display fixture only: no player, store,
        // qualification, weapon award or expiry write is performed.
        let now = 1_800_000_000i64;
        let item = 123u32;
        let row = CharacterRecord {
            id: 1,
            account_id: "collection-display-fixture".into(),
            slot: 0,
            favorite_slot: 0,
            name: "Local".into(),
            level: 90,
            job: 0,
            state_json: json!({
                "level": 90,
                "exp": experience_for_level(90).unwrap(),
                "grow_type": 0x21,
                "equipment": [[11, item]],
                "equipment_craft": {
                    "65547": {"Item": item, "GrowthUntil": now + 1}
                }
            })
            .to_string(),
            other: BTreeMap::new(),
        };
        let snapshot = NativeAccountSnapshot {
            revision: 1,
            globals: json!({}),
            account: AccountRecord {
                id: "collection-display-fixture".into(),
                created: 0,
                password_hash: None,
                other: BTreeMap::new(),
            },
            characters: vec![row],
        };
        let before = snapshot.characters[0].state_json.clone();
        let valid = NativeAdventureProfile::from_snapshot(&snapshot, now).unwrap();
        assert_eq!(&valid.block[0x4c..0x50], &item.to_le_bytes());
        assert_eq!(
            collection_weapon(&snapshot.characters[0], now).unwrap(),
            item
        );

        let mut expired = snapshot.clone();
        let mut state = expired.characters[0].state().unwrap();
        state["equipment_craft"]["65547"]["GrowthUntil"] = json!(now);
        expired.characters[0].state_json = state.to_string();
        let expired_before = expired.characters[0].state_json.clone();
        let hidden = NativeAdventureProfile::from_snapshot(&expired, now).unwrap();
        assert_eq!(collection_weapon(&expired.characters[0], now).unwrap(), 0);
        let mut only_weapon = valid.block.clone();
        only_weapon[0x4c..0x50].fill(0);
        assert_eq!(hidden.block, only_weapon);
        assert_eq!(snapshot.characters[0].state_json, before);
        assert_eq!(expired.characters[0].state_json, expired_before);
        assert_eq!(snapshot.globals, expired.globals);
        assert_eq!(snapshot.revision, expired.revision);
    }

    #[test]
    fn existing_owner_panel_reuses_exact_source_team_level_remainder_split() {
        use crate::store::AccountRecord;
        // Explicit detached account display arithmetic only. No real role,
        // award, balance change, access permission, or persistent operation.
        let owner = "team-level-display-fixture";
        let now = 1_800_000_000;
        for (balance, level, experience, next) in [
            (0u64, 1, 0, 500_000_000),
            (499_999_999, 1, 499_999_999, 500_000_000),
            (500_000_000, 2, 0, 530_000_000),
            (1_029_999_999, 2, 529_999_999, 530_000_000),
            (1_030_000_000, 3, 0, 561_800_000),
            (198_018_254_676, 39, 51_550_067_964, 51_550_067_965),
            (198_018_254_677, 40, 0, 0),
            (198_018_254_678, 40, 0, 0),
        ] {
            // Source 30% team conversion: this synthetic fixed numeric input
            // yields precisely the specified previously observed balance.
            let earned = (balance * 10).div_ceil(3);
            let snapshot = NativeAccountSnapshot {
                revision: 1,
                globals: json!({"AdventureAccounts":{"team-level-display-fixture":{"Extra":earned}}}),
                account: AccountRecord {
                    id: owner.into(),
                    created: 0,
                    password_hash: None,
                    other: BTreeMap::new(),
                },
                characters: Vec::new(),
            };
            let unchanged = snapshot.globals.clone();
            assert_eq!(
                team_balance(&snapshot.globals, owner, &snapshot.characters).unwrap(),
                balance
            );
            let profile = NativeAdventureProfile::from_snapshot(&snapshot, now).unwrap();
            assert_eq!(
                (profile.level, profile.experience, profile.next),
                (level, experience, next)
            );
            assert_eq!(snapshot.globals, unchanged);
            assert_eq!(snapshot.revision, 1);
        }
    }

    #[test]
    fn visiting_profile_allowlist_never_exports_owner_assets() {
        let profile = NativeAdventureProfile {
            name: "Public".into(),
            level: 8,
            experience: 1,
            next: 2,
            capsule: 123,
            points: 456,
            since: 20261228,
            block: vec![0x5a; 0x1d68],
        };
        let public = profile.public_reply_body(7).unwrap();
        assert_eq!(&public[..3], &[1, 7, 0]);
        assert_eq!(&public[3..15], &[0; 12]);
        let block = &public[19..19 + 0x1d68];
        assert_eq!(&block[..4], &[0x5a; 4]);
        assert_eq!(&block[4..8], &[0; 4]);
        assert_eq!(&block[0x14..0x20], &[0; 12]);
        assert!(block[0x1498..0x1cc0].iter().all(|v| *v == 0));
        assert!(block[0x1d00..0x1d08].iter().all(|v| *v == 0));
        assert_eq!(&block[0x48..0x4a], &[0x5a; 2]);
        assert_eq!(&block[0x4a..0x4c], &[0; 2]);
        assert_eq!(
            &profile.info_body(7, true).unwrap()[19..19 + 0x1d68],
            profile.block.as_slice()
        );
    }
}

#[cfg(test)]
#[path = "adventure_candidate_pure_preflight.rs"]
mod candidate_pure_preflight;
