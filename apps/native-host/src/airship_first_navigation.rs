//! Detached A106/A108 exact source first departure and same-port dock
//! expected-image comparator. Source actual #663 and #676, fixed fd72.
//! Future private child of the already verified A103 first fleet core.
//! No writer, live registration, transport authority, map admission,
//! route, movement clock, new exploration, reward or source state import.
//! Actual A104 formation, current owner and actual observed source phases
//! are independent future prerequisites. Synthetic values in pure tests
//! are never inserted into a source or native fixture.

use super::*;

#[path = "airship_manual_transit.rs"]
pub(crate) mod manual_transit;

#[path = "airship_first_auto_return.rs"]
mod auto_return;

const DEPART: [i32; 2] = [2557, 13];
const MOVE: [i32; 4] = [2557, 21, 12, 7];
const DOCK: [i32; 5] = [2557, 16, 301, 12, 7];
const PORT: i32 = 301;
const MAP: i32 = 19;
const SPAWN: i32 = 328;
const PORT_CELL: i32 = 257;
const REGION_COLUMN: i32 = 4;
const REGION_ROW: i32 = 3;

#[derive(Clone, Copy, PartialEq, Eq)]
enum NavigationStage {
    Formed2,
    Departed3,
    Moved4,
    Docked5,
}

fn exact_request(body: &[u8], expected: &[i32]) -> bool {
    body.len() == expected.len() * 4
        && body
            .chunks_exact(4)
            .zip(expected)
            .all(|(bytes, value)| bytes == value.to_le_bytes())
}

fn exact_document(
    owner: &str,
    day: i32,
    sites: &Sites,
    stage: NavigationStage,
) -> Result<Value, StoreError> {
    if owner.is_empty() || day <= 0 {
        return Err(invalid());
    }
    let mut doc = NativeJourneyCatalog::pinned()?.document(None)?;
    let mut own = NativeFestivalCatalog::pinned()?.normalize_account(None)?;
    let mut fleet = exact_fleet(&own["Air2557"], day, sites);
    if fleet["Port"] != PORT
        || fleet["Home"] != PORT
        || fleet["Map"] != MAP
        || fleet["Cell"] != SPAWN
        || fleet["Destination"] != 0
        || fleet["ArriveAt"] != 0
        || fleet["Visited"] != json!([PORT])
        || fleet["Silver"] != 1000
        || fleet["Endurance"] != 0
        || fleet["Using"] != json!([])
        || fleet["Formations"] != 2
        || fleet["Cargo"] != json!({})
        || fleet["Purchases"] != json!({})
        || fleet["Treasures"] != json!([])
        || fleet["Ships"]
            .as_array()
            .is_none_or(|ships| ships.len() != 1)
        || fleet["Ships"][0]["Number"] != 1
        || fleet["Ships"][0]["Model"] != 205
        || fleet["Ships"][0]["Level"] != 1
    {
        return Err(invalid());
    }
    // The exact original already formed starter, not a grant.
    fleet["Using"] = json!([1]);
    fleet["Formations"] = json!(1);
    fleet["Endurance"] = json!(13);
    fleet["Version"] = json!(2);
    match stage {
        NavigationStage::Formed2 => {}
        NavigationStage::Departed3 => {
            fleet["Version"] = json!(3);
            fleet["Port"] = json!(0);
            fleet["Cell"] = json!(SPAWN);
        }
        NavigationStage::Moved4 => {
            fleet["Version"] = json!(4);
            fleet["Port"] = json!(0);
            fleet["Cell"] = json!(PORT_CELL);
        }
        NavigationStage::Docked5 => {
            fleet["Version"] = json!(5);
            fleet["Port"] = json!(PORT);
            fleet["Cell"] = json!(SPAWN);
        }
    }
    own["Air2557"] = fleet;
    own["Ship"] = exact_side(&own["Ship"], day);
    doc["Festivals"][owner] = own;
    Ok(doc)
}

fn put(out: &mut [u8], at: usize, number: i32) {
    out[at..at + 4].copy_from_slice(&number.to_le_bytes());
}

