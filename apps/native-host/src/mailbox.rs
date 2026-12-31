//! Original level-100 delivery and unread count, planned before admission commits.
use crate::{
    festival::NativeFestivalCatalog,
    store::{CharacterRecord, StoreError},
};
use serde_json::{Value, json};
use std::collections::BTreeMap;

fn invalid() -> StoreError {
    StoreError::InvalidRecord
}
const TITLE: &str = "满级奖励：最高天装备";
#[derive(Default)]
pub struct TownMailbox {
    pub before: u16,
    pub after: u16,
    pub created: bool,
    pub festival: Option<Value>,
    pub grave: Option<GraveNotice>,
}
pub struct GraveNotice {
    pub after: u16,
    pub text: String,
    pub pending: bool,
}
pub struct MailPlan {
    pub document: Option<Value>,
    pub character: CharacterRecord,
    pub notifications: TownMailbox,
}
fn recover_grave(
    doc: &mut Value,
    account: &mut Value,
    row: &CharacterRecord,
    now: i64,
    catalog: &NativeFestivalCatalog,
) -> Result<Option<GraveNotice>, StoreError> {
    if row.level < 100 {
        return Ok(None);
    }
    let key = row.id.to_string();
    let Some(due) = account["Grave"]["Due"].get(&key) else {
        return Ok(None);
    };
    let amount = due["Amount"]
        .as_i64()
        .and_then(|v| i32::try_from(v).ok())
        .ok_or_else(invalid)?;
    let jar = due["Jar"]
        .as_u64()
        .and_then(|v| u32::try_from(v).ok())
        .ok_or_else(invalid)?;
    if amount <= 0 && jar == 0 {
        return Ok(Some(GraveNotice {
            after: 0,
            text: "冥灵之塔奖励已保留，重新进入角色时会再次投递。".into(),
            pending: true,
        }));
    }
    let mut items = Vec::new();
    let mut receipt = Vec::new();
    if amount > 0 {
        items.push((490020926u32, i64::from(amount)));
        receipt.push(format!("古旧的金色硬币 ×{amount}"));
    }
    if jar > 0 {
        items.push((jar, 1));
        receipt.push(format!(
            "{} ×1",
            catalog
                .jar_name(jar)
                .map(str::to_owned)
                .unwrap_or_else(|| format!("物品 {}", jar as i32))
        ));
    }
    let id = doc["NextId"].as_u64().ok_or_else(invalid)?;
    doc["NextId"] = json!(id.checked_add(1).ok_or_else(invalid)?);
    let attachments=items.into_iter().map(|(id,count)|json!({"RawItem":null,"Transfer":null,"ItemId":id,"Count":count,"Claimed":false})).collect::<Vec<_>>();
    let mail = json!({"Id":id,"ToCharId":row.id,"ToAccount":row.account_id,"Sender":"希莫娜","Title":"冥灵之塔","Body":"冥灵之塔通关奖励已送达， 请查收~","Gold":0,"Cera":0,"Items":attachments,"CreatedAt":now,"ExpiresAt":now.checked_add(30*86400).ok_or_else(invalid)?,"Read":false,"Claimed":false,"GoldClaimed":false,"Saved":false});
    doc["Mails"].as_array_mut().ok_or_else(invalid)?.push(mail);
    account["Grave"]["Due"]
        .as_object_mut()
        .ok_or_else(invalid)?
        .remove(&key);
    let history = doc["History"].as_array_mut().ok_or_else(invalid)?;
    if history.len() > 2000 {
        history.drain(..history.len() - 2000);
    }
    Ok(Some(GraveNotice {
        after: unread(doc, row, now)?,
        text: format!("冥灵之塔 · {} 已寄至本角色邮箱。", receipt.join("、")),
        pending: false,
    }))
}
pub(crate) fn default_document() -> Value {
    json!({"NextId":1,"Listings":[],"Bids":[],"History":[],"Mails":[],"GmDeliveries":{},
        "StoryCardDeliveries":[],"DevilHelperDeliveries":{},"Level100Deliveries":[],
        "BladeSongDeliveries":{},"AssaultGiftDays":{},"Festivals":{},"BotGoldPool":5000000000i64,
        "BotDailySpent":0,"BotDailyDate":"","BotListedCount":0,"BotBoughtCount":0})
}
fn flag(value: &Value, key: &str) -> Result<bool, StoreError> {
    value
        .get(key)
        .map_or(Some(false), Value::as_bool)
        .ok_or_else(invalid)
}
/// The original typed AuctionMail treats absent, explicit null and empty
/// account strings as legacy character-id-only recipients. Other JSON
/// types are not valid account strings and must never become wildcards.
pub(crate) fn recipient_account(mail: &Value) -> Result<&str, StoreError> {
    match mail.get("ToAccount") {
        None | Some(Value::Null) => Ok(""),
        Some(Value::String(owner)) => Ok(owner),
        Some(_) => Err(invalid()),
    }
}
pub fn unread(document: &Value, row: &CharacterRecord, now: i64) -> Result<u16, StoreError> {
    let mut count = 0usize;
    for mail in document
        .get("Mails")
        .and_then(Value::as_array)
        .ok_or_else(invalid)?
    {
        let owner = recipient_account(mail)?;
        if mail.get("ToCharId").map_or(Some(0), Value::as_u64) == Some(u64::from(row.id))
            && (owner.is_empty() || owner == row.account_id)
            && mail
                .get("ExpiresAt")
                .map_or(Some(0), Value::as_i64)
                .ok_or_else(invalid)?
                > now
            && !flag(mail, "Read")?
        {
            count += 1;
        }
    }
    Ok(count.min(usize::from(u16::MAX)) as u16)
}
pub fn level100_items(row: &CharacterRecord) -> Result<Vec<(u32, i64)>, StoreError> {
    let state = row.state()?;
    let mut branch = (state.get("grow_type").and_then(Value::as_u64).unwrap_or(0) & 15) as u8;
    if matches!(row.job, 9 | 10) && branch == 1 {
        branch = 0;
    }
    let armor = match (row.job, branch) {
        (0, 1)
        | (1, 2)
        | (1, 4)
        | (2, 5)
        | (3, 3)
        | (4, 2)
        | (6, 2)
        | (12, 4)
        | (7, 2)
        | (7, 4)
        | (11, 1)
        | (13, 2)
        | (15, 1) => Some(10313514),
        (0, 2)
        | (1, 1)
        | (2, 3)
        | (3, 1)
        | (3, 2)
        | (6, 3)
        | (5, 3)
        | (7, 1)
        | (8, 1)
        | (8, 5)
        | (14, 3)
        | (15, 4) => Some(10313512),
        (0, 3)
        | (1, 3)
        | (2, 2)
        | (4, 4)
        | (12, 2)
        | (5, 2)
        | (7, 3)
        | (11, 3)
        | (13, 1)
        | (13, 3)
        | (14, 2)
        | (14, 4)
        | (15, 3) => Some(10313515),
        (0, 4) | (3, 5) | (4, 1) | (12, 1) | (12, 3) | (10, 0) | (11, 2) | (14, 1) => {
            Some(10313516)
        }
        (0, 5)
        | (2, 1)
        | (2, 4)
        | (3, 4)
        | (6, 1)
        | (6, 4)
        | (5, 1)
        | (5, 4)
        | (8, 2)
        | (8, 3)
        | (8, 4)
        | (11, 4)
        | (11, 5)
        | (13, 4)
        | (15, 2) => Some(10313513),
        (4, 3) => {
            let mut skills = BTreeMap::new();
            if let Some(rows) = state.get("skills").and_then(Value::as_array) {
                for skill in rows {
                    let Some(cells) = skill.as_array().filter(|v| v.len() == 3) else {
                        continue;
                    };
                    let cells = cells
                        .iter()
                        .map(|v| v.as_i64().and_then(|n| i32::try_from(n).ok()))
                        .collect::<Option<Vec<_>>>();
                    if let Some(c) = cells.filter(|v| v[0] > 0 && v[1] >= 0 && v[2] >= 0) {
                        skills.insert(c[0], c[1]);
                    }
                }
            }
            let physical = [157, 216, 221, 223]
                .iter()
                .filter(|id| skills.get(id).is_some_and(|n| *n > 0))
                .count();
            let magical = [158, 218, 220, 236, 270]
                .iter()
                .filter(|id| skills.get(id).is_some_and(|n| *n > 0))
                .count();
            Some(if magical > physical {
                10313512
            } else {
                10313516
            })
        }
        _ => None,
    };
    let mut items = vec![(10313658, 1)];
    if let Some(armor) = armor {
        items.push((armor, 5));
    }
    items.extend([
        (10313517, 3),
        (10313518, 3),
        (10305815, 12),
        (490707918, 12),
    ]);
    Ok(items)
}
pub fn prepare_mail(
    document: Option<&Value>,
    row: &CharacterRecord,
    now: i64,
) -> Result<MailPlan, StoreError> {
    prepare_mail_inner(document, row, now, true)
}
/// The in-dungeon level-up hook delivers only the original highest-level
/// letter. Festival debt recovery belongs to the town entry path.
pub fn prepare_level100_mail(
    document: Option<&Value>,
    row: &CharacterRecord,
    now: i64,
) -> Result<MailPlan, StoreError> {
    prepare_mail_inner(document, row, now, false)
}
fn prepare_mail_inner(
    document: Option<&Value>,
    row: &CharacterRecord,
    now: i64,
    recover_festival: bool,
) -> Result<MailPlan, StoreError> {
    let mut doc = document.cloned().unwrap_or_else(default_document);
    let defaults = default_document();
    let map = doc.as_object_mut().ok_or_else(invalid)?;
    for (key, value) in defaults.as_object().ok_or_else(invalid)? {
        map.entry(key.clone()).or_insert_with(|| value.clone());
    }
    if doc["Level100Deliveries"].is_null() {
        doc["Level100Deliveries"] = json!([]);
    }
    let next = doc["NextId"].as_u64().ok_or_else(invalid)?.max(1);
    doc["NextId"] = json!(next);
    if doc["BotGoldPool"].as_i64().ok_or_else(invalid)? <= 0
        && doc["BotListedCount"].as_i64().ok_or_else(invalid)? == 0
        && doc["BotBoughtCount"].as_i64().ok_or_else(invalid)? == 0
    {
        doc["BotGoldPool"] = json!(5_000_000_000i64);
    }
    if doc.get("Pending").is_some_and(|v| !v.is_null()) {
        return Err(invalid());
    }
    for key in ["Mails", "Listings", "Bids", "History", "Level100Deliveries"] {
        if !doc[key].is_array() {
            return Err(invalid());
        }
    }
    let catalog = NativeFestivalCatalog::pinned()?;
    let saved_festival = if recover_festival {
        doc["Festivals"]
            .as_object()
            .ok_or_else(invalid)?
            .get(&row.account_id)
            .filter(|v| !v.is_null())
    } else {
        None
    };
    let has_festival = saved_festival.is_some();
    let mut festival = catalog.normalize_account(saved_festival)?;
    if recover_festival {
        // The source Grave/highest-mail path is independent of an already
        // established Journey ledger. A second C4 must not treat a valid,
        // persisted Journey book as an unimplemented festival mutation.
        // Only the support-check view is adjusted: the actual festival and
        // its original Journey field remain untouched for any Grave save.
        let mut support = festival.clone();
        let cross_first_fleet = saved_festival.is_some_and(|raw_owner| {
            document.is_some_and(|whole| {
                crate::airship_first_fleet::exact_cross_first_fleet_archive(
                    row, raw_owner, &festival, now, whole,
                )
            })
        });
        // Exact source first own Fleet and Ship login are normal selection
        // archives. Validate the complete raw current owner before any
        // other support adjustment. No day rollover, eligibility or save.
        if let Some(raw_owner) = saved_festival {
            let defaults = catalog.normalize_account(None)?;
            if raw_owner
                .get("Air2557")
                .is_some_and(|v| v != &defaults["Air2557"])
                || raw_owner
                    .get("Ship")
                    .is_some_and(|v| v != &defaults["Ship"])
            {
                if !cross_first_fleet && !crate::airship_first_fleet::exact_first_fleet_archive(
                    row, raw_owner, &festival, now,
                ) && !crate::airship_first_fleet::formation::exact_formed_archive(
                    row, raw_owner, &festival, now,
                ) && !crate::airship_first_fleet::navigation::exact_docked_archive(
                    row, raw_owner, &festival, now,
                ) && !crate::airship_first_fleet::trade::exact_trade_archive(
                    row, raw_owner, &festival, now,
                ) && !crate::airship_first_fleet::navigation::manual_transit::exact_manual_transit_archive(
                    row, raw_owner, &festival, now,
                ) && !document.is_some_and(|whole|crate::airship_first_fleet::navigation::exact_returned_archive(row,raw_owner,&festival,now,whole)) && !document.is_some_and(|whole|crate::airship_first_fleet::rumor::exact_paid_archive(row,raw_owner,&festival,now,whole)) && !document.is_some_and(|whole|crate::airship_first_fleet::battle::exact_won_archive(row,raw_owner,&festival,now,whole)) && !document.is_some_and(|whole|crate::airship_first_fleet::battle::ship_build::exact_ship_build_archive(row,raw_owner,&festival,now,whole)) {
                    return Err(invalid());
                }
                support["Air2557"] = defaults["Air2557"].clone();
                support["Ship"] = defaults["Ship"].clone();
            }
        }
        // Exact source first own Tree fact is a normal selection archive.
        // Compare raw whole owner state before any other support adjustment,
        // retaining its actual durable value and all unrelated gates.
        if let Some(raw_owner) = saved_festival
            && let Some(raw_tree) = raw_owner.get("Tree")
        {
            let defaults = catalog.normalize_account(None)?;
            if raw_tree != &defaults["Tree"] {
                if !crate::game::world_tree_delivery::exact_prior_first_tree_archive(
                    row, raw_owner, &festival, now,
                ) {
                    return Err(invalid());
                }
                support["Tree"] = defaults["Tree"].clone();
            }
        }
        // Exact first Forest same-day own archive is a source ordinary
        // selection read. Adjust only the support clone, not durable state
        // or a generic Forest entry/chance/claim gate.
        if let Some(raw_owner) = saved_festival
            && let Some(raw_forest) = raw_owner.get("Forest")
        {
            let defaults = catalog.normalize_account(None)?;
            if raw_forest != &defaults["Forest"] {
                if !crate::forest_first_display::exact_reselect_archive(
                    row, raw_owner, &festival, now,
                ) {
                    return Err(invalid());
                }
                support["Forest"] = defaults["Forest"].clone();
            }
        }
        // Exact source current same-day own Pixel book only. Check the full
        // raw normalized image before any other support clone adjustments.
        if let Some(raw_owner) = saved_festival {
            let defaults = catalog.normalize_account(None)?;
            if raw_owner
                .get("Town601")
                .is_some_and(|v| v != &defaults["Town601"])
                || raw_owner
                    .get("Pixel")
                    .is_some_and(|v| v != &defaults["Pixel"])
            {
                // A144 only the exact whole raw same-day unclaimed daily archive.
                // This affects the selection support clone, never C95 or durable state.
                let supported = cross_first_fleet
                    || crate::game::pixel_entry_delivery::exact_current_archive(
                        row, raw_owner, &festival, now,
                    )
                    || (raw_owner == &festival
                        && document.is_some_and(|raw| {
                            crate::pixel_daily_side_claim::exact_claimed_archive(raw, row, now)
                        }));
                if !supported {
                    return Err(invalid());
                }
                support["Town601"] = defaults["Town601"].clone();
                support["Pixel"] = defaults["Pixel"].clone();
            }
        }
        if let Some(raw) = saved_festival.and_then(|saved| saved.get("Journey")) {
            let defaults = catalog.normalize_account(None)?;
            if raw != &defaults["Journey"] {
                let book: crate::journey::JourneyBook =
                    serde_json::from_value(raw.clone()).map_err(|_| invalid())?;
                if !book.readable(crate::journey::service_day(now)?)
                    || serde_json::to_value(book).map_err(|_| invalid())? != *raw
                    || festival.get("Journey") != Some(raw)
                {
                    return Err(invalid());
                }
                support["Journey"] = defaults["Journey"].clone();
            }
        }
        // ClassicBatch is another independent typed read. Grave recovery
        // neither consumes it nor tests reminder eligibility or loot weights.
        // Keep its actual persisted value in festival for any later save.
        if let Some(raw) = saved_festival.and_then(|saved| saved.get("LastClassic")) {
            crate::classic_jar::readable_batch(raw)?;
            support["LastClassic"] = catalog.normalize_account(None)?["LastClassic"].clone();
        }
        // The exact first-chance Panda archive is independent of Grave
        // recovery. Preserve its stored value; never normalize or activate it
        // here. The owner still needs actual supported game/claim gates.
        if let Some(raw) = saved_festival.and_then(|saved| saved.get("Panda03")) {
            let defaults = catalog.normalize_account(None)?;
            if raw != &defaults["Panda03"] {
                if row.level != 1
                    || row.job != 0
                    || row.state()?.get("grow_type").map_or(Some(0), Value::as_u64) != Some(0)
                    || !crate::panda_match::archive(raw, Some(row.id))
                    || festival.get("Panda03") != Some(raw)
                {
                    return Err(invalid());
                }
                support["Panda03"] = defaults["Panda03"].clone();
            }
        }
        // A072 exact existing same-day current own first free wood archive.
        // Validate the original whole document, not a merged/normalized
        // substitute. Only temporary support projection changes; the stored
        // Jars and unclaimed one source mail remain untouched.
        if let Some(raw) = saved_festival.and_then(|saved| saved.get("Jars")) {
            let defaults = catalog.normalize_account(None)?;
            if raw != &defaults["Jars"] {
                if festival.get("Jars") != Some(raw)
                    || !document.is_some_and(|original| {
                        original == &doc
                            && crate::jar_free_wood::readable_archive(row, original, now)
                    })
                {
                    return Err(invalid());
                }
                support["Jars"] = defaults["Jars"].clone();
            }
        }
        // A046 exact whole current own naturally earned first unclaimed fruit archive.
        // Only the temporary support clone changes; no C95 or durable mutation.
        if let Some(raw_owner) = saved_festival {
            let defaults = catalog.normalize_account(None)?;
            if raw_owner
                .get("WelfareTime")
                .is_some_and(|v| v != &defaults["WelfareTime"])
                || raw_owner
                    .get("FruitTime03")
                    .is_some_and(|v| v != &defaults["FruitTime03"])
            {
                let day = crate::journey::service_day(now)?;
                if raw_owner != &festival
                    || !document.is_some_and(|original| {
                        original == &doc
                            && crate::fruit_welfare_first::exact_first_archive(
                                row, original, day, now,
                            )
                    })
                {
                    return Err(invalid());
                }
                support["WelfareTime"] = defaults["WelfareTime"].clone();
                support["FruitTime03"] = defaults["FruitTime03"].clone();
            }
        }
        // Retain the prior unsupported-activity gate for every other field.
        catalog.require_supported(&support)?;
    }
    let before = unread(&doc, row, now)?;
    let mut character = row.clone();
    let mut created = false;
    let mut changed = false;
    let mut state = row.state()?;
    if row.level >= 100
        && state
            .get("level100_highest_mail_sent")
            .and_then(Value::as_bool)
            != Some(true)
    {
        let key = format!("{}/{}", row.account_id, row.id);
        let receipts = doc["Level100Deliveries"].as_array().ok_or_else(invalid)?;
        if !receipts.iter().any(|v| v.as_str() == Some(&key)) {
            let legacy = doc["Mails"]
                .as_array()
                .ok_or_else(invalid)?
                .iter()
                .any(|m| {
                    m["ToCharId"].as_u64() == Some(u64::from(row.id))
                        && m["ToAccount"].as_str() == Some(&row.account_id)
                        && m["Sender"].as_str() == Some("赛丽亚")
                        && m["Title"].as_str() == Some(TITLE)
                        && m["Items"].as_array().is_some_and(|items| {
                            items.iter().any(|i| {
                                i["ItemId"].as_u64() == Some(10313658)
                                    && i["Count"].as_i64() == Some(1)
                            })
                        })
                });
            if !legacy {
                let items = level100_items(row)?;
                let armor = if items.len() == 6 {
                    "防具自选礼盒 5 个、"
                } else {
                    ""
                };
                let id = doc["NextId"].as_u64().ok_or_else(invalid)?.max(1);
                doc["NextId"] = json!(id.checked_add(1).ok_or_else(invalid)?);
                let attachments=items.into_iter().map(|(id,count)|json!({"RawItem":null,"Transfer":null,"ItemId":id,"Count":count,"Claimed":false})).collect::<Vec<_>>();
                let mail = json!({"Id":id,"ToCharId":row.id,"ToAccount":row.account_id,"Sender":"赛丽亚","Title":TITLE,
                    "Body":format!("恭喜你达到 100 级！赛丽亚为你准备了满级礼包：最高天武器自选礼盒 1 个、{armor}首饰自选礼盒 3 个、特殊装备自选礼盒 3 个，另有 +10 装备强化券、+10 装备增幅券各 12 张，请在邮箱领取。"),
                    "Gold":0,"Cera":0,"Items":attachments,"CreatedAt":now,"ExpiresAt":now.checked_add(30*86400).ok_or_else(invalid)?,"Read":false,"Claimed":false,"GoldClaimed":false,"Saved":false});
                doc["Mails"].as_array_mut().ok_or_else(invalid)?.push(mail);
                created = true;
            }
            doc["Level100Deliveries"]
                .as_array_mut()
                .ok_or_else(invalid)?
                .push(json!(key));
            changed = true;
        }
        state["level100_highest_mail_sent"] = json!(true);
        character.state_json = state.to_string();
    }
    let after = unread(&doc, &character, now)?;
    let grave = if recover_festival {
        recover_grave(&mut doc, &mut festival, &character, now, catalog)?
    } else {
        None
    };
    changed |= grave.as_ref().is_some_and(|g| !g.pending);
    if changed && has_festival {
        doc["Festivals"]
            .as_object_mut()
            .ok_or_else(invalid)?
            .insert(row.account_id.clone(), festival.clone());
    }
    Ok(MailPlan {
        document: if changed {
            Some(doc)
        } else {
            document.cloned()
        },
        character,
        notifications: TownMailbox {
            before,
            after,
            created,
            festival: recover_festival.then_some(festival),
            grave,
        },
    })
}

#[cfg(test)]
mod recipient_account_tests {
    use super::*;
    #[test]
    fn original_legacy_null_and_empty_account_only_not_invalid_types() {
        assert_eq!(recipient_account(&json!({})).unwrap(), "");
        assert_eq!(recipient_account(&json!({"ToAccount":null})).unwrap(), "");
        assert_eq!(recipient_account(&json!({"ToAccount":""})).unwrap(), "");
        assert_eq!(
            recipient_account(&json!({"ToAccount":"owner"})).unwrap(),
            "owner"
        );
        for malformed in [json!(0), json!(false), json!([]), json!({})] {
            assert!(recipient_account(&json!({"ToAccount":malformed})).is_err());
        }
    }
}
