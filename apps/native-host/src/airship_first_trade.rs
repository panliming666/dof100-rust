//! Detached A109/A110 exact source ordinary current-port trade comparator.
//! Source actual #658 first purchase and subsequent A110 actual source sale.
//! Pure expected-image comparator and read-only archive shape. No writer, current-owner witness,
//! quote authority, live action, general trade, acquisition, or source state
//! import. A future caller needs actual prior A104 formation and real current
//! own visible source trade quote before any action can be implemented.
use super::*;
use crate::town_entry::EntryPacket;

const BUY: [i32; 3] = [2557, 7, 1];
const SELL: [i32; 3] = [2557, 5, 0];
const ITEM1_PRICE: i32 = 200;
// Fixed fd72 FestivalPlay.Pvf.cs item1 at port301 CityColumns=0:
// each of all 49 DailyPrices rows is 190, and no Trending record for
// this same port includes item1. No other item/port/trend is represented.
const ITEM1_ORIGIN_SALE: i32 = 190;

#[derive(Clone, Copy, PartialEq, Eq)]
enum TradeStage {
    Formed2,
    Bought3,
    Sold4,
}

fn exact_request(body: &[u8], expected: [i32; 3]) -> bool {
    body.len() == 12
        && body
            .chunks_exact(4)
            .zip(expected)
            .all(|(bytes, value)| bytes == value.to_le_bytes())
}

fn exact_document(
    owner: &str,
    day: i32,
    sites: &Sites,
    stage: TradeStage,
) -> Result<Value, StoreError> {
    if owner.is_empty() || day <= 0 {
        return Err(invalid());
    }
    let mut document = NativeJourneyCatalog::pinned()?.document(None)?;
    let mut own = NativeFestivalCatalog::pinned()?.normalize_account(None)?;
    let mut fleet = exact_fleet(&own["Air2557"], day, sites);
    fleet["Using"] = json!([1]);
    fleet["Formations"] = json!(1);
    fleet["Endurance"] = json!(13);
    fleet["Version"] = json!(2);
    let mut side = exact_side(&own["Ship"], day);
    match stage {
        TradeStage::Formed2 => {}
        TradeStage::Bought3 => {
            fleet["Version"] = json!(3);
            fleet["Silver"] = json!(1000 - ITEM1_PRICE);
            fleet["Cargo"] = json!({"1":1});
            fleet["Purchases"] = json!({"1":1});
        }
        TradeStage::Sold4 => {
            fleet["Version"] = json!(4);
            fleet["Silver"] = json!(1000 - ITEM1_PRICE + ITEM1_ORIGIN_SALE);
            fleet["Purchases"] = json!({"1":1});
            // The one held nonhidden item1 sale matches no sell-specific
            // mission, followed by five source achieve-sell-price rows.
            // Source SideLog.Add increments revision twice in that order.
            side["Revision"] = json!(3);
            side["Total"] = json!({
                "17":ITEM1_ORIGIN_SALE,
                "18":ITEM1_ORIGIN_SALE,
                "19":ITEM1_ORIGIN_SALE,
                "20":ITEM1_ORIGIN_SALE,
                "21":ITEM1_ORIGIN_SALE
            });
        }
    }
    own["Air2557"] = fleet;
    own["Ship"] = side;
    document["Festivals"][owner] = own;
    Ok(document)
}

fn put(out: &mut [u8], at: usize, number: i32) {
    out[at..at + 4].copy_from_slice(&number.to_le_bytes());
}

