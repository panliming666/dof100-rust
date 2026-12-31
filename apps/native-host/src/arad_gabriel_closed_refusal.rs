//! F187 detached exact closed Gabriel shop refusal. fd72 GameServer.Arad,
//! CharStore.Arad and AradGabriel. Only the proven current own original
//! intro/default closed shop observation, never encounter/RNG/price/spend.
//! The separate future owner bridge must establish actual authentication,
//! ordinary ready Town, source profile/day, and twice-fresh own physical read.
use crate::{
    arad_state::AradAccountState,
    store::{CharacterRecord, StoreError},
    town_entry::EntryPacket,
};
use serde_json::Value;

const NOTICE: &str = "加百列的这件商品已不可购买，请重新查看商店。";
const REJECTED_ITEM: u32 = 10319284; // Original known catalogue row; never an offer/grant.

pub(crate) fn exact_request(op: u16, body: &[u8]) -> bool {
    match op {
        1803 => body == REJECTED_ITEM.to_le_bytes(),
        1804 => body.is_empty(),
        _ => false,
    }
}

fn default_closed(row: &CharacterRecord, account: &Value, now: i64) -> bool {
    // Reuse the separately reviewed exact ordinary prior intro/owner
    // structural observation. Not permission to run or buy anything.
    if !crate::arad_conquest_no_run_refusal::own_empty_conquest(row, account, now) {
        return false;
    }
    let Ok(day) = crate::journey::service_day(now) else {
        return false;
    };
    let Some(raw) = account.get("AradState").and_then(Value::as_str) else {
        return false;
    };
    let Ok(value) = serde_json::from_str::<Value>(raw) else {
        return false;
    };
    let Some(gabriel) = value.get("Gabriel") else {
        return false;
    };
    if gabriel.get("Day").and_then(Value::as_i64) != Some(i64::from(day))
        || gabriel.get("Opens").and_then(Value::as_i64) != Some(0)
        || gabriel.get("Item").and_then(Value::as_u64) != Some(0)
        || gabriel.get("Sold").and_then(Value::as_bool) != Some(false)
    {
        return false;
    }
    let Ok(arad) = AradAccountState::read_native(Some(raw)) else {
        return false;
    };
    arad.gabriel.day == day
        && arad.gabriel.opens == 0
        && arad.gabriel.item == 0
        && !arad.gabriel.sold
}

