//! A139 original task8 first weekly login candidate, with no runtime route.
//! Fixed source fd72 GameServer.FestivalWeek.cs::RecordWeeklyActionAsync
//! and FestivalWeek.Pvf.cs (weekly task8 goal3/points20), actual source
//! #591 run52695782274/job163083119529 (one owned document, same-day
//! selection and relogin dedup). No synthetic login, quest, battle, receipt,
//! asset, reward, claim, mail, or player mutation is constructed here.
use crate::{
    festival::NativeFestivalCatalog,
    journey::{NativeJourneyCatalog, service_day},
    store::{CharacterRecord, JourneyDocument, NativeAccountSnapshot, StoreError},
};
use serde_json::{Value, json};

fn invalid() -> StoreError {
    StoreError::InvalidRecord
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct WeeklyLoginCandidate {
    // Expected versions and immutable images are returned for the eventual
    // authenticated current owner + shared auction-lock/CAS executor.
    // There is intentionally no store commit or publication in this file.
    pub(crate) expected_world: i64,
    pub(crate) expected_document: JourneyDocument,
    pub(crate) owner: String,
    pub(crate) role: u16,
    pub(crate) week: i32,
    pub(crate) day: i32,
    pub(crate) changed_document: Option<Value>,
    pub(crate) body: [u8; 225],
}
fn week_for(day: i32) -> Option<i32> {
    day.checked_sub(3).map(|v| v / 7).filter(|&v| v > 0)
}

/// Exact original N2110 for only task8. Future native live activation
/// may cover only actual source-observed first day and same-day dedup;
/// deterministic later-day unit observations do not certify client parity.
fn body(task8: i32) -> Result<[u8; 225], StoreError> {
    if !(0..=3).contains(&task8) {
        return Err(invalid());
    }
    let mut out = [0u8; 225];
    if task8 == 3 {
        out[..4].copy_from_slice(&20i32.to_le_bytes());
    }
    for id in 1i32..=8 {
        let at = 9 + (id as usize - 1) * 12;
        out[at..at + 4].copy_from_slice(&id.to_le_bytes());
        if id == 8 {
            out[at + 4..at + 8].copy_from_slice(&task8.to_le_bytes());
        }
    }
    Ok(out)
}

fn verify_owner(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    day: i32,
) -> Result<(), StoreError> {
    // Only the actual #591 legitimate ordinary Lv1/job2/grow1 single owner
    // scope. No new role access or other existing account roster writes.
    if snapshot.revision <= 0
        || row.id == 0
        || row.account_id.is_empty()
        || row.account_id != snapshot.account.id
        || snapshot.characters.as_slice() != std::slice::from_ref(row)
        || row.level != 1
        || row.job != 2
        || row.slot != 0
    {
        return Err(invalid());
    }
    let state = row.state()?;
    let state = state.as_object().ok_or_else(invalid)?;
    if state.get("grow_type").and_then(Value::as_u64) != Some(1)
        || [
            "weekly_mission_special_rewards",
            "weekly_mission_miang_wins",
            "weekly_mission_raid_wins",
            "weekly_mission_ruby_week",
            "pending_adventure_weekly_mail",
        ]
        .iter()
        .any(|key| state.contains_key(*key))
    {
        // The original source also reconciles real receipt/battle facts.
        // Those paths remain unsupported rather than being treated as zero.
        return Err(invalid());
    }
    let ordinary = snapshot
        .globals
        .get("AdventureAccounts")
        .and_then(Value::as_object)
        .and_then(|owners| owners.get(&row.account_id))
        .and_then(Value::as_object)
        .ok_or_else(invalid)?;
    // #591 first actual ordinary closed login naturally established this
    // independent source day before the first enabled weekly login.
    if ordinary.get("LoginDay").and_then(Value::as_i64) != Some(i64::from(day))
        || ordinary
            .get("LoginDays")
            .and_then(Value::as_i64)
            .is_none_or(|days| days < 1)
    {
        return Err(invalid());
    }
    Ok(())
}

struct WeeklyObservation {
    document: Value,
    festival: Value,
    default_weekly: Value,
    week: i32,
    day: i32,
    last_login: i32,
    task8: i32,
}
fn observed_book(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    saved: &JourneyDocument,
    now_unix_seconds: i64,
) -> Result<WeeklyObservation, StoreError> {
    if saved.revision < 0 || (saved.revision == 0) != saved.document.is_none() {
        return Err(invalid());
    }
    let day = service_day(now_unix_seconds)?;
    let week = week_for(day).ok_or_else(invalid)?;
    verify_owner(snapshot, row, day)?;
    let journey = NativeJourneyCatalog::pinned()?;
    let default_doc = journey.document(None)?;
    let document = saved
        .document
        .clone()
        .unwrap_or_else(|| default_doc.clone());
    let mut comparison = document.clone();
    let comparison_fields = comparison.as_object_mut().ok_or_else(invalid)?;
    let festivals = comparison_fields
        .insert("Festivals".to_string(), json!({}))
        .ok_or_else(invalid)?;
    // No pending mail or noncanonical/nondefault auction state is silently
    // normalized into a new document by this narrow actual first-owner path.
    if comparison != default_doc {
        return Err(invalid());
    }
    let owners = festivals.as_object().ok_or_else(invalid)?;
    if owners.keys().any(|key| key != &row.account_id) {
        return Err(invalid());
    }

    let catalog = NativeFestivalCatalog::pinned()?;
    let default_festival = catalog.normalize_account(None)?;
    let default_weekly = default_festival.get("Weekly").ok_or_else(invalid)?;
    let festival = owners
        .get(&row.account_id)
        .cloned()
        .unwrap_or_else(|| default_festival.clone());
    let mut unrelated = festival.clone();
    let base_weekly = unrelated
        .as_object_mut()
        .ok_or_else(invalid)?
        .insert("Weekly".to_string(), default_weekly.clone())
        .ok_or_else(invalid)?;
    // Keep every non-weekly field exactly the source default in this
    // single source-generated actor fixture. Do not relax the general
    // NativeFestivalCatalog guard or overwrite unrelated existing facts.
    catalog.require_supported(&unrelated)?;
    if unrelated != default_festival {
        return Err(invalid());
    }

    let (last_login, task8) = if base_weekly == *default_weekly {
        (-1, 0)
    } else {
        let stamp = base_weekly["Week"]
            .as_i64()
            .and_then(|v| i32::try_from(v).ok())
            .ok_or_else(invalid)?;
        let last = base_weekly["LastLogin"]
            .as_i64()
            .and_then(|v| i32::try_from(v).ok())
            .ok_or_else(invalid)?;
        let count = base_weekly["Counts"][7]
            .as_i64()
            .and_then(|v| i32::try_from(v).ok())
            .ok_or_else(invalid)?;
        // No older/future rollover, claim, receipt, or other task lane is
        // implicitly opened. Source same-current-week state is typed exact.
        if stamp != week
            || week_for(last) != Some(week)
            || last > day
            || !(1..=3).contains(&count)
            || count > last - (week * 7 + 3) + 1
        {
            return Err(invalid());
        }
        let mut exact = default_weekly.clone();
        exact["Week"] = json!(week);
        exact["LastLogin"] = json!(last);
        exact["Counts"][7] = json!(count);
        if base_weekly != exact {
            return Err(invalid());
        }
        (last, count)
    };

    Ok(WeeklyObservation {
        document,
        festival,
        default_weekly: default_weekly.clone(),
        week,
        day,
        last_login,
        task8,
    })
}

/// Exact observed current-week owner display. Never uses the uncommitted
/// next login count as the displayed value. A confirmed failed C4 save
/// can display only the re-verified prior actual document; commit-unknown
/// must not call it with a speculative cached image.
pub(crate) fn current_view(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    saved: &JourneyDocument,
    now_unix_seconds: i64,
) -> Result<(i32, [u8; 225]), StoreError> {
    let actual = observed_book(snapshot, row, saved, now_unix_seconds)?;
    // Live narrow slice has original actual first-day and same-day proof.
    // Prior-day or multiple-login books remain unprojected rather than
    // silently being reset or marked as a newly earned task.
    if actual.task8 > 1 || (actual.task8 == 1 && actual.last_login != actual.day) {
        return Err(invalid());
    }
    let bytes = if actual.task8 == 0 {
        crate::weekly_mission_default::default_body(saved.document.as_ref(), &row.account_id)?
    } else {
        body(actual.task8)?
    };
    Ok((actual.week, bytes))
}

/// Pure owned candidate: caller supplies a fresh, selected authoritative
/// physical snapshot and trusted service time. The caller must separately
/// prove the real original C4 TownBurst lifecycle and isolated existing
/// event visibility plus current online endpoint. No flag or user request
/// is accepted here as a substitute for that live proof.
pub(crate) fn plan_login(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    saved: &JourneyDocument,
    now_unix_seconds: i64,
) -> Result<WeeklyLoginCandidate, StoreError> {
    let WeeklyObservation {
        mut document,
        mut festival,
        default_weekly,
        week,
        day,
        last_login,
        task8,
    } = observed_book(snapshot, row, saved, now_unix_seconds)?;
    let changed = last_login < day && task8 < 3;
    let next_count = task8 + i32::from(changed);
    let changed_document = if changed {
        let mut next = default_weekly.clone();
        next["Week"] = json!(week);
        next["LastLogin"] = json!(day);
        next["Counts"][7] = json!(next_count);
        festival["Weekly"] = next;
        document["Festivals"]
            .as_object_mut()
            .ok_or_else(invalid)?
            .insert(row.account_id.clone(), festival);
        Some(document)
    } else {
        None
    };
    Ok(WeeklyLoginCandidate {
        expected_world: snapshot.revision,
        expected_document: saved.clone(),
        owner: row.account_id.clone(),
        role: row.id,
        week,
        day,
        changed_document,
        body: body(next_count)?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::AccountRecord;

    // Deterministic, synthetic pure model fixtures only. Actual fd72 source
    // separate #591 real service time covers first day & same-day repeat.
    // These values are never inserted into an actual runtime/database.
    const NOW: i64 = 1_700_000_000;
    fn fixture(now: i64) -> (NativeAccountSnapshot, CharacterRecord) {
        let day = service_day(now).unwrap();
        let row = CharacterRecord {
            id: 1,
            account_id: "fixture_owner".into(),
            slot: 0,
            name: "fixture".into(),
            level: 1,
            job: 2,
            state_json: json!({"grow_type":1}).to_string(),
            favorite_slot: 0,
            other: Default::default(),
        };
        let account = AccountRecord {
            id: row.account_id.clone(),
            created: 1,
            password_hash: None,
            other: Default::default(),
        };
        (
            NativeAccountSnapshot {
                revision: 1,
                globals: json!({"AdventureAccounts":{"fixture_owner":{"LoginDay":day,"LoginDays":1}}}),
                account,
                characters: vec![row.clone()],
            },
            row,
        )
    }
    fn absent() -> JourneyDocument {
        JourneyDocument {
            revision: 0,
            document: None,
        }
    }
    #[test]
    fn exact_source_first_login_and_same_day_no_write() {
        let (snapshot, row) = fixture(NOW);
        let first = plan_login(&snapshot, &row, &absent(), NOW).unwrap();
        assert_eq!(first.expected_document, absent());
        assert_eq!(first.expected_world, snapshot.revision);
        assert_eq!(first.owner, row.account_id);
        let owned = first.changed_document.as_ref().unwrap();
        let expected = NativeJourneyCatalog::pinned()
            .unwrap()
            .document(None)
            .unwrap();
        let mut actual_without_owner = owned.clone();
        actual_without_owner["Festivals"] = json!({});
        assert_eq!(actual_without_owner, expected);
        let mut expected_weekly = NativeFestivalCatalog::pinned()
            .unwrap()
            .normalize_account(None)
            .unwrap()["Weekly"]
            .clone();
        expected_weekly["Week"] = json!(first.week);
        expected_weekly["LastLogin"] = json!(first.day);
        expected_weekly["Counts"][7] = json!(1);
        assert_eq!(
            owned["Festivals"]["fixture_owner"]["Weekly"],
            expected_weekly
        );
        let mut expected_body = [0u8; 225];
        for (at, id) in [
            (9, 1),
            (21, 2),
            (33, 3),
            (45, 4),
            (57, 5),
            (69, 6),
            (81, 7),
            (93, 8),
        ] {
            expected_body[at] = id;
        }
        expected_body[97] = 1;
        assert_eq!(first.body, expected_body);
        let (week, prior_view) = current_view(&snapshot, &row, &absent(), NOW).unwrap();
        assert_eq!(week, first.week);
        assert_eq!(prior_view[97], 0);
        let durable = JourneyDocument {
            revision: 1,
            document: Some(owned.clone()),
        };
        let duplicate = plan_login(&snapshot, &row, &durable, NOW).unwrap();
        assert!(duplicate.changed_document.is_none());
        assert_eq!(duplicate.expected_document, durable);
        assert_eq!(duplicate.body, first.body);
        assert_eq!(
            current_view(&snapshot, &row, &durable, NOW).unwrap().1,
            first.body
        );
    }

    #[test]
    fn current_week_monotonic_daily_dedup_and_cap_pure_only() {
        let (snapshot, row) = fixture(NOW);
        let first = plan_login(&snapshot, &row, &absent(), NOW).unwrap();
        let start_day = first.week * 7 + 3;
        // Reconstruct a synthetic first day within one source week for the
        // pure transition test only; no runtime clock or persisted fixture.
        let first_unix = NOW - i64::from(first.day - start_day) * 86_400;
        let mut durable = absent();
        for n in 0..4 {
            let time = first_unix + n * 86_400;
            let (snapshot, row) = fixture(time);
            let candidate = plan_login(&snapshot, &row, &durable, time).unwrap();
            assert_eq!(candidate.body[97], (n + 1).min(3) as u8);
            assert_eq!(candidate.body[0], if n >= 2 { 20 } else { 0 });
            if let Some(next) = candidate.changed_document {
                durable = JourneyDocument {
                    revision: durable.revision + 1,
                    document: Some(next),
                };
            } else {
                assert_eq!(n, 3);
            }
            if n == 0 {
                assert!(current_view(&snapshot, &row, &durable, time).is_ok());
            } else {
                assert!(current_view(&snapshot, &row, &durable, time).is_err());
            }
            assert!(
                plan_login(&snapshot, &row, &durable, time)
                    .unwrap()
                    .changed_document
                    .is_none()
            );
        }
        let future = first_unix + 7 * 86_400;
        let (snapshot, row) = fixture(future);
        assert!(plan_login(&snapshot, &row, &durable, future).is_err());
    }

    #[test]
    fn rejects_unsupported_owner_fact_history_and_document_without_mutation() {
        let (snapshot, row) = fixture(NOW);
        let first = plan_login(&snapshot, &row, &absent(), NOW).unwrap();
        let base = first.changed_document.clone().unwrap();
        let mut bad_documents = Vec::new();
        for (field, value) in [
            ("Week", json!(first.week - 1)),
            ("LastLogin", json!(first.day + 1)),
            ("Counts", json!([1, 0, 0, 0, 0, 0, 0, 1])),
            ("Counts", json!([0, 0, 0, 0, 0, 0, 0, 4])),
            ("Claimed", json!({"1":1})),
            ("Receipts", json!({"1":[1,0]})),
            ("MiangReceipts", json!({"1":1})),
            ("RaidReceipts", json!({"1":1})),
            ("LastClear", json!({"1":1})),
            ("Other", json!(0)),
        ] {
            let mut doc = base.clone();
            doc["Festivals"]["fixture_owner"]["Weekly"][field] = value;
            bad_documents.push(doc);
        }
        let mut doc = base.clone();
        doc["Festivals"]["fixture_peer"] = json!({});
        bad_documents.push(doc);
        let mut doc = base.clone();
        doc["Mails"] = json!([{"unsupported":true}]);
        bad_documents.push(doc);
        for doc in bad_documents {
            let saved = JourneyDocument {
                revision: 1,
                document: Some(doc),
            };
            let before = saved.clone();
            assert!(plan_login(&snapshot, &row, &saved, NOW).is_err());
            assert_eq!(saved, before);
        }
        for key in [
            "weekly_mission_special_rewards",
            "weekly_mission_miang_wins",
            "weekly_mission_raid_wins",
            "weekly_mission_ruby_week",
            "pending_adventure_weekly_mail",
        ] {
            let mut changed = row.clone();
            let mut state = changed.state().unwrap();
            state[key] = json!(null);
            changed.state_json = state.to_string();
            let mut other = snapshot.clone();
            other.characters[0] = changed.clone();
            assert!(plan_login(&other, &changed, &absent(), NOW).is_err());
        }
        let mut wrong = snapshot.clone();
        wrong.account.id = "fixture_peer".into();
        assert!(plan_login(&wrong, &row, &absent(), NOW).is_err());
        let mut stale = snapshot.clone();
        stale.globals["AdventureAccounts"]["fixture_owner"]["LoginDay"] = json!(first.day - 1);
        assert!(plan_login(&stale, &row, &absent(), NOW).is_err());
    }

    #[test]
    fn full_week_display_matches_existing_default_and_login_views() {
        use crate::weekly_mission_cycle::{WeeklyBook, display_week};
        const WEEK_START: i32 = 7003;
        const WEEK: i32 = 1000;
        for task8 in 0..=3 {
            let mut book = WeeklyBook::empty(WEEK);
            book.counts[7] = task8;
            if task8 > 0 {
                book.last_login = WEEK_START + task8 - 1;
            }
            let view = display_week(&book, WEEK_START + task8, 1).unwrap();
            let narrow = body(task8).unwrap();
            let read = |at: usize| i32::from_le_bytes(narrow[at..at + 4].try_into().unwrap());
            assert_eq!(view.points, read(0));
            for i in 0..8 {
                assert_eq!(view.counts[i], read(13 + i * 12));
            }
            assert_eq!(
                view.own_claimed,
                std::array::from_fn(|i| narrow[4 + i] != 0)
            );
            assert_eq!(view.bound_roles, [None; 3]);
            if task8 == 0 {
                assert_eq!(
                    narrow,
                    crate::weekly_mission_default::default_body(None, "fixture_owner").unwrap()
                );
            }
        }
    }

    #[test]
    fn special_numeric_normalization_never_relaxes_existing_read_or_plan_guard() {
        use dof100_domain::native_weekly_special_counter_observation::{
            ObservedSpecialCounterField::*, observed_special_counter_pair,
        };
        let (snapshot, row) = fixture(NOW);
        let week = week_for(service_day(NOW).unwrap()).unwrap();
        assert_eq!(
            observed_special_counter_pair(Some(week), Absent),
            Some((0, 0))
        );
        assert!(current_view(&snapshot, &row, &absent(), NOW).is_ok());
        assert_eq!(observed_special_counter_pair(Some(week), Unknown), None);

        // Synthetic observations only. Even source-normalizable zero
        // values remain outside both current narrow reader and planner.
        let cases = [
            (
                Present {
                    week,
                    daily: 0,
                    weekly: 0,
                },
                json!([week, 0, 0]),
                (0, 0),
            ),
            (
                Present {
                    week,
                    daily: 12,
                    weekly: 2,
                },
                json!([week, 12, 2]),
                (12, 2),
            ),
            (
                Present {
                    week,
                    daily: 13,
                    weekly: 3,
                },
                json!([week, 13, 3]),
                (12, 2),
            ),
            (
                Present {
                    week: week - 1,
                    daily: 2,
                    weekly: 1,
                },
                json!([week - 1, 2, 1]),
                (0, 0),
            ),
            (
                Present {
                    week: week + 1,
                    daily: 2,
                    weekly: 1,
                },
                json!([week + 1, 2, 1]),
                (0, 0),
            ),
            (
                Present {
                    week,
                    daily: -1,
                    weekly: 1,
                },
                json!([week, -1, 1]),
                (0, 0),
            ),
            (Malformed, json!([week, 1]), (0, 0)),
            (Malformed, json!([week, "1", 1]), (0, 0)),
            (Malformed, json!(null), (0, 0)),
        ];
        for (observed, raw, expected) in cases {
            assert_eq!(
                observed_special_counter_pair(Some(week), observed),
                Some(expected)
            );
            let mut changed = row.clone();
            let mut state = changed.state().unwrap();
            state["weekly_mission_special_rewards"] = raw;
            changed.state_json = state.to_string();
            let mut physical = snapshot.clone();
            physical.characters[0] = changed.clone();
            let saved = absent();
            let before = saved.clone();
            assert!(current_view(&physical, &changed, &saved, NOW).is_err());
            assert!(plan_login(&physical, &changed, &saved, NOW).is_err());
            assert_eq!(saved, before);
        }
    }
}
