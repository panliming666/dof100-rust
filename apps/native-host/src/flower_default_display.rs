//! A055 exact default-only source fd72 Flower attendance N1198.
//! Read-only projection; no event admission or task, claim, reward,
//! currency, mail, or persisted FlowerTasks03.At(day).
use crate::{
    festival::NativeFestivalCatalog,
    flower_panel::{self, FlowerPanelContext, StoredFlowerProgress},
};
use serde_json::Value;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum FlowerDefaultProfile {
    #[default]
    Unsupported,
    Closed,
    Active,
}
impl FlowerDefaultProfile {
    pub(crate) fn from_snapshot(raw: &crate::activity_control::ActivitySnapshot) -> Self {
        let Some(entry) = raw.events.iter().find(|e| e.id == 2370) else {
            return Self::Unsupported;
        };
        if entry.start_utc.is_some()
            || entry.end_utc.is_some()
            || !raw.events.iter().any(|e| e.id == 2403 && !e.enabled)
            || raw.events.iter().any(|e| e.enabled && e.id != 2370)
        {
            return Self::Unsupported;
        }
        match (raw.master_enabled, entry.enabled) {
            (false, false) => Self::Closed,
            (true, true) => Self::Active,
            _ => Self::Unsupported,
        }
    }
}

/// Project only existing fixed default Flower fields in an actual indexed
/// current owner's read-only Festival projection, with the real service day.
/// The caller separately proves selected owner and current closed-to-ready
/// lifecycle. A partial or nondefault stored Flower book is not authority.
pub(crate) fn default_body(
    document: Option<&Value>,
    owner: &str,
    character: u16,
    service_day: i32,
) -> Option<[u8; 37]> {
    if owner.is_empty() || character == 0 || service_day <= 0 {
        return None;
    }
    let saved = match document {
        Some(document) => match document.as_object()?.get("Festivals") {
            Some(festivals) => {
                let values = festivals.as_object()?;
                if !values.is_empty() && (values.len() != 1 || !values.contains_key(owner)) {
                    return None;
                }
                values.get(owner)
            }
            None => return None,
        },
        None => None,
    };
    let catalog = NativeFestivalCatalog::pinned().ok()?;
    let account = catalog.normalize_account(saved).ok()?;
    catalog.require_supported(&account).ok()?;
    let default = catalog.normalize_account(None).ok()?;
    for key in ["FlowerDay", "FlowerCount", "Flower03"] {
        if account.get(key)? != default.get(key)? {
            return None;
        }
    }
    let progress = StoredFlowerProgress::read_normalized(&account).ok()?;
    if progress != StoredFlowerProgress::default() {
        return None;
    }
    let id = u64::from(character);
    let body = flower_panel::observe(
        FlowerPanelContext {
            current_player: true,
            selected_owner: id,
            session_owner: id,
            owner_document: id,
            visible_together: true,
            mysql_path: true,
            day: service_day,
        },
        &progress,
    )?
    .display_body();
    // Original actual Lv1 canonical default body and no level>=17 hint.
    let mut expected = [0_u8; 37];
    expected[..4].copy_from_slice(&2370_i32.to_le_bytes());
    (body == expected).then_some(body)
}