fn stage_panel(market: i32, sites: &Sites, stage: NavigationStage) -> [u8; AIRSHIP_BODY_LEN] {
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
    if matches!(stage, NavigationStage::Departed3 | NavigationStage::Moved4) {
        let cell = if stage == NavigationStage::Departed3 {
            SPAWN
        } else {
            PORT_CELL
        };
        put(&mut out, 4, 0);
        put(&mut out, 0x10, REGION_COLUMN);
        put(&mut out, 0x14, REGION_ROW);
        put(&mut out, 0x18, cell % 35);
        put(&mut out, 0x1c, cell / 35);
    }
    out
}

fn section(panel: &[u8; AIRSHIP_BODY_LEN]) -> Vec<u8> {
    [&panel[..0x44], &panel[0xd0..0x4d0]].concat()
}

fn ack(action: i32, values: &[i32]) -> Vec<u8> {
    let mut out = vec![0; 45];
    out[0] = 1;
    put(&mut out, 1, 2557);
    put(&mut out, 5, action);
    for (i, value) in values.iter().copied().enumerate() {
        put(&mut out, 13 + 4 * i, value);
    }
    out
}

/// Expected decoded source view and exact uncompressed body of ACK only.
/// No transport packet, route permission or opaque store write. Caller
/// must independently compare actual source/native observed chronology.
pub(crate) struct ExpectedNavigation {
    pub(crate) next_document: (i64, Value),
    pub(crate) section_opcode: u16,
    pub(crate) section_body: Vec<u8>,
    pub(crate) ack_body: Vec<u8>,
}

fn inputs(
    role: &CharacterRecord,
    saved: &JourneyDocument,
    now: i64,
) -> Result<Option<(i32, i32, Sites)>, StoreError> {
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
    let Some(sites) = saved
        .document
        .as_ref()
        .and_then(|doc| doc.get("Festivals"))
        .and_then(|owners| owners.get(&role.account_id))
        .and_then(|book| book.get("Air2557"))
        .and_then(Sites::from_fleet)
    else {
        return Ok(None);
    };
    Ok(Some((day, market, sites)))
}

/// Exact source actions, each requiring the complete preceding
/// same-owner canonical document from independent actual source evidence.
/// Unknown choices and repeated legal actions return None, not a blanket
/// refusal or new movement/route authority.
pub(crate) fn expected_navigation(
    role: &CharacterRecord,
    saved: &JourneyDocument,
    now: i64,
    request: &[u8],
) -> Result<Option<ExpectedNavigation>, StoreError> {
    let Some((day, market, sites)) = inputs(role, saved, now)? else {
        return Ok(None);
    };
    let Some(actual) = saved.document.as_ref() else {
        return Ok(None);
    };
    let Some(next_revision) = saved.revision.checked_add(1) else {
        return Ok(None);
    };
    let (prior, next, action, opcode, values): (_, _, _, _, &[i32]) =
        if exact_request(request, &DEPART) {
            (
                NavigationStage::Formed2,
                NavigationStage::Departed3,
                13,
                2072,
                &[],
            )
        } else if exact_request(request, &MOVE) {
            (
                NavigationStage::Departed3,
                NavigationStage::Moved4,
                21,
                2075,
                &[],
            )
        } else if exact_request(request, &DOCK) {
            (
                NavigationStage::Moved4,
                NavigationStage::Docked5,
                16,
                2072,
                &[PORT, 1],
            )
        } else {
            // Only the fixed source-derived pure business calculation.
            // Existing caller admission/dispatch is unchanged.
            if let Some(plan) = super::battle::expected_enemy_move(role, saved, now, request)? {
                return Ok(Some(plan));
            }
            return auto_return::expected_auto_route(role, saved, now, request);
        };
    if actual != &exact_document(&role.account_id, day, &sites, prior)? {
        return Ok(None);
    }
    let next_document = exact_document(&role.account_id, day, &sites, next)?;
    let panel = stage_panel(market, &sites, next);
    let section_body = if opcode == 2075 {
        section(&panel)
    } else {
        panel.to_vec()
    };
    Ok(Some(ExpectedNavigation {
        next_document: (next_revision, next_document),
        section_opcode: opcode,
        section_body,
        ack_body: ack(action, values),
    }))
}

