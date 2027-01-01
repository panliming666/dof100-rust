//! A012 original #728 expected-image comparisons only; compiled only in tests.
//! No caller, current-owner proof, profile, transport, SQL, writer or claim authority.
use super::*;
use serde_json::json;

fn expected_first_free_page(
    globals: &Value,
    owner: &str,
    character: u16,
    seconds: i64,
) -> Result<Option<ViewPlan>, StoreError> {
    let today = day(seconds);
    if owner.is_empty() || character == 0 || seconds < 0 || today <= 0 {
        return Ok(None);
    }
    let Some(book) = globals.get("BattlePass").and_then(Value::as_object) else {
        return Ok(None);
    };
    let mut state = State {
        account_id: Some(owner.to_owned()),
        ..State::default()
    };
    if !refresh(&mut state, today)? {
        return Err(StoreError::InvalidRecord);
    }
    let rows = row_refs(&state.daily)?
        .into_iter()
        .chain(row_refs(&state.weekly)?)
        .chain(row_refs(&state.seasonal)?)
        .collect::<Vec<_>>();
    if rows.len() != 44
        || rows
            .iter()
            .any(|r| r.id == 23 || r.count != 0 || r.ready || r.claimed)
    {
        return Err(StoreError::InvalidRecord);
    }
    state.revision = 1;
    let first = serde_json::to_value(&state).map_err(|_| StoreError::InvalidRecord)?;
    if !book.is_empty() {
        if book.len() != 1 || book.get(owner) != Some(&first) {
            if book.len() == 1 {
                if let Some(raw) = book.get(owner) {
                    assert!(
                        super::first_free_page::first_free_page(
                            owner,
                            character,
                            seconds,
                            Some(raw)
                        )?
                        .is_none()
                    );
                }
            }
            return Ok(None);
        }
        state.revision = 2;
    }
    let mut next = globals.clone();
    next["BattlePass"]
        .as_object_mut()
        .ok_or(StoreError::InvalidRecord)?
        .insert(
            owner.to_owned(),
            serde_json::to_value(&state).map_err(|_| StoreError::InvalidRecord)?,
        );
    // Unlike RefreshPassView, original town PublishBattlePass always saves,
    // including exactly this retained same-day source fresh C4.
    let expected = ViewPlan {
        globals: next,
        needs_save: true,
        marker: ViewMarker {
            character,
            day: today,
            revision: state.revision,
        },
        first: true,
        state,
    };
    let planned =
        super::first_free_page::first_free_page(owner, character, seconds, book.get(owner))?
            .ok_or(StoreError::InvalidRecord)?;
    assert!(
        planned.prior() == book.get(owner)
            && planned.image() == &expected.globals["BattlePass"][owner]
            && planned.marker() == &expected.marker
    );
    for i in 0..3 {
        let a = planned.packet(i)?;
        let b = expected.packet(i)?;
        assert!(
            (a.class, a.opcode, a.compressed, a.body) == (b.class, b.opcode, b.compressed, b.body)
        );
    }
    let a = planned.isolated_source_hints()?;
    let b = expected.hint_packets(false)?;
    assert!(
        a.len() == b.len()
            && a.iter().zip(&b).all(
                |(x, y)| (x.class, x.opcode, x.compressed, x.body.as_slice())
                    == (y.class, y.opcode, y.compressed, y.body.as_slice())
            )
    );
    Ok(Some(expected))
}

