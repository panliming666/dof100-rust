//! R033 read-only roster projection of an already durable source contract.
//! This module cannot grant, renew, activate, claim, rent or travel.
use crate::store::NativeAccountSnapshot;
use serde::Deserialize;
use serde_json::Value;

const SEASON: i32 = 8;
const CONTRACT_SECONDS: i64 = 30 * 86_400;
const PRODUCT: u32 = 9_002_484;

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase", deny_unknown_fields)]
struct SeasonLogin {
    season: i32,
    last_day: i32,
    days: i32,
    daily_claim: i32,
    claimed: u32,
    rental_day: i32,
    rental_character: i32,
    main_option: i32,
    buff_option: i32,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct RosterPrivilege {
    pub expiry: u32,
}

impl RosterPrivilege {
    /// Only the current authenticated owner's canonical purchased season-eight
    /// record is eligible. Raw claims, account bags, UI flags and invalid
    /// source documents never establish a contract. No fallback owner lookup.
    pub(crate) fn read(
        saved: Option<&Value>,
        snapshot: &NativeAccountSnapshot,
        enabled: bool,
        now_ms: u64,
    ) -> Option<Self> {
        if !enabled || snapshot.account.id.is_empty() || snapshot.revision < 0 {
            return None;
        }
        let book = saved?.as_object()?;
        if book.get("Pending").is_some_and(|v| !v.is_null()) {
            return None;
        }
        let value = book
            .get("Festivals")?
            .as_object()?
            .get(&snapshot.account.id)?
            .as_object()?;
        let start = crate::journey_schedule::parse_offset(value.get("PrivilegeStart")?.as_str()?)?;
        let expiry = crate::journey_schedule::parse_offset(value.get("PrivilegeUntil")?.as_str()?)?;
        let now_s = i64::try_from(now_ms / 1000).ok()?;
        let now = (now_s, ((now_ms % 1000) as u32) * 10_000);
        let expiry_s = u32::try_from(expiry.0).ok().filter(|v| *v > 0)?;
        // The only original purchased contract is exactly 30 days. Preserve
        // source 100 ns precision, reject any anomalous interval.
        if start.0 <= 0
            || expiry.0.checked_sub(start.0)? != CONTRACT_SECONDS
            || start.1 != expiry.1
            || start > now
            || now >= expiry
        {
            return None;
        }
        let log: SeasonLogin = serde_json::from_value(value.get("Privilege")?.clone()).ok()?;
        let today = crate::journey::service_day(now_s).ok()?;
        let start_day = crate::journey::service_day(start.0).ok()?;
        if log.season != SEASON
            || log.last_day < start_day
            || log.last_day > today
            || log.days <= 0
            || log.days > log.last_day.saturating_add(1)
            || log.daily_claim < -1
            || log.daily_claim > log.last_day
            || log.claimed > 7
            || log.rental_day < -1
            || log.rental_day > log.last_day
            || !(-1..=255).contains(&log.main_option)
            || !(-1..=255).contains(&log.buff_option)
        {
            return None;
        }
        if log.rental_day == -1 {
            if log.rental_character != 0 || log.main_option != -1 || log.buff_option != -1 {
                return None;
            }
        } else if !(1..=i32::from(u16::MAX)).contains(&log.rental_character)
            || log.rental_day == today
                && !snapshot.characters.iter().any(|row| {
                    i32::from(row.id) == log.rental_character
                        && row.account_id == snapshot.account.id
                })
        {
            return None;
        }
        Some(Self { expiry: expiry_s })
    }
}

/// Native N1631 uses 0 for live and 2 for inactive. The expired or malformed
/// contract never sends its historical timestamp.
pub(crate) fn body(view: Option<RosterPrivilege>) -> [u8; 12] {
    let mut out = [0; 12];
    out[..4].copy_from_slice(&u32::MAX.to_le_bytes());
    if let Some(view) = view {
        out[8..].copy_from_slice(&view.expiry.to_le_bytes());
    } else {
        out[4] = 2;
    }
    out
}

pub(crate) fn protected_product(req: &[u8]) -> bool {
    req.get(2).is_some_and(|n| {
        (1..=32).contains(n)
            && (0..usize::from(*n)).any(|i| {
                req.get(7 + 15 * i..11 + 15 * i)
                    .is_some_and(|p| p == PRODUCT.to_le_bytes())
            })
    })
}
/// Denials use the exact original native receipt forms and never cause a save.
pub(crate) fn denial(op: u16) -> Option<Vec<u8>> {
    Some(match op {
        1632 => vec![0, 20, 0, 0, 0, 0, 0],
        1633 => vec![0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0],
        1769 => vec![0, 20, 0],
        64 => {
            let mut out = vec![0, 20, 0, 0];
            out.extend(u32::MAX.to_le_bytes());
            out.extend(PRODUCT.to_le_bytes());
            out.extend([0; 12]);
            out
        }
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{journey_schedule::JourneySchedule, store::AccountRecord};
    use serde_json::json;
    use std::io::Read;

    fn owner(id: &str) -> NativeAccountSnapshot {
        NativeAccountSnapshot {
            revision: 3,
            globals: json!({}),
            account: AccountRecord {
                id: id.to_owned(),
                created: 0,
                password_hash: None,
                other: Default::default(),
            },
            characters: vec![],
        }
    }
    fn events(enabled: bool, others: bool) -> String {
        json!({"Revision":2,"MasterEnabled":true,"Events":[
            {"Id":2484,"Name":"现有合同只读","Enabled":enabled},
            {"Id":2483,"Name":"购买关闭","Enabled":others},
            {"Id":2403,"Name":"其他活动关闭","Enabled":false}
        ]})
        .to_string()
    }
    fn ids(data: &[u8]) -> Vec<u16> {
        let mut bytes = Vec::new();
        flate2::read::ZlibDecoder::new(data)
            .read_to_end(&mut bytes)
            .unwrap();
        let count = u16::from_le_bytes(bytes[..2].try_into().unwrap()) as usize;
        bytes[2..2 + count * 15]
            .chunks_exact(15)
            .map(|r| u16::from_le_bytes([r[0], r[1]]))
            .collect()
    }
    #[test]
    fn existing_contract_roster_view_is_fail_closed() {
        let start = "2023-12-24T01:02:03.1234567+00:00";
        let end = "2024-01-23T01:02:03.1234567+00:00";
        let start_s = crate::journey_schedule::parse_offset(start).unwrap().0;
        let until = crate::journey_schedule::parse_offset(end).unwrap().0 as u32;
        let day = crate::journey::service_day(start_s).unwrap();
        let terms = json!({"PrivilegeStart":start,"PrivilegeUntil":end,"Privilege":{
            "Season":8,"LastDay":day,"Days":1,"DailyClaim":-1,"Claimed":0,
            "RentalDay":-1,"RentalCharacter":0,"MainOption":-1,"BuffOption":-1
        }});
        let doc = json!({"Festivals":{"owner":terms}});
        let now = (start_s * 1000 + 124) as u64;
        let active = RosterPrivilege::read(Some(&doc), &owner("owner"), true, now).unwrap();
        assert_eq!(active.expiry, until);
        assert_eq!(&body(Some(active))[4..8], &[0; 4]);
        assert_eq!(&body(None)[4..], &[2, 0, 0, 0, 0, 0, 0, 0]);
        assert!(RosterPrivilege::read(Some(&doc), &owner("other"), true, now).is_none());
        assert!(RosterPrivilege::read(Some(&doc), &owner("owner"), false, now).is_none());
        assert!(
            RosterPrivilege::read(
                Some(&doc),
                &owner("owner"),
                true,
                (start_s * 1000 + 123) as u64
            )
            .is_none()
        );
        assert!(
            RosterPrivilege::read(
                Some(&doc),
                &owner("owner"),
                true,
                u64::from(until) * 1000 + 124
            )
            .is_none()
        );

        for (key, value) in [
            ("Season", json!(0)),
            ("LastDay", json!(day + 1)),
            ("RentalCharacter", json!(1)),
            ("Claimed", json!(8)),
            ("Unknown", json!(true)),
        ] {
            let mut altered = doc.clone();
            altered["Festivals"]["owner"]["Privilege"][key] = value;
            assert!(RosterPrivilege::read(Some(&altered), &owner("owner"), true, now).is_none());
        }
        let mut altered = doc.clone();
        altered["Pending"] = json!({"Unknown":true});
        assert!(RosterPrivilege::read(Some(&altered), &owner("owner"), true, now).is_none());
        altered = doc.clone();
        altered["Festivals"]["owner"]["PrivilegeUntil"] =
            json!("2024-01-24T01:02:03.1234567+00:00");
        assert!(RosterPrivilege::read(Some(&altered), &owner("owner"), true, now).is_none());
        let cfg = JourneySchedule::from_shared_json(&events(true, false)).unwrap();
        assert!(cfg.privilege_read_only && !cfg.enabled && !cfg.weekly_enabled);
        assert!(
            !JourneySchedule::from_shared_json(&events(true, true))
                .unwrap()
                .privilege_read_only
        );
        assert!(
            !JourneySchedule::from_shared_json(&events(false, false))
                .unwrap()
                .privilege_read_only
        );
        let off = crate::live_activity_schedule::roster_visibility_body(&cfg, false).unwrap();
        let on = crate::live_activity_schedule::roster_visibility_body(&cfg, true).unwrap();
        assert_eq!(ids(&off), vec![414, 462, 482, 2449]);
        assert_eq!(ids(&on), vec![414, 462, 482, 2449, 2484]);
        let mut buy = vec![0; 19];
        buy[2] = 1;
        buy[7..11].copy_from_slice(&PRODUCT.to_le_bytes());
        assert!(protected_product(&buy));
        assert!(!protected_product(&buy[..6]));
        assert_eq!(denial(64).unwrap().len(), 24);
        assert_eq!(denial(1632).unwrap()[0], 0);
        assert_eq!(denial(1633).unwrap()[0], 0);
        assert_eq!(denial(1769).unwrap()[0], 0);
    }
}