/// Read-only expected arrival for the existing fixed return stage.
pub(crate) fn expected_natural_arrival(
    role: &CharacterRecord,
    saved: &JourneyDocument,
    now: i64,
) -> Result<Option<ExpectedNavigation>, StoreError> {
    Ok(
        auto_return::expected_due_return(role, saved, now)?.map(|plan| ExpectedNavigation {
            next_document: plan.next_document,
            section_opcode: 2072,
            section_body: plan.panel,
            ack_body: Vec::new(),
        }),
    )
}
pub(crate) fn retained_auto_returned_body(
    role: &CharacterRecord,
    saved: &JourneyDocument,
    now: i64,
) -> Result<Option<Vec<u8>>, StoreError> {
    auto_return::retained_returned_body(role, saved, now)
}
pub(crate) fn exact_returned_archive(
    row: &CharacterRecord,
    raw: &Value,
    normalized: &Value,
    now: i64,
    whole: &Value,
) -> bool {
    auto_return::exact_returned_archive(row, raw, normalized, now, whole)
}

/// Pure read-only expected full N2072 after exact same-port Docked5.
/// No fresh selection authority, persistence, rollover or new route.
pub(crate) fn retained_docked_body(
    role: &CharacterRecord,
    saved: &JourneyDocument,
    now: i64,
) -> Result<Option<Vec<u8>>, StoreError> {
    let Some((day, market, sites)) = inputs(role, saved, now)? else {
        return Ok(None);
    };
    let expected = exact_document(&role.account_id, day, &sites, NavigationStage::Docked5)?;
    Ok((saved.document.as_ref() == Some(&expected))
        .then(|| stage_panel(market, &sites, NavigationStage::Docked5).to_vec()))
}