const FIRST_DAYS: [[u16; 6]; 7] = [
    [1, 2, 3, 4, 8, 16],
    [1, 2, 3, 5, 9, 17],
    [1, 2, 3, 6, 10, 18],
    [1, 2, 3, 7, 11, 19],
    [1, 2, 3, 5, 12, 20],
    [1, 2, 3, 6, 13, 21],
    [1, 2, 3, 5, 14, 11],
];
const FIRST_WEEK: [u16; 6] = [85, 32, 33, 35, 28, 78];
const SEASON: [u16; 32] = [
    86, 87, 49, 50, 79, 80, 47, 48, 76, 77, 51, 52, 53, 54, 55, 56, 57, 58, 83, 84, 61, 62, 67, 68,
    81, 82, 88, 71, 72, 73, 89, 74,
];
fn expected_rows(day: i64) -> Vec<u16> {
    FIRST_DAYS[(day % 7) as usize]
        .into_iter()
        .chain(FIRST_WEEK)
        .chain(SEASON)
        .collect()
}
fn exact_packets(page: &ViewPlan, today: i64) -> Result<(), StoreError> {
    let mut info = vec![0; 21];
    info[4..8].copy_from_slice(&1u32.to_le_bytes());
    let mut rows = vec![0; 529];
    for (i, id) in expected_rows(today).into_iter().enumerate() {
        rows[12 * i..12 * i + 2].copy_from_slice(&id.to_le_bytes());
    }
    for (i, (opcode, body)) in [(1850, info), (1851, rows), (1852, vec![0; 28])]
        .into_iter()
        .enumerate()
    {
        let packet = page.packet(i)?;
        assert!((packet.class, packet.opcode, packet.compressed) == (0, opcode, false));
        assert!(packet.body == body);
    }
    Ok(())
}
fn exact_isolated_profile() {
    use super::first_page_profile::Kind;
    use crate::{
        activity_control::{ActivityEntry, ActivitySnapshot},
        journey_schedule::JourneySchedule,
        live_activity_schedule::LiveActivityView,
    };
    // Pure fixture configuration only: no real activity file or owner.
    let mut raw = ActivitySnapshot::initial();
    for event in &mut raw.events {
        event.enabled = false;
    }
    if !raw.events.iter().any(|e| e.id == 2403) {
        raw.events.push(ActivityEntry {
            id: 2403,
            name: "disabled fixture".into(),
            enabled: false,
            start_utc: None,
            end_utc: None,
        });
    }
    let live = |raw: &ActivitySnapshot| LiveActivityView {
        schedule: JourneySchedule::from_shared_json(&serde_json::to_string(raw).unwrap()).unwrap(),
        generation: 1,
        rejected: false,
    };
    let closed_view = live(&raw);
    assert_eq!(
        Kind::from_exact_profile(&raw, &closed_view, &closed_view),
        Some(Kind::Closed)
    );
    let mut closed = [0u8; 63];
    closed[0] = 4;
    closed[2..5].copy_from_slice(&[158, 1, 1]);
    closed[17..20].copy_from_slice(&[206, 1, 1]);
    closed[32..35].copy_from_slice(&[226, 1, 1]);
    closed[47..50].copy_from_slice(&[145, 9, 1]);
    assert!(Kind::Closed.matches_decoded_visibility(&closed));
    assert!(!Kind::FirstPage.matches_decoded_visibility(&closed));

    raw.master_enabled = true;
    raw.events
        .iter_mut()
        .find(|e| e.id == 2520)
        .unwrap()
        .enabled = true;
    raw.revision += 1;
    let active_view = live(&raw);
    assert_eq!(
        Kind::from_exact_profile(&raw, &active_view, &active_view),
        Some(Kind::FirstPage)
    );
    let mut active = [0u8; 128];
    active[..62].copy_from_slice(&closed[..62]);
    active[0] = 5;
    active[62..65].copy_from_slice(&[216, 9, 1]);
    active[77..84].copy_from_slice(&[1, 216, 9, 255, 255, 255, 127]);
    assert!(Kind::FirstPage.matches_decoded_visibility(&active));
    assert!(!Kind::Closed.matches_decoded_visibility(&active));
    assert!(!Kind::FirstPage.matches_decoded_visibility(&active[..127]));

    let mut changed = active_view.clone();
    changed.generation += 1;
    assert!(Kind::from_exact_profile(&raw, &active_view, &changed).is_none());
    raw.events
        .iter_mut()
        .find(|e| e.id == 2403)
        .unwrap()
        .enabled = true;
    let mixed = live(&raw);
    assert!(Kind::from_exact_profile(&raw, &mixed, &mixed).is_none());
}