/// Separate immutable panel reader for the source's silent first-display
/// subset. The existing closed-ready current Lv1 caller and two fresh
/// owner reads remain mandatory. No use by the daily refusal or any writer.
/// Source fd72 GameServer.FlowerAttendance.cs 9c573885 (PublishFlower03Async).
fn source_nondefault_panel(
    document: Option<&Value>,
    owner: &str,
    character: u16,
    level: u8,
    service_day: i32,
) -> Option<(StoredFlowerProgress, flower_panel::FlowerPanel, i32)> {
    if owner.is_empty() || character == 0 || level != 1 || service_day <= 0 {
        return None;
    }
    let owners = document?.as_object()?.get("Festivals")?.as_object()?;
    if owners.len() != 1 {
        return None;
    }
    let raw = owners.get(owner)?.as_object()?;
    let flower = raw.get("Flower03")?.as_object()?;
    let source_keys = [
        "Day",
        "Proper",
        "Character",
        "Entry",
        "Paid",
        "LastStart",
        "DailyRecipient",
        "BouquetRecipients",
    ];
    if flower.len() != source_keys.len()
        || source_keys.iter().any(|key| !flower.contains_key(*key))
        || !raw.contains_key("FlowerDay")
        || !raw.contains_key("FlowerCount")
    {
        return None;
    }
    let signed = |key: &str| i32::try_from(flower.get(key)?.as_i64()?).ok();
    let recipient = signed("DailyRecipient")?;
    if recipient < 0 || signed("Character")? < 0 || flower.get("Entry")?.as_i64()? < 0 {
        return None;
    }
    match flower.get("BouquetRecipients")? {
        Value::Null => {}
        Value::Array(ids)
            if ids.len() == 4
                && ids.iter().all(|id| {
                    id.as_i64()
                        .and_then(|n| i32::try_from(n).ok())
                        .is_some_and(|n| n >= 0)
                }) => {}
        _ => return None,
    }

    let catalog = NativeFestivalCatalog::pinned().ok()?;
    let account = catalog.normalize_account(Some(owners.get(owner)?)).ok()?;
    let default = catalog.normalize_account(None).ok()?;
    let observed = account.as_object()?;
    let expected = default.as_object()?;
    // No shared supported-contract relaxation. This separate reader is
    // strictly limited to a Flower-only difference, with every unrelated
    // normalized field exactly canonical (including roster preferences).
    if observed.len() != expected.len()
        || observed.iter().any(|(key, value)| {
            !expected.contains_key(key)
                || (!matches!(key.as_str(), "FlowerDay" | "FlowerCount" | "Flower03")
                    && expected.get(key) != Some(value))
        })
    {
        return None;
    }
    let progress = StoredFlowerProgress::read_normalized(&account).ok()?;
    if progress == StoredFlowerProgress::default()
        || !(-1..=service_day).contains(&progress.flower_day)
        || !(-1..=service_day).contains(&progress.tasks_day)
        || !(0..=32).contains(&progress.flower_count)
        || !(0..=32).contains(&progress.last_start)
        || progress.proper < 0
        || !(-1..=15).contains(&progress.paid)
    {
        return None;
    }
    let id = u64::from(character);
    let panel = flower_panel::observe(
        FlowerPanelContext {
            current_player: true,
            selected_owner: id,
            session_owner: id,
            owner_document: id,
            visible_together: true,
            mysql_path: true,
            day: service_day,
        },
        &progress,
    )?;
    Some((progress, panel, recipient))
}

fn silent_nondefault_body(
    document: Option<&Value>,
    owner: &str,
    character: u16,
    level: u8,
    service_day: i32,
) -> Option<[u8; 37]> {
    let (progress, panel, recipient) =
        source_nondefault_panel(document, owner, character, level, service_day)?;
    // Always assume a first display; a subsequent display cannot cause
    // additional text. Lv1 excludes the level>=17 ordinary clear hint.
    // Guard every remaining source hint before rendering only the panel.
    if panel.daily_ready
        || panel.available_bouquets.iter().any(|available| *available)
        || (progress.flower_day == service_day
            && recipient > 0
            && recipient != i32::from(character))
    {
        return None;
    }
    Some(panel.display_body())
}

/// This reader is called only for the existing read-only ready publication,
/// after both immutable current-owner snapshots were compared by that caller.
pub(crate) fn ready_body(
    document: Option<&Value>,
    owner: &str,
    character: u16,
    level: u8,
    service_day: i32,
) -> Option<[u8; 37]> {
    if level != 1 {
        return None;
    }
    default_body(document, owner, character, service_day)
        .or_else(|| silent_nondefault_body(document, owner, character, level, service_day))
}
/// Source-ready read shape. The caller has already proved the same
/// current owner/sole-role roster and derives first only from successful
/// display memory, never from a client field or a gameplay receipt.
pub(crate) struct ReadyDisplay {
    pub(crate) body: [u8; 37],
    pub(crate) hint: Option<String>,
}

