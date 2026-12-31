//! A107 exact source #730 first fixed own route, comparison only.
//! No writer, timer, registration, admission or authority.
use super::*;
const GATE: [i32; 4] = [2557, 21, 17, 0];
const CROSS: [i32; 6] = [2557, 14, 4, 2, 17, 23];
const NEW_PORT_MOVE: [i32; 4] = [2557, 21, 23, 22];
const NEW_PORT_DOCK: [i32; 5] = [2557, 16, 302, 23, 22];
const AUTO: [i32; 3] = [2557, 12, 301];
fn source_auto_quote(day: i32, now: i64) -> Result<Option<(i64, i32)>, StoreError> {
    if day <= 0 || service_day(now)? != day {
        return Ok(None);
    }
    let Some(due) = now.checked_add(30) else {
        return Ok(None);
    };
    if service_day(due)? != day {
        return Ok(None);
    }
    Ok(Some((due, 12 - 3)))
}
fn source_due_arrival(day: i32, now: i64, due: i64) -> Result<bool, StoreError> {
    Ok(due > 30
        && now >= due
        && service_day(now)? == day
        && service_day(due)? == day
        && service_day(due - 30)? == day)
}
fn point(panel: &mut [u8], col: i32, row: i32, cell: i32) {
    for (offset, value) in [
        (0x10, col),
        (0x14, row),
        (0x18, cell % 35),
        (0x1c, cell / 35),
    ] {
        put(panel, offset, value);
    }
}
fn task(panel: &mut [u8], id: usize, count: i32) {
    put(panel, 0x4d0 + 15 * (id - 1) + 4, count);
}
fn image(
    owner: &str,
    day: i32,
    market: i32,
    sites: &Sites,
    version: u8,
    due: Option<i64>,
) -> Result<(Value, [u8; AIRSHIP_BODY_LEN]), StoreError> {
    if !(3..=9).contains(&version) || (version == 8 && due.is_none()) {
        return Err(invalid());
    }
    let mut doc = exact_document(owner, day, sites, NavigationStage::Departed3)?;
    let mut panel = stage_panel(market, sites, NavigationStage::Departed3);
    let book = &mut doc["Festivals"][owner];
    if version >= 4 {
        book["Air2557"]["Version"] = json!(4);
        book["Air2557"]["Cell"] = json!(17);
        point(&mut panel, 4, 3, 17);
    }
    if version >= 5 {
        for (k, v) in [
            ("Version", 5),
            ("Map", 15),
            ("Cell", 822),
            ("Endurance", 12),
        ] {
            book["Air2557"][k] = json!(v);
        }
        book["Ship"]["Revision"] = json!(2);
        book["Ship"]["EnduranceDay"] = json!(day);
        for id in [2usize, 3, 4] {
            book["Ship"]["Today"][id.to_string()] = json!(1);
            task(&mut panel, id, 1);
        }
        for id in [13usize, 14, 15, 16] {
            book["Ship"]["Total"][id.to_string()] = json!(1);
            task(&mut panel, id, 1);
        }
        point(&mut panel, 4, 2, 822);
        put(&mut panel, 0x38, 12);
    }
    if version >= 6 {
        book["Air2557"]["Version"] = json!(6);
        book["Air2557"]["Cell"] = json!(793);
        point(&mut panel, 4, 2, 793);
    }
    if version >= 7 {
        for (k, v) in [("Version", 7), ("Port", 302), ("Home", 302), ("Cell", 795)] {
            book["Air2557"][k] = json!(v);
        }
        book["Air2557"]["Visited"] = json!([301, 302]);
        book["Ship"]["Revision"] = json!(3);
        book["Ship"]["FoundCities"] = json!([302]);
        for id in [29usize, 30] {
            book["Ship"]["Total"][id.to_string()] = json!(1);
            task(&mut panel, id, 1);
        }
        put(&mut panel, 4, 1);
        put(&mut panel, 8, 302);
        put(&mut panel, 12, 302);
        point(&mut panel, 4, 2, 795);
        if i32::from_le_bytes(panel[0x896..0x89a].try_into().unwrap()) != 302 {
            return Err(invalid());
        }
        panel[0x89a] = 1;
    }
    if version >= 8 {
        book["Air2557"]["Version"] = json!(8);
        book["Air2557"]["Destination"] = json!(301);
        book["Air2557"]["ArriveAt"] = json!(due.unwrap_or(0));
        book["Air2557"]["Endurance"] = json!(9);
        book["Ship"]["Revision"] = json!(4);
        for id in [2usize, 3, 4] {
            book["Ship"]["Today"][id.to_string()] = json!(4);
            task(&mut panel, id, 4);
        }
        put(&mut panel, 4, 2);
        put(&mut panel, 12, 301);
        put(&mut panel, 0x38, 9);
        panel[0x20..0x28].copy_from_slice(&due.unwrap_or(0).to_le_bytes());
    }
    if version == 9 {
        for (k, v) in [
            ("Version", 9),
            ("Port", 301),
            ("Home", 301),
            ("Map", 19),
            ("Cell", 328),
            ("Destination", 0),
            ("ArriveAt", 0),
        ] {
            book["Air2557"][k] = json!(v);
        }
        put(&mut panel, 4, 1);
        put(&mut panel, 8, 301);
        put(&mut panel, 12, 301);
        point(&mut panel, 4, 3, 328);
        panel[0x20..0x28].fill(0);
    }
    Ok((doc, panel))
}
pub(super) fn expected_auto_route(
    role: &CharacterRecord,
    saved: &JourneyDocument,
    now: i64,
    request: &[u8],
) -> Result<Option<ExpectedNavigation>, StoreError> {
    let Some((day, market, sites)) = inputs(role, saved, now)? else {
        return Ok(None);
    };
    let (prior, next, action, opcode, values): (u8, u8, i32, u16, &[i32]) =
        if exact_request(request, &GATE) {
            (3, 4, 21, 2075, &[])
        } else if exact_request(request, &CROSS) {
            (4, 5, 14, 2074, &[])
        } else if exact_request(request, &NEW_PORT_MOVE) {
            (5, 6, 21, 2075, &[])
        } else if exact_request(request, &NEW_PORT_DOCK) {
            (6, 7, 16, 2072, &[302, 1])
        } else if exact_request(request, &AUTO) {
            (7, 8, 12, 2072, &[])
        } else {
            return Ok(None);
        };
    let (previous, _) = image(&role.account_id, day, market, &sites, prior, None)?;
    if saved.document.as_ref() != Some(&previous) {
        return Ok(None);
    }
    let Some(revision) = saved.revision.checked_add(1) else {
        return Ok(None);
    };
    let due = if next == 8 {
        let Some((due, endurance)) = source_auto_quote(day, now)? else {
            return Ok(None);
        };
        if endurance != 9 {
            return Ok(None);
        }
        Some(due)
    } else {
        None
    };
    let (next_document, panel) = image(&role.account_id, day, market, &sites, next, due)?;
    let section_body = match opcode {
        2075 => section(&panel),
        2074 => [&panel[..0x44], &panel[0x4d0..0x890]].concat(),
        _ => panel.to_vec(),
    };
    Ok(Some(ExpectedNavigation {
        next_document: (revision, next_document),
        section_opcode: opcode,
        section_body,
        ack_body: ack(action, values),
    }))
}
pub(super) struct ExpectedArrival {
    pub(super) next_document: (i64, Value),
    pub(super) panel: Vec<u8>,
}
pub(super) fn expected_due_return(
    role: &CharacterRecord,
    saved: &JourneyDocument,
    now: i64,
) -> Result<Option<ExpectedArrival>, StoreError> {
    let Some((day, market, sites)) = inputs(role, saved, now)? else {
        return Ok(None);
    };
    let Some(due) = saved
        .document
        .as_ref()
        .and_then(|doc| doc.get("Festivals"))
        .and_then(|own| own.get(&role.account_id))
        .and_then(|book| book.get("Air2557"))
        .and_then(|fleet| fleet.get("ArriveAt"))
        .and_then(Value::as_i64)
    else {
        return Ok(None);
    };
    if !source_due_arrival(day, now, due)? {
        return Ok(None);
    }
    let (prior, _) = image(&role.account_id, day, market, &sites, 8, Some(due))?;
    if saved.document.as_ref() != Some(&prior) {
        return Ok(None);
    }
    let Some(revision) = saved.revision.checked_add(1) else {
        return Ok(None);
    };
    let (next, panel) = image(&role.account_id, day, market, &sites, 9, None)?;
    Ok(Some(ExpectedArrival {
        next_document: (revision, next),
        panel: panel.to_vec(),
    }))
}
pub(super) fn retained_returned_body(
    role: &CharacterRecord,
    saved: &JourneyDocument,
    now: i64,
) -> Result<Option<Vec<u8>>, StoreError> {
    let Some((day, market, sites)) = inputs(role, saved, now)? else {
        return Ok(None);
    };
    let (expected, panel) = image(&role.account_id, day, market, &sites, 9, None)?;
    Ok((saved.document.as_ref() == Some(&expected)).then(|| panel.to_vec()))
}

