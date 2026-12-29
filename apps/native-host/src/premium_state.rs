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

// The source arithmetic is observed only in these detached tests. Do not
// connect this rule table or helper to a session, purchase, gift, or writer.
#[cfg(test)]
mod detached_contract_expiry_tests {
    use std::collections::BTreeMap;

    // Fixed-source PremiumContracts.Rules rows; this is a test fixture, not
    // a catalog that grants or authorizes any contract.
    const RULES: [(i64, u8, i64); 55] = [
        (30, 22, 86400),
        (31, 22, 259200),
        (32, 22, 432000),
        (33, 22, 604800),
        (34, 22, 1296000),
        (43, 27, 86400),
        (44, 27, 259200),
        (45, 27, 604800),
        (46, 27, 1296000),
        (741, 22, 172800),
        (742, 27, 172800),
        (2660012, 22, 2592000),
        (2660013, 27, 2592000),
        (2660050, 22, 864000),
        (2660051, 27, 864000),
        (2660409, 84, 259200),
        (2660410, 84, 604800),
        (2660411, 84, 1296000),
        (2660703, 84, 86400),
        (2660704, 22, 86400),
        (2660705, 27, 86400),
        (2683452, 27, 518400),
        (2683453, 27, 1209600),
        (2683454, 22, 518400),
        (2683455, 22, 1209600),
        (2683456, 84, 518400),
        (2683457, 84, 2592000),
        (2683458, 97, 518400),
        (2683459, 97, 2592000),
        (10000388, 97, 259200),
        (10000389, 97, 604800),
        (10000390, 97, 1296000),
        (10000391, 97, 86400),
        (10096109, 22, 3600),
        (10096110, 27, 3600),
        (10096112, 84, 3600),
        (10096113, 97, 3600),
        (490700021, 84, 86400),
        (490700022, 84, 864000),
        (490700023, 84, 8640000),
        (490700028, 27, 86400),
        (490700029, 27, 864000),
        (490700030, 27, 8640000),
        (490700031, 22, 86400),
        (490700032, 22, 864000),
        (490700033, 22, 8640000),
        (490700034, 97, 86400),
        (490700035, 97, 864000),
        (490700036, 97, 8640000),
        (490704739, 22, 1296000),
        (490704740, 27, 1296000),
        (490704741, 97, 1296000),
        (490706833, 22, 604800),
        (490706834, 27, 604800),
        (490706835, 84, 604800),
    ];

    fn extend_detached(
        prior: &BTreeMap<u8, i64>,
        lines: &[(i64, i64, bool)],
        now: i64,
    ) -> Option<BTreeMap<u8, i64>> {
        let mut next = prior.clone();
        for &(item, count, premium) in lines {
            if !premium {
                continue;
            }
            // The actual source gift/basket callers validate positive counts;
            // this observation never accepts an unknown or nonpositive input.
            if count <= 0 {
                return None;
            }
            let index = RULES.binary_search_by_key(&item, |r| r.0).ok()?;
            let (_, kind, seconds) = RULES[index];
            let expiry = now
                .max(next.get(&kind).copied().unwrap_or_default())
                .checked_add(seconds.checked_mul(count)?)?;
            next.insert(kind, expiry);
        }
        Some(next)
    }

    #[test]
    fn detached_contract_expiry_rules_match_fixed_source() {
        let now = 1_800_000_000i64;
        let types = [22u8, 27, 84, 97];
        let base = || {
            types
                .into_iter()
                .map(|kind| (kind, now + i64::from(kind)))
                .collect::<BTreeMap<_, _>>()
        };
        assert!(RULES.windows(2).all(|w| w[0].0 < w[1].0));
        assert_eq!(
            types.map(|kind| RULES.iter().filter(|r| r.1 == kind).count()),
            [17, 16, 11, 11]
        );
        let mut digest = 0xcbf29ce484222325u64;
        let mut cases = 0;
        let mut repeats = 0;
        let mut overflows = 0;
        for &(item, kind, seconds) in &RULES {
            assert!(seconds > 0 && types.contains(&kind));
            for byte in item
                .to_le_bytes()
                .into_iter()
                .chain([kind])
                .chain(seconds.to_le_bytes())
            {
                digest = (digest ^ u64::from(byte)).wrapping_mul(0x100000001b3);
            }
            for prior_value in [None, Some(now - 30), Some(now), Some(now + 99)] {
                let mut prior = base();
                if let Some(value) = prior_value {
                    prior.insert(kind, value);
                } else {
                    prior.remove(&kind);
                }
                let original = prior.clone();
                let mut expected = prior.clone();
                expected.insert(kind, now.max(prior_value.unwrap_or_default()) + seconds);
                assert_eq!(
                    extend_detached(&prior, &[(item, 1, true)], now),
                    Some(expected)
                );
                assert_eq!(prior, original);
                cases += 1;
            }
            let prior = base();
            let original = prior.clone();
            let mut expected = prior.clone();
            expected.insert(kind, prior[&kind] + 3 * seconds);
            assert_eq!(
                extend_detached(&prior, &[(item, 2, true), (item, 1, true)], now),
                Some(expected)
            );
            assert_eq!(prior, original);
            repeats += 1;
        }
        let representatives =
            types.map(|kind| RULES.iter().copied().find(|r| r.1 == kind).unwrap());
        let original = base();
        let lines = representatives.map(|r| (r.0, 2, true));
        let mut expected = original.clone();
        for &(_, kind, seconds) in &representatives {
            expected.insert(kind, original[&kind] + 2 * seconds);
        }
        assert_eq!(extend_detached(&original, &lines, now), Some(expected));
        assert_eq!(original, base());
        assert_eq!(
            extend_detached(&original, &[(representatives[0].0, 1, false)], now),
            Some(original.clone())
        );
        for &(item, kind, _) in &representatives {
            for multiply in [false, true] {
                let mut prior = base();
                if !multiply {
                    prior.insert(kind, i64::MAX);
                }
                let unchanged = prior.clone();
                assert_eq!(
                    extend_detached(
                        &prior,
                        &[(item, if multiply { i64::MAX } else { 1 }, true)],
                        now
                    ),
                    None
                );
                assert_eq!(prior, unchanged);
                overflows += 1;
            }
        }
        assert_eq!(
            (cases, repeats, overflows, digest),
            (220, 55, 8, 0xaab417b58174d4f8)
        );
        println!(
            "NATIVE_PREMIUM_CONTRACT_EXPIRY_RULES_PASS templates=55 types=4 cases={cases} repeated={repeats} independent=1 ignored=1 overflow={overflows} digest={digest:016x} writes=0"
        );
    }
}