pub(crate) fn ready_display(
    document: Option<&Value>,
    owner: &str,
    character: u16,
    level: u8,
    service_day: i32,
    first: bool,
) -> Option<ReadyDisplay> {
    if let Some(body) = ready_body(document, owner, character, level, service_day) {
        return Some(ReadyDisplay { body, hint: None });
    }
    let (progress, panel, recipient) =
        source_nondefault_panel(document, owner, character, level, service_day)?;
    // Only the ordinary ready/Added read, where beforeClear is absent.
    // Lv1 remains mandatory. No higher-level or real clear hint is inferred.
    let mut hint = String::new();
    if first {
        if panel.daily_ready {
            hint.push_str("今天已通关 2 次。请用想收奖励的角色回城打开花篮，已打开时请关掉再开。签到成功后奖励会寄到该角色邮箱。累计奖励请另点领取。");
        }
        if progress.flower_day == service_day
            && progress.tasks_day == service_day
            && recipient > 0
            && recipient != i32::from(character)
        {
            // The existing source-proven current roster contains exactly
            // this role, so another historical recipient is not in it.
            // Source OnlineMailbox fallback, no new lookup or recipient.
            hint.push_str("今天的签到奖励已寄至当时角色的邮箱。");
        }
        let due = [8, 16, 24, 32]
            .into_iter()
            .zip(panel.available_bouquets)
            .filter(|(_, shown)| *shown)
            .map(|(threshold, _)| threshold.to_string())
            .collect::<Vec<_>>();
        if !due.is_empty() {
            hint.push_str(&format!("第 {} 格累计奖励可另领。", due.join("、")));
        }
    }
    Some(ReadyDisplay {
        body: panel.display_body(),
        hint: (!hint.is_empty()).then(|| format!("赛丽亚的瑰丽花篮 · {hint}")),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn canonical_own_default_flowers_exact_37_bytes() {
        let mut expected = [0u8; 37];
        expected[..4].copy_from_slice(&2370_i32.to_le_bytes());
        let day = 739_979;
        let actual = NativeFestivalCatalog::pinned()
            .unwrap()
            .normalize_account(None)
            .unwrap();
        for document in [
            None,
            Some(json!({"Festivals": {}})),
            Some(json!({"Festivals": {"owner": actual}})),
        ] {
            assert_eq!(
                default_body(document.as_ref(), "owner", 1, day),
                Some(expected)
            );
        }
    }

    #[test]
    fn unsupported_owner_progress_and_day_are_not_default() {
        let day = 739_979;
        for document in [
            json!({"Festivals":{"other":{}}}),
            json!({"Festivals":{"owner":null}}),
            json!({"Festivals":{"owner":{"FlowerCount":1}}}),
            json!({"Festivals":{"owner":{"Flower03":{"Proper":1}}}}),
            json!({"Festivals":{"owner":{"FlowerDay":day}}}),
            json!({"Festivals":{"owner":{"Flower03":{"DailyRecipient":1}}}}),
            json!({"Festivals":{"owner":{"Flower03":{"BouquetRecipients":[1,0,0,0]}}}}),
            json!({"Festivals":{"owner":{"Flower03":{"Paid":0}}}}),
            json!({"Festivals":{"owner":{},"other":{}}}),
            json!({}),
        ] {
            assert_eq!(default_body(Some(&document), "owner", 1, day), None);
        }
        assert_eq!(default_body(None, "", 1, day), None);
        assert_eq!(default_body(None, "owner", 0, day), None);
        assert_eq!(default_body(None, "owner", 1, 0), None);
    }

    #[test]
    fn ready_reader_observes_only_complete_silent_source_flower_book() {
        let day = 739_979;
        let mut account = NativeFestivalCatalog::pinned()
            .unwrap()
            .normalize_account(None)
            .unwrap();
        account["FlowerDay"] = json!(day - 1);
        account["FlowerCount"] = json!(3);
        account["Flower03"] = json!({
            "Day":day, "Proper":1, "Character":1, "Entry":1, "Paid":0,
            "LastStart":3, "DailyRecipient":0, "BouquetRecipients":null
        });
        // Synthetic complete source-shaped observations only, not a live
        // character, task fact, activity eligibility or a persisted document.
        let document = |account: &Value| json!({"Festivals":{"owner":account}});
        let before = document(&account);
        assert_eq!(default_body(Some(&before), "owner", 1, day), None);
        let mut exact = [0u8; 37];
        exact[..4].copy_from_slice(&2370i32.to_le_bytes());
        for (index, number) in [3i32, 0, 0, 0, 1, 0, 0, 3].into_iter().enumerate() {
            exact[5 + 4 * index..9 + 4 * index].copy_from_slice(&number.to_le_bytes());
        }
        assert_eq!(ready_body(Some(&before), "owner", 1, 1, day), Some(exact));
        assert_eq!(before, document(&account));
        let mut default = [0u8; 37];
        default[..4].copy_from_slice(&2370i32.to_le_bytes());
        assert_eq!(ready_body(None, "owner", 1, 1, day), Some(default));
        assert_eq!(ready_body(Some(&before), "other", 1, 1, day), None);
        assert_eq!(ready_body(Some(&before), "owner", 0, 1, day), None);
        assert_eq!(ready_body(Some(&before), "owner", 1, 17, day), None);
        assert_eq!(ready_body(Some(&before), "owner", 1, 1, 0), None);

        for (key, value) in [
            ("Proper", json!(2)), // first-display clear hint
            ("Day", json!(day + 1)),
            ("Proper", json!("invalid")),
            ("Entry", json!(null)),
            ("Paid", json!(16)),
            ("BouquetRecipients", json!([1, 2])),
            ("Unknown", json!(0)),
        ] {
            let mut bad = account.clone();
            bad["Flower03"][key] = value;
            assert_eq!(ready_body(Some(&document(&bad)), "owner", 1, 1, day), None);
        }
        let mut bad = account.clone();
        bad["Flower03"].as_object_mut().unwrap().remove("Entry");
        assert_eq!(ready_body(Some(&document(&bad)), "owner", 1, 1, day), None);
        let mut bad = account.clone();
        bad["FlowerCount"] = json!(8); // due bouquet text
        assert_eq!(ready_body(Some(&document(&bad)), "owner", 1, 1, day), None);
        let mut bad = account.clone();
        bad["FlowerDay"] = json!(day);
        bad["Flower03"]["DailyRecipient"] = json!(2); // other-recipient text
        assert_eq!(ready_body(Some(&document(&bad)), "owner", 1, 1, day), None);
        let mut bad = account.clone();
        bad["FoundSets"] = json!(1);
        assert_eq!(ready_body(Some(&document(&bad)), "owner", 1, 1, day), None);
        let mut bad = before.clone();
        bad["Festivals"]["other"] = json!({});
        assert_eq!(ready_body(Some(&bad), "owner", 1, 1, day), None);
    }

    #[test]
    fn source_ready_display_first_text_and_subsequent_panel() {
        let day = 739_979;
        let mut account = NativeFestivalCatalog::pinned()
            .unwrap()
            .normalize_account(None)
            .unwrap();
        account["FlowerDay"] = json!(day - 1);
        account["FlowerCount"] = json!(16);
        account["Flower03"] = json!({
            "Day": day, "Proper": 2, "Character": 1, "Entry": 1,
            "Paid": 0, "LastStart": 16, "DailyRecipient": 0, "BouquetRecipients": null
        });
        let document = |account: &Value| json!({"Festivals":{"owner":account}});
        // Synthetic observed source shape only; no actual gameplay fact.
        let before = document(&account);
        let first = ready_display(Some(&before), "owner", 1, 1, day, true).unwrap();
        assert_eq!(
            first.hint.as_deref(),
            Some(concat!(
                "赛丽亚的瑰丽花篮 · 今天已通关 2 次。请用想收奖励的角色回城打开花篮，",
                "已打开时请关掉再开。签到成功后奖励会寄到该角色邮箱。累计奖励请另点领取。",
                "第 8、16 格累计奖励可另领。"
            ))
        );
        let next = ready_display(Some(&before), "owner", 1, 1, day, false).unwrap();
        assert_eq!(next.body, first.body);
        assert_eq!(next.hint, None);
        assert_eq!(before, document(&account));
        assert_eq!(
            ready_display(None, "owner", 1, 1, day, true).unwrap().hint,
            None
        );

        account["FlowerDay"] = json!(day);
        account["Flower03"]["DailyRecipient"] = json!(2);
        let observed = document(&account);
        let display = ready_display(Some(&observed), "owner", 1, 1, day, true).unwrap();
        assert_eq!(
            display.hint.as_deref(),
            Some(
                "赛丽亚的瑰丽花篮 · 今天的签到奖励已寄至当时角色的邮箱。第 8、16 格累计奖励可另领。"
            )
        );
        assert_eq!(
            ready_display(Some(&observed), "owner", 1, 1, day, false)
                .unwrap()
                .hint,
            None
        );
        assert!(ready_display(Some(&observed), "wrong", 1, 1, day, true).is_none());
        assert!(ready_display(Some(&observed), "owner", 1, 17, day, true).is_none());

        // Source At(day,count) clears DailyRecipient when Flower03.Day
        // rolls forward, even if the independently stored FlowerDay is
        // already today. Never leak the historical recipient hint.
        account["FlowerCount"] = json!(3);
        account["Flower03"]["Day"] = json!(day - 1);
        account["Flower03"]["LastStart"] = json!(1);
        let mixed = document(&account);
        assert!(ready_body(Some(&mixed), "owner", 1, 1, day).is_none());
        let projected = ready_display(Some(&mixed), "owner", 1, 1, day, true).unwrap();
        assert_eq!(projected.hint, None);
        let slots: [i32; 8] = std::array::from_fn(|i| {
            i32::from_le_bytes(projected.body[5 + i * 4..9 + i * 4].try_into().unwrap())
        });
        assert_eq!(slots, [3, 0, 0, 0, 0, 0, 0, 3]);

        account["Flower03"]["Entry"] = json!(null);
        assert!(ready_display(Some(&document(&account)), "owner", 1, 1, day, true).is_none());
        assert!(ready_display(Some(&document(&account)), "owner", 1, 1, day, false).is_none());
    }
}