fn stage_panel(market: i32, sites: &Sites, stage: TradeStage) -> [u8; AIRSHIP_BODY_LEN] {
    let mut out = body(market, sites);
    for (at, number) in [
        (0x28, 1),
        (0x30, 13),
        (0x38, 13),
        (0x3c, 50),
        (0x40, 3),
        (0x44, 0),
    ] {
        put(&mut out, at, number);
    }
    out[0x60] = 1;
    match stage {
        TradeStage::Formed2 => {}
        TradeStage::Bought3 => {
            put(&mut out, 0x2c, 1000 - ITEM1_PRICE);
            put(&mut out, 0xd0, 1);
        }
        TradeStage::Sold4 => {
            put(&mut out, 0x2c, 1000 - ITEM1_PRICE + ITEM1_ORIGIN_SALE);
            for id in 17..=21 {
                put(&mut out, 0x4d0 + 15 * (id - 1) + 4, ITEM1_ORIGIN_SALE);
            }
        }
    }
    out
}

fn packet(class: u8, opcode: u16, body: Vec<u8>) -> EntryPacket {
    EntryPacket {
        class,
        opcode,
        body,
        compressed: false,
    }
}
fn section(panel: &[u8; AIRSHIP_BODY_LEN], begin: usize, end: usize) -> Vec<u8> {
    let mut result = panel[..0x44].to_vec();
    result.extend_from_slice(&panel[begin..end]);
    result
}
fn ack(action: i32, success: bool) -> EntryPacket {
    let mut out = vec![0; if success { 45 } else { 47 }];
    let offset = if success {
        out[0] = 1;
        1
    } else {
        out[1..3].copy_from_slice(&19u16.to_le_bytes());
        3
    };
    put(&mut out, offset, 2557);
    put(&mut out, offset + 4, action);
    packet(1, 681, out)
}

/// Expected image only. No opaque write type, no actual authority. The
/// duplicate source proof fixed the unchanged full view/Fail19 and count
/// of two own feedback packets, not their exact message bodies.
pub(crate) struct ExpectedTrade {
    pub(crate) next_document: Option<(i64, Value)>,
    pub(crate) exact_packets: Vec<EntryPacket>,
    pub(crate) additional_source_feedback_count: usize,
}

