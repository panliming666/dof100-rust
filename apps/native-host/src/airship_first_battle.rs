//! Detached pure expected-image comparator for actual original A112 first ordinary battle.
//! Source actual head710381 run52784207304, fixed fd72; requires genuine prior departure.
//! No registration, live writer, owner/route authority, RNG, or transport.
use super::*;

#[path = "airship_first_ship_build.rs"]
pub(crate) mod ship_build;

const MOVE: [i32; 4] = [2557, 21, 11, 14];
const FIGHT: [i32; 5] = [2557, 9, 108, 11, 14];
const PORT: i32 = 301;
const MAP: i32 = 19;
const SPAWN: i32 = 328;
const ENEMY_CELL: i32 = 501;
const ENEMY: i32 = 108;
const REGION_COLUMN: i32 = 4;
const REGION_ROW: i32 = 3;

#[derive(Clone, Copy, PartialEq, Eq)]
enum BattleStage {
    Departed3,
    MovedEnemy4,
    Won5,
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
    stage: BattleStage,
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
        || fleet["Collected"] != json!([])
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
    fleet["Port"] = json!(0);
    match stage {
        BattleStage::Departed3 => {
            fleet["Version"] = json!(3);
            fleet["Cell"] = json!(SPAWN);
        }
        BattleStage::MovedEnemy4 | BattleStage::Won5 => {
            fleet["Version"] = json!(if stage == BattleStage::Won5 { 5 } else { 4 });
            fleet["Cell"] = json!(ENEMY_CELL);
        }
    }
    let mut side = exact_side(&own["Ship"], day);
    if stage == BattleStage::Won5 {
        // Source actual first victory only (starter205 power50 vs enemy108
        // power40, source gap<=0 odds1000). This pure projection does not
        // resolve a battle or replace the source's actual RNG.
        fleet["Endurance"] = json!(10);
        fleet["Silver"] = json!(1250);
        fleet["Collected"] = json!([MAP * 1000 + ENEMY_CELL]);
        side["Revision"] = json!(4);
        side["EnduranceDay"] = json!(day);
        for id in [2, 3, 4] {
            side["Today"][id.to_string()] = json!(3);
        }
        for id in [8, 13, 14, 15, 16, 23, 24] {
            side["Total"][id.to_string()] = json!(1);
        }
    }
    own["Air2557"] = fleet;
    own["Ship"] = side;
    doc["Festivals"][owner] = own;
    Ok(doc)
}

fn put(out: &mut [u8], at: usize, number: i32) {
    out[at..at + 4].copy_from_slice(&number.to_le_bytes());
}

