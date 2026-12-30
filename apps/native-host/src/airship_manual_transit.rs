//! Detached A114 exact source same-day manual in-transit readback.
//! Source #663 actual first departure, actual clean C3 and fresh C1/C4
//! retained exactly the old Port0 source spawn, no new movement or write.
//! Future child of the existing exact first navigation core; no module
//! declaration, route, marker, writer, automatic arrival or authority.
use super::*;

pub(crate) fn retained_manual_transit_body(
    role: &CharacterRecord,
    saved: &JourneyDocument,
    now: i64,
) -> Result<Option<Vec<u8>>, StoreError> {
    let Some((day, market, sites)) = inputs(role, saved, now)? else {
        return Ok(None);
    };
    let expected = exact_document(&role.account_id, day, &sites, NavigationStage::Departed3)?;
    Ok((saved.document.as_ref() == Some(&expected))
        .then(|| stage_panel(market, &sites, NavigationStage::Departed3).to_vec()))
}

/// Exactly the selected owner's canonical source manual departed3 image.
/// This only predicts a support-clone admission check; the original raw
/// record is never changed or accepted as proof of a following action.
pub(crate) fn exact_manual_transit_archive(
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
    exact_document(&row.account_id, day, &sites, NavigationStage::Departed3)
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
            account_id: "pure_fixture_transit".to_owned(),
            slot: 0,
            name: "pure".to_owned(),
            level: 1,
            job: 2,
            state_json: json!({"grow_type":1}).to_string(),
            favorite_slot: 0,
            other: Default::default(),
        }
    }
    fn sites() -> Sites {
        Sites {
            boxes: BOXES[..10].try_into().unwrap(),
            treasures: std::array::from_fn(|i| TREASURES[i][0]),
        }
    }
    fn doc(row: &CharacterRecord, stage: NavigationStage) -> JourneyDocument {
        JourneyDocument {
            revision: 3,
            document: Some(
                exact_document(&row.account_id, service_day(NOW).unwrap(), &sites(), stage)
                    .unwrap(),
            ),
        }
    }
    #[test]
    fn exact_source_manual_transit_readonly_and_archive() {
        let row = role();
        let saved = doc(&row, NavigationStage::Departed3);
        let before = saved.clone();
        let day = service_day(NOW).unwrap();
        let market = (day - service_day(0).unwrap()).rem_euclid(49);
        let expected = stage_panel(market, &sites(), NavigationStage::Departed3);
        let actual = retained_manual_transit_body(&row, &saved, NOW)
            .unwrap()
            .unwrap();
        assert_eq!(actual, expected);
        // Public N2072 keeps the original home/port display 301 at offset8,
        // although the persisted current Fleet.Port is zero at sea.
        let at = |off: usize| i32::from_le_bytes(actual[off..off + 4].try_into().unwrap());
        assert_eq!(
            (at(4), at(8), at(0x18), at(0x1c)),
            (0, 301, SPAWN % 35, SPAWN / 35)
        );
        let raw = &saved.document.as_ref().unwrap()["Festivals"][&row.account_id];
        assert!(exact_manual_transit_archive(&row, raw, raw, NOW));
        assert_eq!(saved, before);
    }
    #[test]
    fn other_stages_day_foreign_or_mixed_transit_unsupported() {
        let row = role();
        let saved = doc(&row, NavigationStage::Departed3);
        let raw = &saved.document.as_ref().unwrap()["Festivals"][&row.account_id];
        assert!(
            retained_manual_transit_body(&row, &saved, NOW + 86400)
                .unwrap()
                .is_none()
        );
        assert!(!exact_manual_transit_archive(&row, raw, raw, NOW + 86400));
        for stage in [
            NavigationStage::Formed2,
            NavigationStage::Moved4,
            NavigationStage::Docked5,
        ] {
            let other = doc(&row, stage);
            let wrong = &other.document.as_ref().unwrap()["Festivals"][&row.account_id];
            assert!(
                retained_manual_transit_body(&row, &other, NOW)
                    .unwrap()
                    .is_none()
            );
            assert!(!exact_manual_transit_archive(&row, wrong, wrong, NOW));
        }
        let mut foreign = row.clone();
        foreign.account_id = "other".to_owned();
        assert!(
            retained_manual_transit_body(&foreign, &saved, NOW)
                .unwrap()
                .is_none()
        );
        let mut changed = saved.clone();
        changed.document.as_mut().unwrap()["Festivals"][&row.account_id]["Air2557"]["Destination"] =
            json!(301);
        let bad = &changed.document.as_ref().unwrap()["Festivals"][&row.account_id];
        assert!(
            retained_manual_transit_body(&row, &changed, NOW)
                .unwrap()
                .is_none()
        );
        assert!(!exact_manual_transit_archive(&row, bad, bad, NOW));
        assert!(!exact_manual_transit_archive(&row, raw, bad, NOW));
    }
}