pub(crate) fn plan_closed_refusal(
    row: &CharacterRecord,
    account: &Value,
    op: u16,
    body: &[u8],
    now: i64,
) -> Result<Option<Vec<EntryPacket>>, StoreError> {
    if !exact_request(op, body) || !default_closed(row, account, now) {
        return Ok(None);
    }
    let mut packet = vec![EntryPacket {
        class: 1,
        opcode: op,
        body: vec![0, 1, 0],
        compressed: false,
    }];
    if op == 1803 {
        crate::ordinary3_entry::feedback(&mut packet, NOTICE)?;
    }
    Ok(Some(packet))
}
#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use sha2::{Digest, Sha256};
    const NOW: i64 = 1_700_000_000;
    fn fixture() -> (CharacterRecord, Value) {
        let row = CharacterRecord {
            id: 1,
            account_id: "fixture".into(),
            slot: 0,
            name: "fixture".into(),
            level: 1,
            job: 9,
            state_json: json!({"grow_type":0}).to_string(),
            favorite_slot: 0,
            other: Default::default(),
        };
        let day = crate::journey::service_day(NOW).unwrap();
        let camp = i32::try_from((NOW + 7200) / 86400).unwrap();
        // Pure synthetic structure for rejection tests only. Never an
        // authenticated or persisted source/native state or quote.
        let arad = json!({"TutorialGift":true,"Recruited":false,"FirstAdventure":0,"ActivePlayer":0,"Current":null,
            "Roster":{"Heroes":[{"Id":1,"Grade":5,"Job":9,"Grow":1}],"Mercenaries":[],"Presets":[]},
            "Campaign":{"Day":camp,"Week":camp/7,"ConquerArea":0,"Runs":[],"Cleared":[],"SettledConquests":[],"Claims":{},"RestUntil":{},"RestCount":{}},
            "Gabriel":{"Day":day,"Opens":0,"Item":0,"Sold":false}});
        let account = json!({"LoginDay":day,"Coins":0,"Materials":{"Ticket":10},"AradState":arad.to_string()});
        (row, account)
    }
    #[test]
    fn exact_source_default_closed_gabriel_rejection_order() {
        let (row, account) = fixture();
        let buy = plan_closed_refusal(&row, &account, 1803, &REJECTED_ITEM.to_le_bytes(), NOW)
            .unwrap()
            .unwrap();
        assert_eq!(
            buy.iter()
                .map(|p| (p.class, p.opcode, p.compressed))
                .collect::<Vec<_>>(),
            [(1, 1803, false), (0, 488, false), (0, 488, false)]
        );
        assert_eq!(buy[0].body, [0, 1, 0]);
        // Independent fd72 CP54936 source-literal encoding; no quote data.
        let digest = |body: &[u8]| format!("{:x}", Sha256::digest(body));
        assert_eq!(buy[1].body.len(), 49);
        assert_eq!(
            digest(&buy[1].body),
            "c8a22e67c8aacc475f2b7cab77e612adf9991f1c83eef948a184db419d9ab7c0"
        );
        assert_eq!(
            digest(&buy[2].body),
            "d47950f8f0a2e8953e30ac62e013801a15d838757572f888d74e1910493012e8"
        );
        let close = plan_closed_refusal(&row, &account, 1804, &[], NOW)
            .unwrap()
            .unwrap();
        assert_eq!(close.len(), 1);
        assert_eq!(
            (close[0].class, close[0].opcode, close[0].compressed),
            (1, 1804, false)
        );
        assert_eq!(close[0].body, [0, 1, 0]);
    }
    #[test]
    fn rejects_nondefault_quote_currency_period_or_requests() {
        let (row, account) = fixture();
        let rejects = |a: &Value| {
            assert!(
                plan_closed_refusal(&row, a, 1803, &REJECTED_ITEM.to_le_bytes(), NOW)
                    .unwrap()
                    .is_none()
            )
        };
        let mut other = account.clone();
        other["Coins"] = json!(50);
        rejects(&other);
        let mut other = account.clone();
        other["Materials"]["Ticket"] = json!(0);
        rejects(&other);
        for (field, value) in [
            ("Item", json!(10319284)),
            ("Sold", json!(true)),
            ("Opens", json!(1)),
            ("Day", json!(0)),
            ("Item", Value::Null),
        ] {
            let mut other = account.clone();
            let mut arad: Value =
                serde_json::from_str(other["AradState"].as_str().unwrap()).unwrap();
            arad["Gabriel"][field] = value;
            other["AradState"] = json!(arad.to_string());
            rejects(&other);
        }
        let mut other = account.clone();
        let mut arad: Value = serde_json::from_str(other["AradState"].as_str().unwrap()).unwrap();
        arad["Gabriel"].as_object_mut().unwrap().remove("Item");
        other["AradState"] = json!(arad.to_string());
        rejects(&other);
        assert!(
            plan_closed_refusal(
                &row,
                &account,
                1803,
                &REJECTED_ITEM.to_le_bytes(),
                NOW + 86400
            )
            .unwrap()
            .is_none()
        );
        for (op, body) in [
            (1803, 0u32.to_le_bytes().to_vec()),
            (1803, vec![]),
            (1804, vec![0]),
            (1805, vec![]),
        ] {
            assert!(
                plan_closed_refusal(&row, &account, op, &body, NOW)
                    .unwrap()
                    .is_none()
            );
        }
    }
}
