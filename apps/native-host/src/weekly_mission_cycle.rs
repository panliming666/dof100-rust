//! Pure source weekly book transition and display rules, using already
//! observed facts. No I/O, clock mutation, receipt production, eligibility,
//! reward, persistence, or network handling.
use serde_json::Value;
const GOALS: [i32; 8] = [12, 2, 2, 22, 10, 20, 1, 3];
const POINTS: [i32; 8] = [20, 20, 30, 20, 30, 30, 35, 20];
const SPECIFIC: [u32; 7] = [
    100000214, 100000212, 100000215, 100000199, 100000209, 100000210, 100000211,
];

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct WeeklyBook {
    pub(crate) week: i32,
    pub(crate) last_login: i32,
    pub(crate) counts: [i32; 8],
    pub(crate) claimed: Vec<(i32, u32)>,
    pub(crate) claim_names: Vec<(i32, String)>,
    pub(crate) receipts: Vec<(i32, [i32; 2])>,
    pub(crate) miang_receipts: Vec<(i32, i32)>,
    pub(crate) raid_receipts: Vec<(i32, i32)>,
    pub(crate) last_clear: Vec<(i32, i64)>,
}
impl WeeklyBook {
    pub(crate) fn empty(week: i32) -> Self {
        Self {
            week,
            last_login: -1,
            counts: [0; 8],
            claimed: vec![],
            claim_names: vec![],
            receipts: vec![],
            miang_receipts: vec![],
            raid_receipts: vec![],
            last_clear: vec![],
        }
    }
}
fn get<T: Copy>(rows: &[(i32, T)], key: i32) -> Option<T> {
    rows.iter()
        .find(|(id, _)| *id == key)
        .map(|(_, value)| *value)
}
fn put<T>(rows: &mut Vec<(i32, T)>, key: i32, value: T) {
    if let Some((_, old)) = rows.iter_mut().find(|(id, _)| *id == key) {
        *old = value;
    } else {
        rows.push((key, value));
    }
}
fn unique<T>(rows: &[(i32, T)]) -> bool {
    rows.iter()
        .enumerate()
        .all(|(i, (id, _))| *id > 0 && !rows[..i].iter().any(|(prior, _)| prior == id))
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct UnsupportedBook;
fn week_for(day: i32) -> Result<i32, UnsupportedBook> {
    day.checked_sub(3)
        .map(|d| d / 7)
        .filter(|w| *w > 0)
        .ok_or(UnsupportedBook)
}
fn validate_book(book: &WeeklyBook) -> Result<(), UnsupportedBook> {
    if book.week < -1
        || book.counts.iter().any(|v| *v < 0)
        || !unique(&book.claimed)
        || !unique(&book.claim_names)
        || !unique(&book.receipts)
        || !unique(&book.miang_receipts)
        || !unique(&book.raid_receipts)
        || !unique(&book.last_clear)
        || book.receipts.iter().any(|(_, v)| v.iter().any(|n| *n < 0))
        || book.last_clear.iter().any(|(_, entry)| *entry <= 0)
    {
        return Err(UnsupportedBook);
    }
    Ok(())
}
// Fixed source goals and points used by the held weekly claim math. No claim.
fn earned_points(counts: [i32; 8]) -> Option<i32> {
    if counts.iter().any(|n| *n < 0) {
        return None;
    }
    let points = counts
        .iter()
        .zip(GOALS)
        .zip(POINTS)
        .filter(|((count, goal), _)| **count >= *goal)
        .map(|(_, points)| points)
        .sum::<i32>();
    Some(points.min(100))
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct ReceiptTotals {
    pub(crate) daily: i32,
    pub(crate) weekly: i32,
    pub(crate) miang: i32,
    pub(crate) raid: i32,
    pub(crate) raid_entry: i64,
    pub(crate) ruby: bool,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SourceAction {
    Login,
    Receipt,
    Clear {
        entry: i64,
        settlement_published: bool,
        forest: bool,
        dungeon: u32,
        recommended_booked: bool,
        proper: bool,
        raid: bool,
        raid_progress_saved: bool,
    },
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct LivePlan {
    pub(crate) next: Option<WeeklyBook>,
    pub(crate) publish: bool,
}
fn add_cap(value: &mut i32, delta: i32, goal: i32) {
    *value = ((*value as i64) + (delta as i64)).min(i64::from(goal)) as i32;
}
pub(crate) fn plan_live(
    old: &WeeklyBook,
    day: i32,
    role: i32,
    action: SourceAction,
    totals: ReceiptTotals,
) -> Result<LivePlan, UnsupportedBook> {
    validate_book(old)?;
    let week = week_for(day)?;
    if role <= 0
        || !(0..=GOALS[0]).contains(&totals.daily)
        || !(0..=GOALS[1]).contains(&totals.weekly)
        || !(0..=GOALS[5]).contains(&totals.miang)
        || !(0..=GOALS[2]).contains(&totals.raid)
        || totals.raid_entry < 0
    {
        return Err(UnsupportedBook);
    }
    let clear = match action {
        SourceAction::Clear {
            entry,
            settlement_published: true,
            forest: false,
            ..
        } if entry > 0 => Some(entry),
        SourceAction::Clear { .. } => {
            return Ok(LivePlan {
                next: None,
                publish: false,
            });
        }
        _ => None,
    };
    if old.week > week {
        return Ok(LivePlan {
            next: None,
            publish: false,
        });
    }
    let mut book = if old.week == week {
        old.clone()
    } else {
        WeeklyBook::empty(week)
    };
    let mut changed = false;
    let known = get(&book.receipts, role).unwrap_or([0, 0]);
    if totals.daily > known[0] || totals.weekly > known[1] {
        add_cap(
            &mut book.counts[0],
            (totals.daily - known[0]).max(0),
            GOALS[0],
        );
        add_cap(
            &mut book.counts[1],
            (totals.weekly - known[1]).max(0),
            GOALS[1],
        );
        put(
            &mut book.receipts,
            role,
            [totals.daily.max(known[0]), totals.weekly.max(known[1])],
        );
        changed = true;
    }
    let seen = get(&book.miang_receipts, role).unwrap_or(0);
    if seen >= 0 && totals.miang > seen {
        add_cap(&mut book.counts[5], totals.miang - seen, GOALS[5]);
        put(&mut book.miang_receipts, role, totals.miang);
        changed = true;
    }
    let seen = get(&book.raid_receipts, role).unwrap_or(0);
    if seen >= 0 && totals.raid > seen {
        add_cap(&mut book.counts[2], totals.raid - seen, GOALS[2]);
        put(&mut book.raid_receipts, role, totals.raid);
        changed = true;
    }
    if totals.ruby && book.counts[6] < GOALS[6] {
        book.counts[6] = 1;
        changed = true;
    }
    let new_login = action == SourceAction::Login && book.last_login < day;
    let new_clear = clear.is_some_and(|entry| get(&book.last_clear, role).unwrap_or(0) < entry);
    if let SourceAction::Clear {
        entry,
        dungeon,
        recommended_booked,
        proper,
        raid,
        raid_progress_saved,
        ..
    } = action
    {
        for (i, eligible) in [
            (
                2,
                new_clear && raid && totals.raid_entry != entry && !raid_progress_saved,
            ),
            (3, new_clear && proper && !recommended_booked),
            (
                4,
                new_clear && !recommended_booked && SPECIFIC.contains(&dungeon),
            ),
        ] {
            if eligible && book.counts[i] < GOALS[i] {
                book.counts[i] += 1;
                changed = true;
            }
        }
    }
    if new_login && book.counts[7] < GOALS[7] {
        book.counts[7] += 1;
        changed = true;
    }
    if changed {
        if new_login {
            book.last_login = day;
        }
        if new_clear {
            put(&mut book.last_clear, role, clear.ok_or(UnsupportedBook)?);
        }
        Ok(LivePlan {
            next: Some(book),
            publish: true,
        })
    } else {
        Ok(LivePlan {
            next: None,
            publish: action == SourceAction::Login,
        })
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct WeeklyOnlyWin {
    pub(crate) sequence: i64,
    pub(crate) character: i32,
    pub(crate) entry: i64,
    pub(crate) dungeon: u32,
    pub(crate) day: i32,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct PendingPlan {
    pub(crate) next: WeeklyBook,
    pub(crate) through: i64,
    pub(crate) stopped_on_invalid: bool,
    pub(crate) changed: bool,
}
pub(crate) fn plan_pending(
    old: &WeeklyBook,
    through: i64,
    day: i32,
    pending: &[WeeklyOnlyWin],
) -> Result<PendingPlan, UnsupportedBook> {
    validate_book(old)?;
    let week = week_for(day)?;
    if through < 0 {
        return Err(UnsupportedBook);
    }
    let mut book = old.clone();
    let mut cursor = through;
    let mut stopped = false;
    for win in pending {
        if win.sequence <= cursor {
            continue;
        }
        if win.day <= 0 || win.day > day || win.character <= 0 || win.entry <= 0 {
            stopped = true;
            break;
        }
        if (win.day - 3) / 7 == week && book.week <= week {
            let mut current = if book.week == week {
                book.clone()
            } else {
                WeeklyBook::empty(week)
            };
            if get(&current.last_clear, win.character).unwrap_or(0) < win.entry {
                for (index, eligible) in [(3, true), (4, SPECIFIC.contains(&win.dungeon))] {
                    if eligible && current.counts[index] < GOALS[index] {
                        current.counts[index] += 1;
                    }
                }
                put(&mut current.last_clear, win.character, win.entry);
                book = current;
            }
        }
        cursor = win.sequence;
    }
    Ok(PendingPlan {
        changed: book != *old || cursor != through,
        next: book,
        through: cursor,
        stopped_on_invalid: stopped,
    })
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct WeeklyDisplay {
    pub(crate) counts: [i32; 8],
    pub(crate) points: i32,
    pub(crate) own_claimed: [bool; 5],
    pub(crate) bound_roles: [Option<i32>; 3],
}
pub(crate) fn display_week(
    saved: &WeeklyBook,
    day: i32,
    selected_role: i32,
) -> Result<WeeklyDisplay, UnsupportedBook> {
    validate_book(saved)?;
    let week = week_for(day)?;
    if selected_role <= 0
        || saved.week > week
        || saved.claimed.iter().any(|(_, mask)| *mask & !31u32 != 0)
        || saved.claimed.iter().filter(|(_, mask)| *mask != 0).count() > 3
    {
        return Err(UnsupportedBook);
    }
    if saved.week < week {
        return Ok(WeeklyDisplay {
            counts: [0; 8],
            points: 0,
            own_claimed: [false; 5],
            bound_roles: [None; 3],
        });
    }
    let counts = std::array::from_fn(|i| saved.counts[i].min(GOALS[i]));
    let points = earned_points(counts).ok_or(UnsupportedBook)?;
    let mask = get(&saved.claimed, selected_role).unwrap_or(0);
    let own_claimed = std::array::from_fn(|i| mask & (1u32 << i) != 0);
    let mut claimed = saved.claimed.iter().filter(|(_, mask)| *mask != 0);
    let bound_roles = std::array::from_fn(|_| claimed.next().map(|(role, _)| *role));
    Ok(WeeklyDisplay {
        counts,
        points,
        own_claimed,
        bound_roles,
    })
}
/// The input is already normalized complete source JSON. No raw account
/// parsing, missing-field defaults, partial writes, or migration.
pub(crate) fn read_complete_weekly_book(value: &Value) -> Result<WeeklyBook, UnsupportedBook> {
    fn signed(value: &Value) -> Option<i32> {
        i32::try_from(value.as_i64()?).ok()
    }
    fn dict<T>(value: &Value, mut read: impl FnMut(&Value) -> Option<T>) -> Option<Vec<(i32, T)>> {
        value
            .as_object()?
            .iter()
            .map(|(key, value)| {
                let role = key.parse::<i32>().ok()?;
                if role <= 0 || role.to_string().as_str() != key.as_str() {
                    return None;
                }
                Some((role, read(value)?))
            })
            .collect()
    }
    fn array<const N: usize>(value: &Value) -> Option<[i32; N]> {
        value
            .as_array()?
            .iter()
            .map(signed)
            .collect::<Option<Vec<_>>>()?
            .try_into()
            .ok()
    }
    fn read(value: &Value) -> Option<WeeklyBook> {
        let fields = value.as_object()?;
        if fields.len() != 9 {
            return None;
        }
        Some(WeeklyBook {
            week: signed(fields.get("Week")?)?,
            last_login: signed(fields.get("LastLogin")?)?,
            counts: array(fields.get("Counts")?)?,
            claimed: dict(fields.get("Claimed")?, |v| u32::try_from(v.as_u64()?).ok())?,
            claim_names: dict(fields.get("ClaimNames")?, |v| Some(v.as_str()?.to_owned()))?,
            receipts: dict(fields.get("Receipts")?, array::<2>)?,
            miang_receipts: dict(fields.get("MiangReceipts")?, signed)?,
            raid_receipts: dict(fields.get("RaidReceipts")?, signed)?,
            last_clear: dict(fields.get("LastClear")?, Value::as_i64)?,
        })
    }
    let book = read(value).ok_or(UnsupportedBook)?;
    validate_book(&book)?;
    if book.last_login < -1
        || book.miang_receipts.iter().any(|(_, count)| *count < 0)
        || book.raid_receipts.iter().any(|(_, count)| *count < 0)
        || book.claimed.iter().any(|(_, mask)| *mask & !31u32 != 0)
        || book.claimed.iter().filter(|(_, mask)| *mask != 0).count() > 3
    {
        return Err(UnsupportedBook);
    }
    Ok(book)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    const WEEK_START: i32 = 7003; // synthetic Thursday-source service-day ordinal
    const WK: i32 = 1000;
    fn login(book: &WeeklyBook, day: i32, role: i32) -> LivePlan {
        plan_live(
            book,
            day,
            role,
            SourceAction::Login,
            ReceiptTotals::default(),
        )
        .unwrap()
    }
    fn clear(entry: i64, booked: bool) -> SourceAction {
        SourceAction::Clear {
            entry,
            settlement_published: true,
            forest: false,
            dungeon: 10,
            recommended_booked: booked,
            proper: true,
            raid: false,
            raid_progress_saved: false,
        }
    }
    fn win(seq: i64, role: i32, entry: i64, day: i32) -> WeeklyOnlyWin {
        WeeklyOnlyWin {
            sequence: seq,
            character: role,
            entry,
            dungeon: 10,
            day,
        }
    }
    #[test]
    fn daily_login_is_account_wide_and_cap_does_not_stamp_without_change() {
        let first = login(&WeeklyBook::empty(-1), WEEK_START, 1).next.unwrap();
        assert_eq!(first.counts[7], 1);
        assert_eq!(first.last_login, WEEK_START);
        assert_eq!(
            login(&first, WEEK_START, 2),
            LivePlan {
                next: None,
                publish: true
            }
        );
        let second = login(&first, WEEK_START + 1, 2).next.unwrap();
        let third = login(&second, WEEK_START + 2, 1).next.unwrap();
        assert_eq!(third.counts[7], 3);
        assert_eq!(
            login(&third, WEEK_START + 3, 1),
            LivePlan {
                next: None,
                publish: true
            }
        );
        let changed = plan_live(
            &third,
            WEEK_START + 3,
            1,
            SourceAction::Login,
            ReceiptTotals {
                daily: 1,
                ..Default::default()
            },
        )
        .unwrap()
        .next
        .unwrap();
        assert_eq!(
            (changed.counts[7], changed.last_login, changed.counts[0]),
            (3, WEEK_START + 3, 1)
        );
    }
    #[test]
    fn natural_next_week_resets_only_book_when_real_fact_changes() {
        let mut old = WeeklyBook::empty(WK);
        old.counts[7] = 3;
        old.last_login = WEEK_START + 2;
        old.claimed = vec![(2, 1), (1, 2)];
        old.claim_names = vec![(2, "b".into()), (1, "a".into())];
        old.receipts = vec![(1, [2, 0])];
        old.miang_receipts = vec![(1, 3)];
        old.last_clear = vec![(1, 80)];
        assert_eq!(
            plan_live(
                &old,
                WEEK_START + 7,
                1,
                SourceAction::Receipt,
                ReceiptTotals::default()
            )
            .unwrap(),
            LivePlan {
                next: None,
                publish: false
            }
        );
        let next = login(&old, WEEK_START + 7, 1).next.unwrap();
        let mut expected = WeeklyBook::empty(WK + 1);
        expected.counts[7] = 1;
        expected.last_login = WEEK_START + 7;
        assert_eq!(next, expected);
        assert_eq!(
            login(&next, WEEK_START + 6, 1),
            LivePlan {
                next: None,
                publish: false
            }
        );
    }
    #[test]
    fn source_receipt_totals_reconcile_positive_difference_and_keep_order() {
        let mut old = WeeklyBook::empty(WK);
        old.counts[0] = 10;
        old.receipts = vec![(2, [1, 0]), (1, [2, 0])];
        old.claimed = vec![(2, 1), (1, 2)];
        old.claim_names = vec![(2, "b".into()), (1, "a".into())];
        let next = plan_live(
            &old,
            WEEK_START,
            1,
            SourceAction::Receipt,
            ReceiptTotals {
                daily: 7,
                weekly: 1,
                miang: 2,
                raid: 1,
                ruby: true,
                ..Default::default()
            },
        )
        .unwrap()
        .next
        .unwrap();
        assert_eq!(next.counts, [12, 1, 1, 0, 0, 2, 1, 0]);
        assert_eq!(next.receipts, vec![(2, [1, 0]), (1, [7, 1])]);
        assert_eq!(next.claimed, old.claimed);
        assert_eq!(next.claim_names, old.claim_names);
        let same = plan_live(
            &next,
            WEEK_START,
            1,
            SourceAction::Receipt,
            ReceiptTotals {
                daily: 6,
                weekly: 1,
                miang: 2,
                raid: 1,
                ruby: true,
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(
            same,
            LivePlan {
                next: None,
                publish: false
            }
        );
    }
    #[test]
    fn retreat_and_booked_clear_do_not_repeat_live_recommended_counter() {
        let old = WeeklyBook::empty(WK);
        let bad = SourceAction::Clear {
            entry: 8,
            settlement_published: false,
            forest: false,
            dungeon: 10,
            recommended_booked: false,
            proper: true,
            raid: false,
            raid_progress_saved: false,
        };
        assert_eq!(
            plan_live(&old, WEEK_START, 1, bad, ReceiptTotals::default()).unwrap(),
            LivePlan {
                next: None,
                publish: false
            }
        );
        let next = plan_live(
            &old,
            WEEK_START,
            1,
            clear(8, false),
            ReceiptTotals::default(),
        )
        .unwrap()
        .next
        .unwrap();
        assert_eq!(next.counts[3], 1);
        assert_eq!(next.last_clear, vec![(1, 8)]);
        assert_eq!(
            plan_live(
                &next,
                WEEK_START,
                1,
                clear(8, false),
                ReceiptTotals::default()
            )
            .unwrap()
            .next,
            None
        );
        assert_eq!(
            plan_live(
                &next,
                WEEK_START,
                1,
                clear(9, true),
                ReceiptTotals::default()
            )
            .unwrap()
            .next,
            None
        );
    }
    #[test]
    fn committed_cursor_consumes_duplicate_and_old_week_but_stops_at_future() {
        let mut old = WeeklyBook::empty(WK);
        old.counts[3] = 1;
        old.last_clear = vec![(1, 70)];
        let plan = plan_pending(
            &old,
            1,
            WEEK_START,
            [
                win(1, 1, 70, WEEK_START),
                win(2, 1, 70, WEEK_START),
                win(3, 1, 80, WEEK_START - 1),
                win(4, 1, 90, WEEK_START + 1),
                win(5, 1, 100, WEEK_START),
            ]
            .as_slice(),
        )
        .unwrap();
        assert_eq!(plan.through, 3);
        assert!(plan.stopped_on_invalid);
        assert!(plan.changed);
        assert_eq!(plan.next, old);
        let replay = plan_pending(
            &plan.next,
            plan.through,
            WEEK_START,
            &[win(2, 1, 70, WEEK_START)],
        )
        .unwrap();
        assert!(!replay.changed);
    }
    #[test]
    fn committed_cap_stamps_entry_and_same_week_specific_is_separate() {
        let mut old = WeeklyBook::empty(WK);
        old.counts[3] = 22;
        old.counts[4] = 10;
        old.last_clear = vec![(1, 70)];
        old.claimed = vec![(2, 1)];
        let direct = plan_live(
            &old,
            WEEK_START,
            1,
            clear(80, false),
            ReceiptTotals::default(),
        )
        .unwrap();
        assert_eq!(direct.next, None);
        let receipt = plan_pending(&old, 0, WEEK_START, &[win(1, 1, 80, WEEK_START)]).unwrap();
        assert_eq!(receipt.next.counts, old.counts);
        assert_eq!(receipt.next.last_clear, vec![(1, 80)]);
        assert_eq!(receipt.next.claimed, old.claimed);
        assert_eq!(receipt.through, 1);
        let mut specific = win(2, 2, 90, WEEK_START + 7);
        specific.dungeon = SPECIFIC[0];
        let reset = plan_pending(&receipt.next, 1, WEEK_START + 7, &[specific]).unwrap();
        assert_eq!(reset.next.week, WK + 1);
        assert_eq!(reset.next.counts, [0, 0, 0, 1, 1, 0, 0, 0]);
        assert_eq!(reset.next.last_login, -1);
        assert!(reset.next.claimed.is_empty());
        assert_eq!(reset.through, 2);
    }
    #[test]
    fn committed_recommended_then_live_callback_counts_only_once() {
        let baseline = login(&WeeklyBook::empty(-1), WEEK_START, 1).next.unwrap();
        let saved = win(1, 1, 80, WEEK_START);
        let booked = plan_pending(&baseline, 0, WEEK_START, &[saved]).unwrap();
        assert!(booked.changed);
        assert_eq!(booked.through, 1);
        assert!(!booked.stopped_on_invalid);
        let mut expected = baseline.clone();
        expected.counts[3] = 1;
        expected.last_clear = vec![(1, 80)];
        assert_eq!(booked.next, expected);
        assert_eq!(earned_points(booked.next.counts), Some(0));
        assert_eq!(
            plan_live(
                &booked.next,
                WEEK_START,
                1,
                clear(80, true),
                ReceiptTotals::default()
            )
            .unwrap(),
            LivePlan {
                next: None,
                publish: false
            }
        );
        let replay = plan_pending(&booked.next, booked.through, WEEK_START, &[saved]).unwrap();
        assert!(!replay.changed);
        assert_eq!(replay.next, expected);
        assert_eq!(replay.through, 1);
        assert_eq!(
            login(&replay.next, WEEK_START, 1),
            LivePlan {
                next: None,
                publish: true
            }
        );
        assert_eq!(baseline.counts, [0, 0, 0, 0, 0, 0, 0, 1]);
    }
    #[test]
    fn full_week_view_counts_points_and_keeps_bind_order() {
        let mut old = WeeklyBook::empty(WK);
        old.counts = [12, 1, 0, 22, 1, 0, 0, 3];
        old.claimed = vec![(10, 1), (2, 5), (7, 2)];
        let saved = old.clone();
        let view = display_week(&old, WEEK_START + 3, 2).unwrap();
        assert_eq!(view.counts, old.counts);
        assert_eq!(view.points, 60);
        assert_eq!(view.own_claimed, [true, false, true, false, false]);
        assert_eq!(view.bound_roles, [Some(10), Some(2), Some(7)]);
        let other = display_week(&old, WEEK_START + 3, 9).unwrap();
        assert_eq!(other.own_claimed, [false; 5]);
        assert_eq!(other.bound_roles, view.bound_roles);
        assert_eq!(old, saved);
        let mut beyond = old.clone();
        beyond.counts = [13, 2, 2, 22, 10, 20, 1, 4];
        let capped = display_week(&beyond, WEEK_START, 2).unwrap();
        assert_eq!(capped.counts, GOALS);
        assert_eq!(capped.points, 100);
    }
    #[test]
    fn week_view_rolls_only_projection_and_rejects_unknown_state() {
        let mut old = WeeklyBook::empty(WK);
        old.counts[7] = 3;
        old.claimed = vec![(2, 1)];
        let original = old.clone();
        assert_eq!(
            display_week(&old, WEEK_START + 7, 2).unwrap(),
            WeeklyDisplay {
                counts: [0; 8],
                points: 0,
                own_claimed: [false; 5],
                bound_roles: [None; 3]
            }
        );
        assert_eq!(old, original);
        assert_eq!(display_week(&old, WEEK_START - 1, 2), Err(UnsupportedBook));
        assert_eq!(display_week(&old, WEEK_START, 0), Err(UnsupportedBook));
        for entries in [
            vec![(2, 32)],
            vec![(2, 1), (2, 2)],
            vec![(1, 1), (2, 1), (3, 1), (4, 1)],
        ] {
            let mut bad = old.clone();
            bad.claimed = entries;
            assert_eq!(display_week(&bad, WEEK_START, 2), Err(UnsupportedBook));
        }
        let mut bad = old.clone();
        bad.counts[3] = -1;
        assert_eq!(display_week(&bad, WEEK_START, 2), Err(UnsupportedBook));
    }
    #[test]
    fn complete_weekly_codec_preserves_all_fields_and_numeric_key_order() {
        let source = json!({"Week":1000,"LastLogin":7003,"Counts":[12,0,0,0,0,0,0,1],"Claimed":{"10":1,"2":1},"ClaimNames":{"2":"B","10":"A"},"Receipts":{"10":[6,0],"2":[6,0]},"MiangReceipts":{},"RaidReceipts":{},"LastClear":{"2":80,"10":90}});
        let unchanged = source.clone();
        let book = read_complete_weekly_book(&source).unwrap();
        let mut expected = WeeklyBook::empty(1000);
        expected.last_login = 7003;
        expected.counts = [12, 0, 0, 0, 0, 0, 0, 1];
        expected.claimed = vec![(10, 1), (2, 1)];
        expected.claim_names = vec![(2, "B".to_owned()), (10, "A".to_owned())];
        expected.receipts = vec![(10, [6, 0]), (2, [6, 0])];
        expected.last_clear = vec![(2, 80), (10, 90)];
        assert_eq!(book, expected);
        let view = display_week(&book, 7003, 2).unwrap();
        assert_eq!(view.points, 20);
        assert_eq!(view.bound_roles, [Some(10), Some(2), None]);
        assert_eq!(source, unchanged);
    }
    #[test]
    fn complete_weekly_codec_rejects_missing_unknown_or_noncanonical_fields() {
        let source = json!({"Week":-1,"LastLogin":-1,"Counts":[0,0,0,0,0,0,0,0],"Claimed":{},"ClaimNames":{},"Receipts":{},"MiangReceipts":{},"RaidReceipts":{},"LastClear":{}});
        assert_eq!(
            read_complete_weekly_book(&source).unwrap(),
            WeeklyBook::empty(-1)
        );
        let mut missing = source.clone();
        missing.as_object_mut().unwrap().remove("ClaimNames");
        assert_eq!(read_complete_weekly_book(&missing), Err(UnsupportedBook));
        let mut unknown = source.clone();
        unknown["Other"] = json!(0);
        assert_eq!(read_complete_weekly_book(&unknown), Err(UnsupportedBook));
        for (field, val) in [
            ("Claimed", json!({"02":1})),
            ("Claimed", json!({"2":32})),
            ("Receipts", json!({"1":[1]})),
            ("LastClear", json!({"1":0})),
            ("Counts", json!([1])),
            ("ClaimNames", json!(null)),
            ("MiangReceipts", json!({"1":-1})),
        ] {
            let mut bad = source.clone();
            bad[field] = val;
            assert_eq!(read_complete_weekly_book(&bad), Err(UnsupportedBook));
        }
    }
}

/// Read-only descriptor of a separately observed successful source
/// delivery result. The values are comparison inputs, not an entitlement,
/// current-owner witness, receipt, or request to perform a claim.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct ObservedWeeklyTierMetadata<'a> {
    pub(crate) week: i32,
    pub(crate) role: i32,
    pub(crate) role_name: &'a str,
    pub(crate) tier: usize,
}

/// Compare only observed before/after binding metadata against the fixed
/// source ClaimWeeklyAsync successful result shape. No state is returned,
/// no mail/reward/final edit is modeled, and a match establishes no actual
/// delivery, permission, ownership, eligibility or ability to write.
pub(crate) fn matches_observed_weekly_tier_metadata(
    before: &WeeklyBook,
    after: &WeeklyBook,
    observed: ObservedWeeklyTierMetadata<'_>,
) -> Result<bool, UnsupportedBook> {
    validate_book(before)?;
    validate_book(after)?;
    const THRESHOLDS: [i32; 5] = [20, 40, 60, 80, 100];
    let Some(&threshold) = THRESHOLDS.get(observed.tier) else {
        return Ok(false);
    };
    if observed.week <= 0
        || observed.role <= 0
        || before.week != observed.week
        || after.week != observed.week
        || earned_points(before.counts).ok_or(UnsupportedBook)? < threshold
    {
        return Ok(false);
    }

    let bit = 1u32 << observed.tier;
    let mask = get(&before.claimed, observed.role);
    // Source counts dictionary keys, including keys with an observed zero
    // mask, rather than the number of eventually visible bound roles.
    if mask.unwrap_or(0) & bit != 0 || (mask.is_none() && before.claimed.len() >= 3) {
        return Ok(false);
    }

    // Local expected comparison image only; never expose it as new state.
    let mut expected = before.clone();
    put(
        &mut expected.claimed,
        observed.role,
        mask.unwrap_or(0) | bit,
    );
    put(
        &mut expected.claim_names,
        observed.role,
        observed.role_name.to_owned(),
    );
    Ok(&expected == after)
}

#[cfg(test)]
mod observed_tier_metadata_tests {
    use super::*;

    // Synthetic independent value pairs, not actual claim/owner evidence.
    fn observed(role: i32, tier: usize) -> ObservedWeeklyTierMetadata<'static> {
        ObservedWeeklyTierMetadata {
            week: 1000,
            role,
            role_name: "display name",
            tier,
        }
    }

    #[test]
    fn original_point_threshold_and_exact_only_metadata_comparison() {
        let mut before = WeeklyBook::empty(1000);
        before.counts[0] = 12;
        before.last_login = 7003;
        before.receipts = vec![(7, [9, 10])];
        before.last_clear = vec![(7, 1)];
        let mut after = before.clone();
        after.claimed = vec![(7, 1)];
        after.claim_names = vec![(7, "display name".to_owned())];
        assert!(matches_observed_weekly_tier_metadata(&before, &after, observed(7, 0)).unwrap());
        assert!(!matches_observed_weekly_tier_metadata(&before, &after, observed(7, 1)).unwrap());
        let mut insufficient = before.clone();
        insufficient.counts[0] = 11;
        let mut insufficient_after = after.clone();
        insufficient_after.counts = insufficient.counts;
        assert!(
            !matches_observed_weekly_tier_metadata(
                &insufficient,
                &insufficient_after,
                observed(7, 0)
            )
            .unwrap()
        );

        let mut changed = after.clone();
        changed.last_login += 1;
        assert!(!matches_observed_weekly_tier_metadata(&before, &changed, observed(7, 0)).unwrap());
        changed = after.clone();
        changed.claim_names[0].1 = "different".to_owned();
        assert!(!matches_observed_weekly_tier_metadata(&before, &changed, observed(7, 0)).unwrap());
        changed = after.clone();
        changed.receipts[0].1[0] += 1;
        assert!(!matches_observed_weekly_tier_metadata(&before, &changed, observed(7, 0)).unwrap());
        assert!(!matches_observed_weekly_tier_metadata(&after, &after, observed(7, 0)).unwrap());
    }

    #[test]
    fn original_key_cap_zero_mask_and_existing_key_name_order() {
        let mut before = WeeklyBook::empty(1000);
        before.counts = GOALS;
        before.claimed = vec![(2, 1), (5, 0), (3, 4)];
        before.claim_names = vec![(3, "third".into()), (5, "old".into()), (2, "first".into())];
        let mut after = before.clone();
        after.claimed = vec![(2, 1), (5, 16), (3, 4)];
        after.claim_names = vec![
            (3, "third".into()),
            (5, "display name".into()),
            (2, "first".into()),
        ];
        assert_eq!(earned_points(before.counts), Some(100));
        assert!(matches_observed_weekly_tier_metadata(&before, &after, observed(5, 4)).unwrap());
        let mut reordered = after.clone();
        reordered.claim_names.swap(0, 1);
        assert!(
            !matches_observed_weekly_tier_metadata(&before, &reordered, observed(5, 4)).unwrap()
        );
        let mut fourth = before.clone();
        fourth.claimed.push((4, 16));
        fourth.claim_names.push((4, "display name".into()));
        assert!(!matches_observed_weekly_tier_metadata(&before, &fourth, observed(4, 4)).unwrap());

        let mut wrong_week = after.clone();
        wrong_week.week += 1;
        assert!(
            !matches_observed_weekly_tier_metadata(&before, &wrong_week, observed(5, 4)).unwrap()
        );
        assert!(!matches_observed_weekly_tier_metadata(&before, &after, observed(5, 5)).unwrap());
        assert!(
            matches_observed_weekly_tier_metadata(
                &before,
                &after,
                ObservedWeeklyTierMetadata {
                    week: 1001,
                    ..observed(5, 4)
                }
            )
            .is_ok_and(|matched| !matched)
        );
    }

    #[test]
    fn all_five_fixed_thresholds_use_observed_points() {
        let choices: [&[usize]; 5] = [&[0], &[0, 1], &[0, 1, 3], &[0, 1, 3, 7], &[0, 1, 2, 4]];
        for (tier, completed) in choices.into_iter().enumerate() {
            let mut before = WeeklyBook::empty(1000);
            for &index in completed {
                before.counts[index] = GOALS[index];
            }
            assert_eq!(earned_points(before.counts), Some((tier as i32 + 1) * 20));
            let mut after = before.clone();
            after.claimed = vec![(7, 1 << tier)];
            after.claim_names = vec![(7, "display name".into())];
            assert!(
                matches_observed_weekly_tier_metadata(&before, &after, observed(7, tier)).unwrap()
            );
            before.counts[0] -= 1;
            after.counts = before.counts;
            assert!(
                !matches_observed_weekly_tier_metadata(&before, &after, observed(7, tier)).unwrap()
            );
        }
    }
}

/// Published in-process weekly book and cursor plus the independently
/// observed volatile acknowledgement cache. These are observations only,
/// not a receipt, a persistable image, or a command.
#[derive(Clone, Copy, Debug)]
pub(crate) struct ObservedWeeklyPublishBoundary<'a> {
    pub(crate) book: &'a WeeklyBook,
    pub(crate) cursor: i64,
    pub(crate) cached_ack: i64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ObservedWeeklyPublishOutcome {
    Unknown,
    SaveFailedBeforePublish,
    PublishedOrUnchanged,
}

/// Only the original weekly-only document publication boundary is
/// compared here. A reported save failure does not imply anything about
/// an unobserved disk image. A successful observation checks cursor/cache
/// invariants, not whether the newly consumed receipts themselves are
/// valid, complete, or authorize any action. No acknowledgement, state,
/// recovery plan, durable write, or receipt is returned.
pub(crate) fn matches_observed_weekly_publish_boundary(
    before: ObservedWeeklyPublishBoundary<'_>,
    after: ObservedWeeklyPublishBoundary<'_>,
    outcome: ObservedWeeklyPublishOutcome,
    pending_observed: Option<bool>,
) -> Result<Option<bool>, UnsupportedBook> {
    use ObservedWeeklyPublishOutcome::*;
    validate_book(before.book)?;
    validate_book(after.book)?;
    if before.cursor < 0
        || after.cursor < 0
        || before.cached_ack < 0
        || after.cached_ack < 0
        || before.cached_ack > before.cursor
        || after.cached_ack > after.cursor
    {
        return Err(UnsupportedBook);
    }
    let Some(pending) = pending_observed else {
        return Ok(None);
    };
    let unchanged = before.book == after.book && before.cursor == after.cursor;
    match outcome {
        Unknown => Ok(None),
        // Source returns before PublishMarket and before the acknowledgement
        // update; weekly-only failure requires a pending observed input.
        SaveFailedBeforePublish => Ok(Some(
            pending && unchanged && before.cached_ack == after.cached_ack,
        )),
        PublishedOrUnchanged if !pending => {
            // The source weekly-only path returns early without a pending
            // receipt. There is no direct weekly clear in this branch.
            Ok(Some(unchanged && before.cached_ack == after.cached_ack))
        }
        PublishedOrUnchanged => Ok(Some(
            after.cursor >= before.cursor
                && (after.cursor != before.cursor || before.book == after.book)
                && after.cached_ack == before.cached_ack.max(after.cursor),
        )),
    }
}

#[cfg(test)]
mod observed_publish_boundary_tests {
    use super::*;
    use ObservedWeeklyPublishOutcome::*;

    fn observation(
        book: &WeeklyBook,
        cursor: i64,
        cached_ack: i64,
    ) -> ObservedWeeklyPublishBoundary<'_> {
        ObservedWeeklyPublishBoundary {
            book,
            cursor,
            cached_ack,
        }
    }

    #[test]
    fn failed_source_publish_keeps_all_observed_values() {
        let book = WeeklyBook::empty(1000);
        let before = observation(&book, 7, 5);
        assert_eq!(
            matches_observed_weekly_publish_boundary(
                before,
                before,
                SaveFailedBeforePublish,
                Some(true)
            )
            .unwrap(),
            Some(true)
        );
        let mut changed = book.clone();
        changed.counts[3] = 1;
        for after in [
            observation(&changed, 7, 5),
            observation(&book, 8, 5),
            observation(&book, 7, 7),
        ] {
            assert_eq!(
                matches_observed_weekly_publish_boundary(
                    before,
                    after,
                    SaveFailedBeforePublish,
                    Some(true)
                )
                .unwrap(),
                Some(false)
            );
        }
    }

    #[test]
    fn known_source_success_cache_only_catches_published_cursor() {
        let book = WeeklyBook::empty(1000);
        let before = observation(&book, 7, 5);
        // Pending entries can already be covered by the observed cursor.
        assert_eq!(
            matches_observed_weekly_publish_boundary(
                before,
                observation(&book, 7, 7),
                PublishedOrUnchanged,
                Some(true)
            )
            .unwrap(),
            Some(true)
        );
        assert_eq!(
            matches_observed_weekly_publish_boundary(
                before,
                before,
                PublishedOrUnchanged,
                Some(false)
            )
            .unwrap(),
            Some(true)
        );
        let mut after_book = book.clone();
        after_book.counts[3] = 1;
        assert_eq!(
            matches_observed_weekly_publish_boundary(
                before,
                observation(&after_book, 8, 8),
                PublishedOrUnchanged,
                Some(true)
            )
            .unwrap(),
            Some(true)
        );
        for after in [
            observation(&after_book, 7, 7),
            observation(&after_book, 8, 7),
            observation(&book, 6, 6),
        ] {
            assert_eq!(
                matches_observed_weekly_publish_boundary(
                    before,
                    after,
                    PublishedOrUnchanged,
                    Some(true)
                )
                .unwrap(),
                Some(false)
            );
        }
        assert_eq!(
            matches_observed_weekly_publish_boundary(
                before,
                observation(&book, 7, 7),
                PublishedOrUnchanged,
                Some(false)
            )
            .unwrap(),
            Some(false)
        );
    }

    #[test]
    fn unknown_outcome_or_pending_does_not_infer_publication() {
        let book = WeeklyBook::empty(1000);
        let before = observation(&book, 7, 5);
        assert_eq!(
            matches_observed_weekly_publish_boundary(before, before, Unknown, Some(true)).unwrap(),
            None
        );
        assert_eq!(
            matches_observed_weekly_publish_boundary(before, before, PublishedOrUnchanged, None)
                .unwrap(),
            None
        );
        assert!(
            matches_observed_weekly_publish_boundary(
                before,
                observation(&book, 7, 8),
                PublishedOrUnchanged,
                Some(true)
            )
            .is_err()
        );
    }
}
