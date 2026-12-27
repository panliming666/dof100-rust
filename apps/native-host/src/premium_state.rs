//! Saved timed contracts and PC-room claim notifications. Runtime SoloPerks
//! remain separate from the per-account deadlines and claim receipts.
use crate::store::StoreError;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;

fn invalid() -> StoreError {
    StoreError::InvalidRecord
}
fn owned<'a>(
    globals: &'a Value,
    field: &str,
    owner: &str,
) -> Result<Option<&'a Value>, StoreError> {
    let root = globals.as_object().ok_or_else(invalid)?;
    let Some(value) = root.get(field) else {
        return Ok(None);
    };
    let records = value.as_object().ok_or_else(invalid)?;
    Ok(records.get(owner).filter(|v| !v.is_null()))
}

#[derive(Clone, Debug, Default)]
pub struct PremiumView {
    pub expirations: BTreeMap<u8, i64>,
}
pub struct PremiumPacket {
    pub opcode: u16,
    pub body: Vec<u8>,
}
pub fn premium_list(entries: &[(u8, u64)]) -> Result<Vec<u8>, StoreError> {
    let mut body = vec![u8::try_from(entries.len()).map_err(|_| invalid())?];
    for &(kind, remaining) in entries {
        body.push(kind);
        body.extend(remaining.to_le_bytes());
    }
    Ok(body)
}
impl PremiumView {
    pub fn read(globals: &Value, owner: &str) -> Result<Self, StoreError> {
        let expirations = owned(globals, "PremiumExpirations", owner)?.map_or_else(
            || Ok(BTreeMap::new()),
            |value| {
                let mut expirations = BTreeMap::new();
                for (key, value) in value.as_object().ok_or_else(invalid)? {
                    // C#'s byte dictionary converter accepts leading decimal
                    // zeros, while signs, spaces and non-ASCII digits fail.
                    if key.is_empty() || !key.bytes().all(|byte| byte.is_ascii_digit()) {
                        return Err(invalid());
                    }
                    let kind = key.parse::<u8>().map_err(|_| invalid())?;
                    let deadline = value.as_i64().ok_or_else(invalid)?;
                    expirations.insert(kind, deadline);
                }
                Ok(expirations)
            },
        )?;
        Ok(Self { expirations })
    }
    pub fn expiration(&self, kind: u8) -> i64 {
        self.expirations.get(&kind).copied().unwrap_or(0)
    }
    pub fn active(&self, kind: u8, now: i64) -> bool {
        self.expirations
            .get(&kind)
            .is_some_and(|until| *until > now)
    }
    pub fn skill_contract(&self, now: i64) -> bool {
        self.expiration(27) > now
    }
    pub fn skill_contract_expired(&self, now: i64) -> bool {
        let until = self.expiration(27);
        until > 0 && until <= now
    }
    pub fn packets(
        &self,
        now: i64,
        solo_room_type: Option<u8>,
        black_diamond: bool,
    ) -> Result<Vec<PremiumPacket>, StoreError> {
        let active = self
            .expirations
            .iter()
            .filter(|(kind, until)| **until > now && !matches!(**kind, 56 | 128 | 129 | 130))
            .map(|(kind, until)| (*kind, until.wrapping_sub(now) as u64))
            .collect::<Vec<_>>();
        let mut entries = active.clone();
        if let Some(kind) = solo_room_type {
            entries.push((kind, u64::from(u32::MAX)));
        }
        if black_diamond {
            entries.push((56, u64::from(u32::MAX)));
        }
        let mut packets = vec![PremiumPacket {
            opcode: 1755,
            body: premium_list(&entries)?,
        }];
        for (kind, remaining) in active {
            let mut body = vec![2, 0, kind];
            body.extend(remaining.to_le_bytes());
            packets.push(PremiumPacket { opcode: 66, body });
        }
        Ok(packets)
    }
}

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(default, rename_all = "PascalCase")]
pub struct PcClaimDay {
    pub day: Option<String>,
    pub login: bool,
    pub r#box: bool,
    pub rental_characters: Option<Vec<i32>>,
}
impl PcClaimDay {
    pub fn rented(&self, character: u16) -> bool {
        self.r#box
            || self
                .rental_characters
                .as_ref()
                .is_some_and(|ids| ids.contains(&i32::from(character)))
    }
}
pub struct PcClaimView {
    pub receipt: PcClaimDay,
}
impl PcClaimView {
    pub fn read(globals: &Value, owner: &str, now: i64) -> Result<Self, StoreError> {
        let saved = owned(globals, "PcRoomClaims", owner)?
            .map(|value| serde_json::from_value::<PcClaimDay>(value.clone()).map_err(|_| invalid()))
            .transpose()?;
        let today = crate::period_inventory::calendar(now).day;
        let receipt = match saved {
            Some(saved)
                if saved
                    .day
                    .as_deref()
                    .is_some_and(|day| day >= today.as_str()) =>
            {
                saved
            }
            _ => PcClaimDay {
                day: Some(today),
                ..Default::default()
            },
        };
        Ok(Self { receipt })
    }
    pub fn flags(
        &self,
        character: Option<u16>,
        has_reward_grade: bool,
        epic: bool,
    ) -> ([u8; 5], [u8; 1]) {
        let no_login = !has_reward_grade || self.receipt.login;
        let no_rental = !epic || character.is_none_or(|id| self.receipt.rented(id));
        ([0, 0, 0, 0, u8::from(no_login)], [u8::from(no_rental)])
    }
}
