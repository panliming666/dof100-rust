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
impl PremiumView {
    pub fn read(globals: &Value, owner: &str) -> Result<Self, StoreError> {
        let expirations = owned(globals, "PremiumExpirations", owner)?.map_or_else(
            || Ok(BTreeMap::new()),
            |v| serde_json::from_value(v.clone()).map_err(|_| invalid()),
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
        let count =
            active.len() + usize::from(solo_room_type.is_some()) + usize::from(black_diamond);
        let mut list = vec![u8::try_from(count).map_err(|_| invalid())?];
        for &(kind, remaining) in &active {
            list.push(kind);
            list.extend(remaining.to_le_bytes());
        }
        if let Some(kind) = solo_room_type {
            list.push(kind);
            list.extend(u64::from(u32::MAX).to_le_bytes());
        }
        if black_diamond {
            list.push(56);
            list.extend(u64::from(u32::MAX).to_le_bytes());
        }
        let mut packets = vec![PremiumPacket {
            opcode: 1755,
            body: list,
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