pub(crate) fn expected_trade(
    role: &CharacterRecord,
    saved: &JourneyDocument,
    now: i64,
    request: &[u8],
) -> Result<Option<ExpectedTrade>, StoreError> {
    if role.account_id.is_empty()
        || role.id == 0
        || role.slot != 0
        || role.level != 1
        || role.job != 2
        || role.state()?.get("grow_type").and_then(Value::as_u64) != Some(1)
        || !(1..=253_402_300_799).contains(&now)
        || saved.revision <= 0
    {
        return Ok(None);
    }
    let day = service_day(now)?;
    let market = day
        .checked_sub(service_day(0)?)
        .ok_or_else(invalid)?
        .rem_euclid(49);
    let Some(document) = saved.document.as_ref() else {
        return Ok(None);
    };
    let Some(own) = document
        .get("Festivals")
        .and_then(|v| v.get(&role.account_id))
    else {
        return Ok(None);
    };
    let Some(sites) = Sites::from_fleet(&own["Air2557"]) else {
        return Ok(None);
    };
    let owner = &role.account_id;
    let formed = exact_document(owner, day, &sites, TradeStage::Formed2)?;
    let bought = exact_document(owner, day, &sites, TradeStage::Bought3)?;
    let sold = exact_document(owner, day, &sites, TradeStage::Sold4)?;
    if document == &sold && exact_request(request, SELL) {
        return Ok(Some(ExpectedTrade {
            next_document: None,
            exact_packets: vec![
                packet(
                    0,
                    2072,
                    stage_panel(market, &sites, TradeStage::Sold4).to_vec(),
                ),
                ack(5, false),
            ],
            additional_source_feedback_count: 2,
        }));
    }
    let Some(revision) = saved.revision.checked_add(1) else {
        return Ok(None);
    };
    let (next, stage, action, notice) = if document == &formed && exact_request(request, BUY) {
        (
            bought,
            TradeStage::Bought3,
            7,
            "飞空艇 · 购入赫顿玛尔 · 越桔 ×1，已装入货舱。花费 200 银币，余额 800。",
        )
    } else if document == &bought && exact_request(request, SELL) {
        (
            sold,
            TradeStage::Sold4,
            5,
            "飞空艇 · 售出赫顿玛尔 · 越桔 ×1，获得 190 银币，余额 990。",
        )
    } else {
        return Ok(None);
    };
    let panel = stage_panel(market, &sites, stage);
    let mut packets = vec![packet(0, 2075, section(&panel, 0xd0, 0x4d0))];
    if stage == TradeStage::Sold4 {
        packets.push(packet(0, 2074, section(&panel, 0x4d0, 0x890)));
    }
    packets.push(ack(action, true));
    crate::ordinary3_entry::feedback(&mut packets, notice)?;
    Ok(Some(ExpectedTrade {
        next_document: Some((revision, next)),
        exact_packets: packets,
        additional_source_feedback_count: 0,
    }))
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum RetainedTradeKind {
    Bought,
    Sold,
}

/// Existing source same-day cargo display only. Whole owner and all
/// source fields must be exact; no sale readiness or archive authority.
pub(crate) fn retained_trade_body(
    role: &CharacterRecord,
    saved: &JourneyDocument,
    now: i64,
) -> Result<Option<(RetainedTradeKind, Vec<u8>)>, StoreError> {
    if role.account_id.is_empty()
        || role.id == 0
        || role.slot != 0
        || role.level != 1
        || role.job != 2
        || role.state()?.get("grow_type").and_then(Value::as_u64) != Some(1)
        || !(1..=253_402_300_799).contains(&now)
        || saved.revision <= 0
    {
        return Ok(None);
    }
    let day = service_day(now)?;
    let market = day
        .checked_sub(service_day(0)?)
        .ok_or_else(invalid)?
        .rem_euclid(49);
    let Some(document) = saved.document.as_ref() else {
        return Ok(None);
    };
    let Some(sites) = document
        .get("Festivals")
        .and_then(|v| v.get(&role.account_id))
        .and_then(|v| v.get("Air2557"))
        .and_then(Sites::from_fleet)
    else {
        return Ok(None);
    };
    for (kind, stage) in [
        (RetainedTradeKind::Bought, TradeStage::Bought3),
        (RetainedTradeKind::Sold, TradeStage::Sold4),
    ] {
        if *document == exact_document(&role.account_id, day, &sites, stage)? {
            return Ok(Some((kind, stage_panel(market, &sites, stage).to_vec())));
        }
    }
    Ok(None)
}

/// Exact selected own raw canonical cargo archive for the existing
/// temporary support clone. Never changes raw state or mints a trade.
pub(crate) fn exact_trade_archive(
    row: &CharacterRecord,
    raw: &Value,
    normalized: &Value,
    now: i64,
) -> bool {
    if raw != normalized
        || row.account_id.is_empty()
        || row.id == 0
        || row.slot != 0
        || row.level != 1
        || row.job != 2
        || !(1..=253_402_300_799).contains(&now)
        || row
            .state()
            .ok()
            .and_then(|v| v.get("grow_type").and_then(Value::as_u64))
            != Some(1)
    {
        return false;
    }
    let Ok(day) = service_day(now) else {
        return false;
    };
    if day <= 0 {
        return false;
    }
    let Some(sites) = Sites::from_fleet(&raw["Air2557"]) else {
        return false;
    };
    [TradeStage::Bought3, TradeStage::Sold4]
        .into_iter()
        .any(|stage| {
            exact_document(&row.account_id, day, &sites, stage)
                .ok()
                .and_then(|doc| {
                    doc.get("Festivals")
                        .and_then(|v| v.get(&row.account_id))
                        .cloned()
                })
                .as_ref()
                == Some(raw)
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: i64 = 1_798_598_400;

    fn role() -> CharacterRecord {
        CharacterRecord {
            id: 1,
            account_id: "pure_fixture".to_owned(),
            slot: 0,
            name: "pure".to_owned(),
            level: 1,
            job: 2,
            state_json: json!({"grow_type":1}).to_string(),
            favorite_slot: 0,
            other: Default::default(),
        }
    }
    fn request(values: [i32; 3]) -> Vec<u8> {
        values.into_iter().flat_map(i32::to_le_bytes).collect()
    }
    // Synthetic private expected-image comparator only. These legal source
    // membership examples are never inserted into actual source/native state.
    fn formed() -> JourneyDocument {
        let role = role();
        let sites = Sites {
            boxes: BOXES[..10].try_into().unwrap(),
            treasures: std::array::from_fn(|i| TREASURES[i][0]),
        };
        JourneyDocument {
            revision: 2,
            document: Some(
                exact_document(
                    &role.account_id,
                    service_day(NOW).unwrap(),
                    &sites,
                    TradeStage::Formed2,
                )
                .unwrap(),
            ),
        }
    }
    #[test]
    fn exact_source_first_current_port_buy_then_same_owned_sale() {
        let role = role();
        let prior = formed();
        let unchanged = prior.clone();
        let bought = expected_trade(&role, &prior, NOW, &request(BUY))
            .unwrap()
            .unwrap();
        assert_eq!(prior, unchanged);
        assert_eq!(
            bought
                .exact_packets
                .iter()
                .map(|p| (p.class, p.opcode))
                .collect::<Vec<_>>(),
            [(0, 2075), (1, 681), (0, 488), (0, 488)]
        );
        assert_eq!(bought.additional_source_feedback_count, 0);
        let (revision, document) = bought.next_document.unwrap();
        assert_eq!(revision, 3);
        let mut reversed = document.clone();
        let fleet = &mut reversed["Festivals"][&role.account_id]["Air2557"];
        assert_eq!(fleet["Silver"], 800);
        assert_eq!(fleet["Cargo"], json!({"1":1}));
        fleet["Version"] = json!(2);
        fleet["Silver"] = json!(1000);
        fleet["Cargo"] = json!({});
        fleet["Purchases"] = json!({});
        assert_eq!(Some(reversed), prior.document);
        let current = JourneyDocument {
            revision,
            document: Some(document),
        };
        let sold = expected_trade(&role, &current, NOW, &request(SELL))
            .unwrap()
            .unwrap();
        assert_eq!(
            sold.exact_packets
                .iter()
                .map(|p| (p.class, p.opcode))
                .collect::<Vec<_>>(),
            [(0, 2075), (0, 2074), (1, 681), (0, 488), (0, 488)]
        );
        // Source SkyPacket03 row layout: Id at offset, progress at +4.
        // The actual sold N2074 section must retain every original mission Id
        // and its unclaimed flags; only progress for 17..21 changes.
        let missions = &sold.exact_packets[1].body;
        for id in 17..=21 {
            let at = 0x44 + 15 * (id - 1);
            assert_eq!(
                i32::from_le_bytes(missions[at..at + 4].try_into().unwrap()),
                id as i32
            );
            assert_eq!(
                i32::from_le_bytes(missions[at + 4..at + 8].try_into().unwrap()),
                ITEM1_ORIGIN_SALE
            );
            assert_eq!(&missions[at + 8..at + 15], &[0; 7]);
        }
        let (revision, document) = sold.next_document.unwrap();
        assert_eq!(revision, 4);
        let mut reversed = document.clone();
        let owner = &mut reversed["Festivals"][&role.account_id];
        assert_eq!(owner["Air2557"]["Silver"], 990);
        assert_eq!(owner["Air2557"]["Cargo"], json!({}));
        assert_eq!(owner["Ship"]["Revision"], 3);
        owner["Air2557"]["Version"] = json!(3);
        owner["Air2557"]["Silver"] = json!(800);
        owner["Air2557"]["Cargo"] = json!({"1":1});
        owner["Ship"]["Revision"] = json!(1);
        owner["Ship"]["Total"] = json!({});
        assert_eq!(Some(reversed), current.document);
        let retained = JourneyDocument {
            revision,
            document: Some(document),
        };
        let denied = expected_trade(&role, &retained, NOW, &request(SELL))
            .unwrap()
            .unwrap();
        assert!(denied.next_document.is_none());
        assert_eq!(denied.exact_packets[0].opcode, 2072);
        assert_eq!(&denied.exact_packets[1].body[..3], &[0, 19, 0]);
        assert_eq!(denied.additional_source_feedback_count, 2);
    }
    #[test]
    fn foreign_stale_nondefault_and_other_trade_shapes_are_unsupported() {
        let role = role();
        let prior = formed();
        assert!(
            expected_trade(&role, &prior, NOW, &request(SELL))
                .unwrap()
                .is_none()
        );
        assert!(
            expected_trade(&role, &prior, NOW, &request([2557, 7, 2]))
                .unwrap()
                .is_none()
        );
        assert!(
            expected_trade(&role, &prior, NOW + 86400, &request(BUY))
                .unwrap()
                .is_none()
        );
        let mut foreign = role.clone();
        foreign.account_id = "other".to_owned();
        assert!(
            expected_trade(&foreign, &prior, NOW, &request(BUY))
                .unwrap()
                .is_none()
        );
        let mut altered = prior.clone();
        altered.document.as_mut().unwrap()["Festivals"][&role.account_id]["Air2557"]["Silver"] =
            json!(3000);
        assert!(
            expected_trade(&role, &altered, NOW, &request(BUY))
                .unwrap()
                .is_none()
        );
        let mut mixed = prior.clone();
        mixed.document.as_mut().unwrap()["Festivals"][&role.account_id]["Tree"]["LoginAll"] =
            json!(1);
        assert!(
            expected_trade(&role, &mixed, NOW, &request(BUY))
                .unwrap()
                .is_none()
        );
    }
    #[test]
    fn exact_bought_sold_readonly_archive_and_no_other_stage() {
        let row = role();
        let prior = formed();
        let bought = expected_trade(&row, &prior, NOW, &request(BUY))
            .unwrap()
            .unwrap()
            .next_document
            .unwrap();
        let bought = JourneyDocument {
            revision: bought.0,
            document: Some(bought.1),
        };
        let sold = expected_trade(&row, &bought, NOW, &request(SELL))
            .unwrap()
            .unwrap()
            .next_document
            .unwrap();
        let sold = JourneyDocument {
            revision: sold.0,
            document: Some(sold.1),
        };
        for (kind, doc) in [
            (RetainedTradeKind::Bought, &bought),
            (RetainedTradeKind::Sold, &sold),
        ] {
            let (actual, panel) = retained_trade_body(&row, doc, NOW).unwrap().unwrap();
            assert!(actual == kind);
            assert_eq!(panel.len(), AIRSHIP_BODY_LEN);
            let raw = &doc.document.as_ref().unwrap()["Festivals"][&row.account_id];
            assert!(exact_trade_archive(&row, raw, raw, NOW));
            assert!(
                retained_trade_body(&row, doc, NOW + 86400)
                    .unwrap()
                    .is_none()
            );
            assert!(!exact_trade_archive(&row, raw, raw, NOW + 86400));
            let mut mixed = raw.clone();
            mixed["Air2557"]["Silver"] = json!(999);
            assert!(!exact_trade_archive(&row, &mixed, &mixed, NOW));
            assert!(!exact_trade_archive(&row, raw, &mixed, NOW));
        }
        assert!(retained_trade_body(&row, &prior, NOW).unwrap().is_none());
        let raw = &prior.document.as_ref().unwrap()["Festivals"][&row.account_id];
        assert!(!exact_trade_archive(&row, raw, raw, NOW));
    }
}