#[test]
fn source_first_and_fresh_page_each_increment_same_day_revision() -> Result<(), StoreError> {
    // Check the exact detached store signature, never call it in this test.
    let _: fn(
        &crate::store::NativeMysqlStore,
        &crate::store::NativeAccountSnapshot,
        &str,
        u16,
    ) -> Result<
        crate::store::battlepass_first_page_evidence::FirstPageEvidence,
        StoreError,
    > = crate::store::NativeMysqlStore::first_page_evidence;
    exact_isolated_profile();
    // Mathematical day coverage, never passed into any runtime or real timer.
    for offset in 0..7 {
        let today = 20_000 + offset;
        let seconds = today * 86400;
        let initial = json!({"BattlePass":{},"AccountCera":{},"Other":{"preserved":true}});
        let first = expected_first_free_page(&initial, "synthetic", 1, seconds)?.unwrap();
        assert!(
            first.needs_save
                && first.first
                && first.marker.day == today
                && first.marker.revision == 1
        );
        let mut expected = initial.clone();
        let state = &first.globals["BattlePass"]["synthetic"];
        let rows = |ids: &[u16]| {
            ids.iter()
                .map(|id| json!({"Id":id,"Count":0,"Ready":false,"Claimed":false}))
                .collect::<Vec<_>>()
        };
        let ids = expected_rows(today);
        expected["BattlePass"]["synthetic"] = json!({"AccountId":"synthetic","Revision":1,
            "Level":1,"Experience":0,"Premium":false,"LuxuryPurchased":false,"Claimed":STANDARD.encode([0;28]),
            "WeeklyAnchor":week(today),"AnchorDay":week(today),"Day":today,"Week":week(today),"LastLoginDay":today,
            "LastClearCharacter":0,"LastClearEntry":0,"ReservedRaid":{},
            "Daily":rows(&ids[..6]),"Weekly":rows(&ids[6..12]),"Seasonal":rows(&ids[12..])});
        assert!(first.globals == expected && state["AccountId"] == "synthetic");
        exact_packets(&first, today)?;
        let refresh_only = super::view(&first.globals, "synthetic", 1, None, seconds)?
            .ok_or(StoreError::InvalidRecord)?;
        assert!(!refresh_only.needs_save && refresh_only.marker.revision == 1);
        assert_eq!(refresh_only.globals, first.globals);
        assert!(
            super::view(&first.globals, "synthetic", 1, Some(&first.marker), seconds)?.is_none()
        );
        let fresh = expected_first_free_page(&first.globals, "synthetic", 1, seconds)?.unwrap();
        expected["BattlePass"]["synthetic"]["Revision"] = json!(2);
        assert!(
            fresh.needs_save
                && fresh.first
                && fresh.marker.revision == 2
                && fresh.globals == expected
        );
        exact_packets(&fresh, today)?;
        assert!(expected_first_free_page(&fresh.globals, "synthetic", 1, seconds)?.is_none());
    }
    Ok(())
}
#[test]
fn expected_page_rejects_unobserved_owner_state_day_or_paid_image() -> Result<(), StoreError> {
    let seconds = 20_000 * 86400;
    let initial = json!({"BattlePass":{}});
    let first = expected_first_free_page(&initial, "synthetic", 1, seconds)?.unwrap();
    assert!(expected_first_free_page(&first.globals, "foreign", 1, seconds)?.is_none());
    assert!(expected_first_free_page(&first.globals, "synthetic", 0, seconds)?.is_none());
    assert!(expected_first_free_page(&first.globals, "synthetic", 1, seconds + 86400)?.is_none());
    for (field, value) in [
        ("Premium", json!(true)),
        ("Revision", json!(9)),
        ("Experience", json!(1)),
        ("Claimed", json!("abc")),
    ] {
        let mut wrong = first.globals.clone();
        wrong["BattlePass"]["synthetic"][field] = value;
        assert!(expected_first_free_page(&wrong, "synthetic", 1, seconds)?.is_none());
    }
    let mut wrong = first.globals.clone();
    wrong["BattlePass"]["synthetic"]["Daily"][0]["Count"] = json!(1);
    assert!(expected_first_free_page(&wrong, "synthetic", 1, seconds)?.is_none());
    assert!(expected_first_free_page(&json!({}), "synthetic", 1, seconds)?.is_none());
    Ok(())
}

#[test]
fn source_legacy_monday_anchor_same_day_preserves_existing_reward_receipts()
-> Result<(), StoreError> {
    // Detached arithmetic over a synthetic old-format ledger; no owner,
    // real time, persistence, claim or actual migration is involved.
    let cat = catalog()?;
    let today = 20_001;
    let mut observed = State {
        weekly_anchor: -1,
        anchor_day: 19_989,
        week: 19_996,
        day: today,
        last_login_day: today,
        daily: Some(new_rows(&cat.daily[0])),
        weekly: Some(new_rows(&cat.weekly[1])),
        seasonal: Some(new_rows(&cat.seasonal)),
        ..State::default()
    };
    // Existing synthetic receipt and claimed weekly row are observable data,
    // not a path to issue either one.
    observed.claimed.as_mut().unwrap()[0] = 1;
    observed.weekly.as_mut().unwrap()[0]
        .as_mut()
        .unwrap()
        .claimed = true;
    let source_before = serde_json::to_value(&observed).unwrap();
    let mut expected = source_before.clone();
    // Source: rounds=(19996-19989)/7=1; current saved day falls in
    // Thursday week 19999. The source preserves that rotation's rows.
    expected["Week"] = json!(19_999);
    expected["WeeklyAnchor"] = json!(19_992);
    let mut comparison = observed.clone();
    assert!(refresh(&mut comparison, today)?);
    assert_eq!(serde_json::to_value(&comparison).unwrap(), expected);
    assert_eq!(serde_json::to_value(&observed).unwrap(), source_before);

    // A second mathematical comparison on the same day changes nothing.
    assert!(!refresh(&mut comparison, today)?);
    assert_eq!(serde_json::to_value(&comparison).unwrap(), expected);
    // Original future-day guard preserves the entire recorded state.
    let mut future = observed.clone();
    assert!(!refresh(&mut future, today - 1)?);
    assert_eq!(serde_json::to_value(&future).unwrap(), source_before);
    Ok(())
}