pub(super) fn exact_returned_archive(
    row: &CharacterRecord,
    raw: &Value,
    normalized: &Value,
    now: i64,
    whole: &Value,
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
    let Ok(anchor) = service_day(0) else {
        return false;
    };
    let Some(market) = day.checked_sub(anchor).map(|v| v.rem_euclid(49)) else {
        return false;
    };
    let Some(sites) = Sites::from_fleet(&raw["Air2557"]) else {
        return false;
    };
    image(&row.account_id, day, market, &sites, 9, None)
        .ok()
        .is_some_and(|(expected, _)| {
            &expected == whole
                && expected
                    .get("Festivals")
                    .and_then(|v| v.get(&row.account_id))
                    == Some(raw)
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fixed_auto_route_and_natural_due_comparison_without_runtime() -> Result<(), StoreError> {
        let row = CharacterRecord {
            id: 1,
            account_id: "pure_auto_owner".into(),
            name: "fixture".into(),
            slot: 0,
            level: 1,
            job: 2,
            state_json: json!({"grow_type":1}).to_string(),
            favorite_slot: 0,
            other: Default::default(),
        };
        let now = 1_798_598_400;
        let day = service_day(now)?;
        let sites = Sites {
            boxes: BOXES[..10].try_into().unwrap(),
            treasures: std::array::from_fn(|i| TREASURES[i][0]),
        };
        let mut saved = JourneyDocument {
            revision: 3,
            document: Some(exact_document(
                &row.account_id,
                day,
                &sites,
                NavigationStage::Departed3,
            )?),
        };
        assert!(
            super::super::expected_navigation(
                &row,
                &saved,
                now,
                &AUTO
                    .into_iter()
                    .flat_map(i32::to_le_bytes)
                    .collect::<Vec<_>>()
            )?
            .is_none()
        );
        let gate = GATE
            .into_iter()
            .flat_map(i32::to_le_bytes)
            .collect::<Vec<_>>();
        let mut foreign = row.clone();
        foreign.account_id = "foreign".into();
        assert!(super::super::expected_navigation(&foreign, &saved, now, &gate)?.is_none());
        assert!(super::super::expected_navigation(&row, &saved, now + 86400, &gate)?.is_none());
        let mut changed = saved.clone();
        changed.document.as_mut().unwrap()["Festivals"][&row.account_id]["Air2557"]["Endurance"] =
            json!(12);
        assert!(super::super::expected_navigation(&row, &changed, now, &gate)?.is_none());
        let mut wrong_gate = gate.clone();
        wrong_gate.push(0);
        assert!(super::super::expected_navigation(&row, &saved, now, &wrong_gate)?.is_none());
        for (i, (req, opcode, version, cell)) in [
            (&GATE[..], 2075u16, 4, 17),
            (&CROSS[..], 2074, 5, 822),
            (&NEW_PORT_MOVE[..], 2075, 6, 793),
            (&NEW_PORT_DOCK[..], 2072, 7, 795),
            (&AUTO[..], 2072, 8, 795),
        ]
        .into_iter()
        .enumerate()
        {
            let raw = req
                .iter()
                .copied()
                .flat_map(i32::to_le_bytes)
                .collect::<Vec<_>>();
            if i == 4 {
                let mut bad = saved.clone();
                bad.document.as_mut().unwrap()["Festivals"][&row.account_id]["Air2557"]["Visited"] =
                    json!([302]);
                assert!(super::super::expected_navigation(&row, &bad, now, &raw)?.is_none());
            }
            let plan = super::super::expected_navigation(&row, &saved, now, &raw)?.unwrap();
            assert_eq!(plan.section_opcode, opcode);
            assert_eq!(plan.next_document.0, 4 + i as i64);
            let mut want_ack = vec![0; 45];
            want_ack[0] = 1;
            want_ack[1..5].copy_from_slice(&2557i32.to_le_bytes());
            want_ack[5..9].copy_from_slice(&req[1].to_le_bytes());
            if version == 7 {
                want_ack[13..17].copy_from_slice(&302i32.to_le_bytes());
                want_ack[17..21].copy_from_slice(&1i32.to_le_bytes());
            }
            assert_eq!(plan.ack_body, want_ack);
            assert_eq!(
                plan.section_body.len(),
                match opcode {
                    2075 => 1092,
                    2074 => 1028,
                    _ => 8505,
                }
            );
            assert_eq!(
                plan.next_document.1["Festivals"][&row.account_id]["Air2557"]["Version"],
                json!(version)
            );
            assert_eq!(
                plan.next_document.1["Festivals"][&row.account_id]["Air2557"]["Cell"],
                json!(cell)
            );
            saved = JourneyDocument {
                revision: plan.next_document.0,
                document: Some(plan.next_document.1),
            };
            assert!(super::super::expected_navigation(&row, &saved, now, &raw)?.is_none());
        }
        let before = saved.document.as_ref().unwrap();
        let own = &before["Festivals"][&row.account_id];
        assert_eq!(own["Air2557"]["ArriveAt"], json!(now + 30));
        assert_eq!(own["Air2557"]["Endurance"], 9);
        assert!(expected_due_return(&row, &saved, now + 29)?.is_none());
        let mut wrong = saved.clone();
        wrong.document.as_mut().unwrap()["Festivals"][&row.account_id]["Air2557"]["Visited"] =
            json!([302]);
        assert!(expected_due_return(&row, &wrong, now + 30)?.is_none());
        let arrival = expected_due_return(&row, &saved, now + 30)?.unwrap();
        let next = &arrival.next_document.1["Festivals"][&row.account_id];
        assert_eq!(next["Air2557"]["Visited"], json!([301, 302]));
        assert_eq!(next["Air2557"]["Port"], 301);
        assert_eq!(next["Air2557"]["Cell"], 328);
        assert_eq!(next["Air2557"]["ArriveAt"], 0);
        assert_eq!(next["Ship"], own["Ship"]);
        let returned = JourneyDocument {
            revision: arrival.next_document.0,
            document: Some(arrival.next_document.1),
        };
        assert_eq!(
            retained_returned_body(&row, &returned, now + 30)?,
            Some(arrival.panel)
        );
        assert!(expected_due_return(&row, &returned, now + 31)?.is_none());
        assert!(retained_returned_body(&row, &returned, now + 86400)?.is_none());
        Ok(())
    }
}