fn stage_panel(market: i32, sites: &Sites, stage: BattleStage) -> [u8; AIRSHIP_BODY_LEN] {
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
    let cell = if stage == BattleStage::Departed3 {
        SPAWN
    } else {
        ENEMY_CELL
    };
    put(&mut out, 4, 0);
    put(&mut out, 0x10, REGION_COLUMN);
    put(&mut out, 0x14, REGION_ROW);
    put(&mut out, 0x18, cell % 35);
    put(&mut out, 0x1c, cell / 35);
    if stage == BattleStage::Won5 {
        put(&mut out, 0x2c, 1250);
        put(&mut out, 0x38, 10);
        for id in [2, 3, 4] {
            put(&mut out, 0x4d0 + 15 * (id - 1) + 4, 3);
        }
        for id in [8, 13, 14, 15, 16, 23, 24] {
            put(&mut out, 0x4d0 + 15 * (id - 1) + 4, 1);
        }
        out[0x4d0 + 15 * (8 - 1) + 13] = 1;
        for (index, value) in [
            REGION_COLUMN,
            REGION_ROW,
            ENEMY_CELL % 35,
            ENEMY_CELL / 35,
            ENEMY,
        ]
        .into_iter()
        .enumerate()
        {
            put(&mut out, 0x8c0 + index * 4, value);
        }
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

fn fail_collected() -> Vec<u8> {
    let mut out = vec![0; 47];
    out[1..3].copy_from_slice(&19u16.to_le_bytes());
    put(&mut out, 3, 2557);
    put(&mut out, 7, 9);
    out
}

/// Exact expected images only. No owner/route authority, publish, RNG or
/// transaction. A caller would need an independently verified live actual
/// phase and current owner plus opaque fresh store/commit guards.
pub(crate) struct ExpectedBattle {
    pub(crate) next_document: Option<(i64, Value)>,
    pub(crate) sections: Vec<(u16, Vec<u8>)>,
    pub(crate) ack_body: Vec<u8>,
}

pub(crate) fn expected_first_battle(
    role: &CharacterRecord,
    saved: &JourneyDocument,
    now: i64,
    request: &[u8],
) -> Result<Option<ExpectedBattle>, StoreError> {
    let Some((day, market, sites)) = inputs(role, saved, now)? else {
        return Ok(None);
    };
    let Some(actual) = saved.document.as_ref() else {
        return Ok(None);
    };
    let (prior, next, action, values): (_, _, _, &[i32]) = if exact_request(request, &MOVE) {
        (BattleStage::Departed3, BattleStage::MovedEnemy4, 21, &[])
    } else if exact_request(request, &FIGHT) {
        // Exact source already-collected response is read-only; not a
        // second battle or permission to call RNG. All other repeats reject
        // the comparator and do not produce a generic protocol refusal.
        if actual == &exact_document(&role.account_id, day, &sites, BattleStage::Won5)? {
            let panel = stage_panel(market, &sites, BattleStage::Won5);
            return Ok(Some(ExpectedBattle {
                next_document: None,
                sections: vec![(2072, panel.to_vec())],
                ack_body: fail_collected(),
            }));
        }
        (
            BattleStage::MovedEnemy4,
            BattleStage::Won5,
            9,
            &[1, 250, 0, 0],
        )
    } else {
        return Ok(None);
    };
    if actual != &exact_document(&role.account_id, day, &sites, prior)? {
        return Ok(None);
    }
    let Some(next_revision) = saved.revision.checked_add(1) else {
        return Ok(None);
    };
    let expected = exact_document(&role.account_id, day, &sites, next)?;
    let mut next_document = (*actual).clone();
    let own = next_document
        .get_mut("Festivals")
        .and_then(|owners| owners.get_mut(&role.account_id))
        .ok_or_else(invalid)?;
    match next {
        BattleStage::MovedEnemy4 => {
            let fleet = own.get_mut("Air2557").ok_or_else(invalid)?;
            fleet["Version"] = json!(4);
            fleet["Cell"] = json!(ENEMY_CELL);
        }
        BattleStage::Won5 => {
            let fleet = own.get_mut("Air2557").ok_or_else(invalid)?;
            fleet["Version"] = json!(5);
            let endurance = fleet["Endurance"].as_i64().ok_or_else(invalid)?;
            let silver = fleet["Silver"].as_i64().ok_or_else(invalid)?;
            fleet["Endurance"] = json!(endurance.checked_sub(3).ok_or_else(invalid)?);
            fleet["Silver"] = json!(
                silver
                    .checked_add(250)
                    .filter(|v| *v <= i64::from(i32::MAX))
                    .ok_or_else(invalid)?
            );
            fleet["Collected"]
                .as_array_mut()
                .ok_or_else(invalid)?
                .push(json!(MAP * 1000 + ENEMY_CELL));
            let side = own.get_mut("Ship").ok_or_else(invalid)?;
            side["Revision"] = json!(4);
            side["EnduranceDay"] = json!(day);
            for id in [2, 3, 4] {
                side["Today"][id.to_string()] = json!(3);
            }
            for id in [8, 13, 14, 15, 16, 23, 24] {
                side["Total"][id.to_string()] = json!(1);
            }
        }
        BattleStage::Departed3 => return Ok(None),
    }
    if next_document != expected {
        return Ok(None);
    }
    let panel = stage_panel(market, &sites, next);
    let sections = if action == 21 {
        vec![(2075, section(&panel))]
    } else {
        vec![
            (
                2076,
                [&panel[..0x44], &panel[0x890..], &panel[0xd0..0x4d0]].concat(),
            ),
            (2074, [&panel[..0x44], &panel[0x4d0..0x890]].concat()),
        ]
    };
    Ok(Some(ExpectedBattle {
        next_document: Some((next_revision, next_document)),
        sections,
        ack_body: ack(action, values),
    }))
}

/// Pure expected same-day post-victory full view. Not C4 admission or
/// permission to resume another sea action.
pub(crate) fn expected_enemy_move(
    role: &CharacterRecord,
    saved: &JourneyDocument,
    now: i64,
    request: &[u8],
) -> Result<Option<super::navigation::ExpectedNavigation>, StoreError> {
    if !exact_request(request, &MOVE) {
        return Ok(None);
    }
    let Some(plan) = expected_first_battle(role, saved, now, request)? else {
        return Ok(None);
    };
    let Some(next_document) = plan.next_document else {
        return Ok(None);
    };
    let mut sections = plan.sections.into_iter();
    let Some((section_opcode, section_body)) = sections.next() else {
        return Ok(None);
    };
    if section_opcode != 2075 || sections.next().is_some() {
        return Ok(None);
    }
    Ok(Some(super::navigation::ExpectedNavigation {
        next_document,
        section_opcode,
        section_body,
        ack_body: plan.ack_body,
    }))
}
pub(crate) fn expected_battle_write(
    role: &CharacterRecord,
    saved: &JourneyDocument,
    now: i64,
    request: &[u8],
) -> Result<Option<ExpectedBattle>, StoreError> {
    if !exact_request(request, &FIGHT) {
        return Ok(None);
    }
    Ok(
        expected_first_battle(role, saved, now, request)?.filter(|p| {
            p.next_document.is_some()
                && p.sections.iter().map(|(op, _)| *op).eq([2076, 2074])
                && p.ack_body.len() == 45
        }),
    )
}
pub(crate) fn expected_battle_replay(
    role: &CharacterRecord,
    saved: &JourneyDocument,
    now: i64,
    request: &[u8],
) -> Result<Option<ExpectedBattle>, StoreError> {
    if !exact_request(request, &FIGHT) {
        return Ok(None);
    }
    Ok(
        expected_first_battle(role, saved, now, request)?.filter(|p| {
            p.next_document.is_none()
                && p.sections.iter().map(|(op, _)| *op).eq([2072])
                && p.ack_body == fail_collected()
        }),
    )
}
pub(crate) fn retained_won_body(
    role: &CharacterRecord,
    saved: &JourneyDocument,
    now: i64,
) -> Result<Option<Vec<u8>>, StoreError> {
    let Some((day, market, sites)) = inputs(role, saved, now)? else {
        return Ok(None);
    };
    let expected = exact_document(&role.account_id, day, &sites, BattleStage::Won5)?;
    Ok((saved.document.as_ref() == Some(&expected))
        .then(|| stage_panel(market, &sites, BattleStage::Won5).to_vec()))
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
    fn departed() -> JourneyDocument {
        let row = role();
        let sites = Sites {
            boxes: BOXES[..10].try_into().unwrap(),
            treasures: std::array::from_fn(|i| TREASURES[i][0]),
        };
        JourneyDocument {
            revision: 3,
            document: Some(
                exact_document(
                    &row.account_id,
                    service_day(NOW).unwrap(),
                    &sites,
                    BattleStage::Departed3,
                )
                .unwrap(),
            ),
        }
    }
    fn as_doc(value: ExpectedBattle) -> JourneyDocument {
        let (revision, doc) = value.next_document.unwrap();
        JourneyDocument {
            revision,
            document: Some(doc),
        }
    }
    fn at(body: &[u8], off: usize) -> i32 {
        i32::from_le_bytes(body[off..off + 4].try_into().unwrap())
    }
    #[test]
    fn exact_source_first_enemy_move_win_and_collected_repeat() {
        let row = role();
        let prior = departed();
        assert!(
            expected_first_battle(&row, &prior, NOW, &request(&FIGHT))
                .unwrap()
                .is_none()
        );
        let movement = expected_first_battle(&row, &prior, NOW, &request(&MOVE))
            .unwrap()
            .unwrap();
        assert_eq!(movement.sections.len(), 1);
        assert_eq!(movement.sections[0].0, 2075);
        assert_eq!(at(&movement.sections[0].1, 0x18), 11);
        assert_eq!(at(&movement.sections[0].1, 0x1c), 14);
        assert_eq!(movement.ack_body, ack(21, &[]));
        let moved = as_doc(movement);
        assert_eq!(moved.revision, 4);
        let victory = expected_first_battle(&row, &moved, NOW, &request(&FIGHT))
            .unwrap()
            .unwrap();
        assert_eq!(
            victory.sections.iter().map(|r| r.0).collect::<Vec<_>>(),
            vec![2076, 2074]
        );
        assert_eq!(at(&victory.sections[0].1, 0x2c), 1250);
        assert_eq!(at(&victory.sections[0].1, 0x38), 10);
        assert_eq!(at(&victory.sections[0].1, 0x44 + 0x30), 4);
        assert_eq!(at(&victory.sections[0].1, 0x44 + 0x30 + 16), 108);
        assert_eq!(at(&victory.ack_body, 13), 1);
        assert_eq!(at(&victory.ack_body, 17), 250);
        let won = as_doc(victory);
        assert_eq!(won.revision, 5);
        let own = &won.document.as_ref().unwrap()["Festivals"][&row.account_id];
        assert!(
            own["Air2557"]["Collected"] == json!([19501])
                && own["Air2557"]["Endurance"] == 10
                && own["Air2557"]["Silver"] == 1250
        );
        assert!(
            own["Ship"]["Revision"] == 4
                && own["Ship"]["Today"]["2"] == 3
                && own["Ship"]["Total"]["8"] == 1
        );
        let repeat = expected_first_battle(&row, &won, NOW, &request(&FIGHT))
            .unwrap()
            .unwrap();
        assert!(repeat.next_document.is_none());
        let retained = retained_won_body(&row, &won, NOW).unwrap().unwrap();
        assert_eq!(repeat.sections, vec![(2072, retained)]);
        assert_eq!(repeat.ack_body, fail_collected());
        assert!(
            expected_first_battle(&row, &won, NOW, &request(&MOVE))
                .unwrap()
                .is_none()
        );
    }
    #[test]
    fn battle_other_owner_day_route_and_mixed_state_are_unsupported() {
        let row = role();
        let prior = departed();
        for wrong in [
            request(&[2557, 21, 12, 7]),
            request(&[2557, 9, 109, 11, 14]),
            request(&[2557, 10, 108, 11, 14]),
            request(&[2557, 21, 11, 14, 0]),
        ] {
            assert!(
                expected_first_battle(&row, &prior, NOW, &wrong)
                    .unwrap()
                    .is_none()
            );
        }
        let mut foreign = row.clone();
        foreign.account_id = "other".to_owned();
        assert!(
            expected_first_battle(&foreign, &prior, NOW, &request(&MOVE))
                .unwrap()
                .is_none()
        );
        assert!(
            expected_first_battle(&row, &prior, NOW + 86400, &request(&MOVE))
                .unwrap()
                .is_none()
        );
        let mut mixed = prior.clone();
        mixed.document.as_mut().unwrap()["Festivals"][&row.account_id]["Air2557"]["Cargo"] =
            json!({"1":1});
        assert!(
            expected_first_battle(&row, &mixed, NOW, &request(&MOVE))
                .unwrap()
                .is_none()
        );
        assert!(retained_won_body(&row, &prior, NOW).unwrap().is_none());
    }
}

pub(crate) fn exact_won_archive(
    row: &CharacterRecord,
    raw: &Value,
    normalized: &Value,
    now: i64,
    whole: &Value,
) -> bool {
    if raw != normalized
        || row.account_id.is_empty()
        || row.id == 0
        || row.slot != 0
        || row.level != 1
        || row.job != 2
        || row
            .state()
            .ok()
            .as_ref()
            .is_none_or(|v| v.get("grow_type").and_then(Value::as_u64) != Some(1))
        || !(1..=253_402_300_799).contains(&now)
    {
        return false;
    }
    let Ok(day) = service_day(now) else {
        return false;
    };
    let Some(sites) = Sites::from_fleet(&raw["Air2557"]) else {
        return false;
    };
    exact_document(&row.account_id, day, &sites, BattleStage::Won5).is_ok_and(|expected| {
        &expected == whole && expected["Festivals"][row.account_id.as_str()] == *raw
    })
}