#[test]
fn source_first_hints_observed_text_matrix() -> Result<(), StoreError> {
    // Value-only first-page fixtures; no runtime or task state operation.
    let page = |day_remainder: i64| -> Result<ViewPlan, StoreError> {
        expected_first_free_page(
            &json!({"BattlePass":{}}),
            "synthetic",
            1,
            (20_006 - 20_006 % 7 + day_remainder) * 86_400,
        )?
        .ok_or(StoreError::InvalidRecord)
    };
    let mut first = page(6)?;
    let contribution =
        "探险记 · 公会贡献度 70/150，单人通关推荐地下城每次计 10 点，不需要加入公会。";
    let week = "每周任务可选其他项目。";
    let season = "相关赛季任务需等该活动开启后通关。";
    let neo = "探险记 · 魂·异界尚未开启。";
    first
        .state
        .daily
        .as_mut()
        .unwrap()
        .iter_mut()
        .flatten()
        .find(|r| r.id == 14)
        .unwrap()
        .count = 70;
    let before = serde_json::to_value(&first.state).unwrap();
    assert_eq!(
        first.first_hints(false)?,
        vec![contribution.to_owned(), format!("{neo}{week}{season}")]
    );
    assert_eq!(first.first_hints(true)?, vec![contribution.to_owned()]);
    assert_eq!(serde_json::to_value(&first.state).unwrap(), before);

    // At the source weekly claim cap, the seasonal advice remains.
    assert_eq!(catalog()?.weekly_claim_limit, 3);
    for row in first
        .state
        .weekly
        .as_mut()
        .unwrap()
        .iter_mut()
        .flatten()
        .filter(|r| r.id != 85)
        .take(3)
    {
        row.claimed = true;
    }
    assert_eq!(
        first.first_hints(false)?,
        vec![contribution.to_owned(), format!("{neo}{season}")]
    );

    // Both seasonal rows are no longer pending under the source predicate.
    for row in first.state.seasonal.as_mut().unwrap().iter_mut().flatten() {
        if row.id == 86 {
            row.ready = true;
        } else if row.id == 87 {
            row.claimed = true;
        }
    }
    assert_eq!(first.first_hints(false)?, vec![contribution.to_owned()]);
    for row in first.state.weekly.as_mut().unwrap().iter_mut().flatten() {
        row.claimed = false;
    }
    assert_eq!(
        first.first_hints(false)?,
        vec![contribution.to_owned(), format!("{neo}{week}")]
    );
    first
        .state
        .weekly
        .as_mut()
        .unwrap()
        .iter_mut()
        .flatten()
        .find(|r| r.id == 85)
        .unwrap()
        .ready = true;
    first
        .state
        .daily
        .as_mut()
        .unwrap()
        .iter_mut()
        .flatten()
        .find(|r| r.id == 14)
        .unwrap()
        .claimed = true;
    assert!(first.first_hints(false)?.is_empty());

    let mut hall = page(3)?;
    let hall_text = "探险记 · 进入公会大厅也可单人完成。解锁赫顿玛尔后，从城镇走进月光酒馆即可。";
    assert_eq!(
        hall.first_hints(false)?,
        vec![hall_text.to_owned(), format!("{neo}{week}{season}")]
    );
    hall.state
        .daily
        .as_mut()
        .unwrap()
        .iter_mut()
        .flatten()
        .find(|r| r.id == 19)
        .unwrap()
        .ready = true;
    assert_eq!(
        hall.first_hints(false)?,
        vec![format!("{neo}{week}{season}")]
    );
    hall.first = false;
    assert!(hall.first_hints(false)?.is_empty());
    Ok(())
}