/// Exact same-day docked5 owner archive permits only the existing
/// support-clone admission. Never rewrites raw data or mints navigation.
pub(crate) fn exact_docked_archive(
    row: &CharacterRecord,
    raw: &Value,
    normalized: &Value,
    now: i64,
) -> bool {
    if raw != normalized
        || row.id == 0
        || row.account_id.is_empty()
        || row.slot != 0
        || row.level != 1
        || row.job != 2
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
    exact_document(&row.account_id, day, &sites, NavigationStage::Docked5)
        .ok()
        .and_then(|doc| {
            doc.get("Festivals")
                .and_then(|v| v.get(&row.account_id))
                .cloned()
        })
        .as_ref()
        == Some(raw)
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
    fn request(values: &[i32]) -> Vec<u8> {
        values.iter().copied().flat_map(i32::to_le_bytes).collect()
    }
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
                    NavigationStage::Formed2,
                )
                .unwrap(),
            ),
        }
    }
    fn as_doc(expected: ExpectedNavigation) -> JourneyDocument {
        JourneyDocument {
            revision: expected.next_document.0,
            document: Some(expected.next_document.1),
        }
    }
    fn at(body: &[u8], off: usize) -> i32 {
        i32::from_le_bytes(body[off..off + 4].try_into().unwrap())
    }
    #[test]
    fn exact_source_own_first_departure_move_dock_and_retained() {
        let role = role();
        let formed = formed();
        let before = formed.clone();
        let day = service_day(NOW).unwrap();
        let market = (day - service_day(0).unwrap()).rem_euclid(49);
        let sites = Sites::from_fleet(
            &formed.document.as_ref().unwrap()["Festivals"][&role.account_id]["Air2557"],
        )
        .unwrap();
        let arranged = stage_panel(market, &sites, NavigationStage::Formed2);
        let departed = expected_navigation(&role, &formed, NOW, &request(&DEPART))
            .unwrap()
            .unwrap();
        assert_eq!(formed, before);
        assert_eq!(departed.next_document.0, 3);
        assert_eq!(departed.section_opcode, 2072);
        assert_eq!(departed.section_body.len(), AIRSHIP_BODY_LEN);
        assert_eq!(at(&departed.section_body, 4), 0);
        assert_eq!(at(&departed.section_body, 0x18), SPAWN % 35);
        assert_eq!(at(&departed.section_body, 0x1c), SPAWN / 35);
        assert_eq!(departed.ack_body, ack(13, &[]));
        let mut expected = arranged;
        put(&mut expected, 4, 0);
        put(&mut expected, 0x10, REGION_COLUMN);
        put(&mut expected, 0x14, REGION_ROW);
        put(&mut expected, 0x18, SPAWN % 35);
        put(&mut expected, 0x1c, SPAWN / 35);
        assert_eq!(departed.section_body, expected);
        let departed = as_doc(departed);
        assert!(
            expected_navigation(&role, &departed, NOW, &request(&DOCK))
                .unwrap()
                .is_none()
        );
        let moved = expected_navigation(&role, &departed, NOW, &request(&MOVE))
            .unwrap()
            .unwrap();
        assert_eq!(moved.next_document.0, 4);
        assert_eq!(moved.section_opcode, 2075);
        put(&mut expected, 0x18, PORT_CELL % 35);
        put(&mut expected, 0x1c, PORT_CELL / 35);
        assert_eq!(moved.section_body, section(&expected));
        assert_eq!(moved.ack_body, ack(21, &[]));
        let moved = as_doc(moved);
        let docked = expected_navigation(&role, &moved, NOW, &request(&DOCK))
            .unwrap()
            .unwrap();
        assert_eq!(docked.next_document.0, 5);
        assert_eq!(docked.section_opcode, 2072);
        assert_eq!(docked.section_body, arranged);
        assert_eq!(docked.ack_body, ack(16, &[PORT, 1]));
        assert_eq!(at(&docked.ack_body, 13), PORT);
        assert_eq!(at(&docked.ack_body, 17), 1);
        let docked = as_doc(docked);
        let mut reversed = docked.document.clone().unwrap();
        reversed["Festivals"][&role.account_id]["Air2557"]["Version"] = json!(2);
        assert_eq!(Some(reversed), formed.document);
        assert_eq!(
            retained_docked_body(&role, &docked, NOW).unwrap(),
            Some(arranged.to_vec())
        );
        assert!(
            expected_navigation(&role, &docked, NOW, &request(&DEPART))
                .unwrap()
                .is_none()
        );
    }

    #[test]
    fn other_routes_days_owners_and_state_are_unsupported() {
        let role = role();
        let saved = formed();
        for input in [
            request(&MOVE),
            request(&DOCK),
            request(&[2557, 13, 0]),
            request(&[2557, 21, 13, 9]),
            request(&[2557, 16, 302, 12, 7]),
        ] {
            assert!(
                expected_navigation(&role, &saved, NOW, &input)
                    .unwrap()
                    .is_none()
            );
        }
        assert!(
            expected_navigation(&role, &saved, NOW + 86400, &request(&DEPART))
                .unwrap()
                .is_none()
        );
        let mut foreign = role.clone();
        foreign.account_id = "other".to_owned();
        assert!(
            expected_navigation(&foreign, &saved, NOW, &request(&DEPART))
                .unwrap()
                .is_none()
        );
        let mut mixed = saved.clone();
        mixed.document.as_mut().unwrap()["Festivals"][&role.account_id]["Air2557"]["Visited"] =
            json!([PORT, 302]);
        assert!(
            expected_navigation(&role, &mixed, NOW, &request(&DEPART))
                .unwrap()
                .is_none()
        );
        let mut cargo = saved.clone();
        cargo.document.as_mut().unwrap()["Festivals"][&role.account_id]["Air2557"]["Cargo"] =
            json!({"1":1});
        assert!(
            expected_navigation(&role, &cargo, NOW, &request(&DEPART))
                .unwrap()
                .is_none()
        );
        assert!(retained_docked_body(&role, &saved, NOW).unwrap().is_none());
    }
    #[test]
    fn docked_archive_only_same_day_exact_raw_owner() {
        let role = role();
        let formed = formed();
        let departed = as_doc(
            expected_navigation(&role, &formed, NOW, &request(&DEPART))
                .unwrap()
                .unwrap(),
        );
        let moved = as_doc(
            expected_navigation(&role, &departed, NOW, &request(&MOVE))
                .unwrap()
                .unwrap(),
        );
        let docked = as_doc(
            expected_navigation(&role, &moved, NOW, &request(&DOCK))
                .unwrap()
                .unwrap(),
        );
        let raw = &docked.document.as_ref().unwrap()["Festivals"][&role.account_id];
        assert!(exact_docked_archive(&role, raw, raw, NOW));
        assert!(!exact_docked_archive(&role, raw, raw, NOW + 86400));
        let moved = &moved.document.as_ref().unwrap()["Festivals"][&role.account_id];
        assert!(!exact_docked_archive(&role, moved, moved, NOW));
        let mut changed = raw.clone();
        changed["Air2557"]["Endurance"] = json!(12);
        assert!(!exact_docked_archive(&role, &changed, &changed, NOW));
        assert!(!exact_docked_archive(&role, raw, &changed, NOW));
    }
}
