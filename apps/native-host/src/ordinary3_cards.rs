//! Original solo ordinary-three free/paid card receipts and scalar gear mail.
use crate::{
    ordinary3_pickup::{commit_candidate, credit_gold, item_update, receive_gear, wallet},
    ordinary3_settlement::{OrdinaryCardState, card_owners, card_rejection},
    room_loading::RoomRuntime,
    store::{CharacterRecord, NativeAccountSnapshot, StoreError},
    town_entry::EntryPacket,
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{collections::BTreeSet, sync::OnceLock};
fn invalid() -> StoreError {
    StoreError::InvalidRecord
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Item {
    item: i64,
    rarity: i32,
    worn_slot: i32,
    durability: u16,
    voucher_days: i32,
    shared_stone: bool,
    rune: bool,
    talisman: bool,
    jade: bool,
    compass: bool,
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Catalog {
    schema: u32,
    source_commit: String,
    items: Vec<Item>,
    default_mail: Value,
    default_attachment: Value,
    paid_cost: i32,
}
fn catalog() -> Result<&'static Catalog, StoreError> {
    static DATA: OnceLock<Result<Catalog, StoreError>> = OnceLock::new();
    DATA.get_or_init(|| {
        let data: Catalog = serde_json::from_slice(include_bytes!(
            "../resources/native-entry/ordinary3-card-claim-catalog.json"
        ))
        .map_err(|_| invalid())?;
        if data.schema != 1
            || data.source_commit != "68d38fbd5e2a26e6cbef6a500325a27299ddac1f"
            || data.items.len() != 3219
            || data.paid_cost != 4000
            || data.items.iter().any(|i| {
                i.item <= 0
                    || i.item > i64::from(u32::MAX)
                    || !(11..=23).contains(&i.worn_slot)
                    || i.rarity == 7
                    || i.voucher_days != 0
                    || i.shared_stone
                    || i.rune
                    || i.talisman
                    || i.jade
                    || i.compass
            })
        {
            return Err(invalid());
        }
        for item in &data.items {
            if crate::repair_catalog::max_durability(item.item as u32)? != item.durability {
                return Err(invalid());
            }
        }
        Ok(data)
    })
    .as_ref()
    .map_err(|e| *e)
}
pub fn metadata() -> Result<Value, StoreError> {
    serde_json::from_slice(include_bytes!(
        "../resources/native-entry/ordinary3-card-claim-catalog.json"
    ))
    .map_err(|_| invalid())
}
pub fn validate_catalog() -> Result<usize, StoreError> {
    Ok(catalog()?.items.len())
}
pub struct CardClaimContext<'a> {
    pub runtime: &'a RoomRuntime,
    pub cards: &'a OrdinaryCardState,
    pub current_owner: bool,
    pub now: i64,
    pub now_ticks: i64,
    /// Original GameServer auction cache and independently persisted document.
    pub mailbox: Option<&'a Value>,
    pub persisted_mailbox: Option<&'a Value>,
    pub asset_store_ok: bool,
    pub reserve_store_ok: bool,
    pub mail_store_ok: bool,
    pub confirm_store_ok: bool,
}
pub struct CardAssetCandidate {
    pub character: CharacterRecord,
    pub globals: Value,
}
pub struct CardClaimPlan {
    pub globals: Value,
    pub character: CharacterRecord,
    pub stored_character: CharacterRecord,
    pub runtime: RoomRuntime,
    pub cards: OrdinaryCardState,
    pub packets: Vec<EntryPacket>,
    pub asset_candidate: Option<CardAssetCandidate>,
    pub reserve_candidate: Option<CardAssetCandidate>,
    pub mail_candidate: Option<Value>,
    pub confirm_candidate: Option<CharacterRecord>,
    pub persisted_document: Option<Value>,
    pub runtime_document: Option<Value>,
}
impl CardClaimPlan {
    fn synchronized(mut self) -> Self {
        self.runtime.cards = self.cards.clone();
        self
    }
}
fn unchanged(
    snapshot: &NativeAccountSnapshot,
    selected: &CharacterRecord,
    context: &CardClaimContext<'_>,
) -> Result<CardClaimPlan, StoreError> {
    let current = snapshot
        .characters
        .iter()
        .find(|r| r.id == selected.id && r.account_id == selected.account_id)
        .ok_or_else(invalid)?;
    Ok(CardClaimPlan {
        globals: snapshot.globals.clone(),
        character: selected.clone(),
        stored_character: current.clone(),
        runtime: context.runtime.clone(),
        cards: context.cards.clone(),
        packets: vec![],
        asset_candidate: None,
        reserve_candidate: None,
        mail_candidate: None,
        confirm_candidate: None,
        persisted_document: context.persisted_mailbox.cloned(),
        runtime_document: context.mailbox.cloned(),
    }
    .synchronized())
}
fn packet(class: u8, opcode: u16, body: Vec<u8>) -> EntryPacket {
    EntryPacket {
        class,
        opcode,
        body,
        compressed: false,
    }
}
/// C7 clears Selected. The general retired-owner guard does not apply to that
/// state: C71 uses its own full rejection layout, while C72 remains silent.
pub fn unselected_packets(opcode: u16) -> Result<Vec<EntryPacket>, StoreError> {
    match opcode {
        71 => Ok(vec![packet(1, 71, card_rejection(20))]),
        72 => Ok(vec![]),
        _ => Err(invalid()),
    }
}
fn gold_packet(row: &CharacterRecord) -> Result<EntryPacket, StoreError> {
    let mut body = vec![0; 156];
    body[1] = 1;
    body[9..13].copy_from_slice(&(wallet(&row.state()?, "gold") as u32).to_le_bytes());
    Ok(packet(0, 14, body))
}
fn has_receipt(row: &CharacterRecord, key: &str) -> Result<bool, StoreError> {
    Ok(row
        .state()?
        .get("dungeon_reward_receipts")
        .and_then(Value::as_object)
        .is_some_and(|v| v.contains_key(key)))
}
fn consume_story(state: &mut Value, key: &str, item: u32, gold: i32) -> bool {
    if !key.starts_with("card:") {
        return true;
    }
    let Some(pending) = state.get_mut("pending_story_cards") else {
        return true;
    };
    let Some(pending) = pending.as_object_mut() else {
        return false;
    };
    let Some(entry) = pending.get(key) else {
        return true;
    };
    if entry.get("dungeon").is_some()
        || entry.get("count").is_some()
        || entry.get("item").and_then(Value::as_u64) != Some(u64::from(item))
        || entry.get("gold").and_then(Value::as_i64) != Some(i64::from(gold))
    {
        return false;
    }
    pending.remove(key);
    if pending.is_empty() {
        state
            .as_object_mut()
            .expect("role")
            .remove("pending_story_cards");
    }
    true
}
fn bag_full(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    now: i64,
) -> Result<bool, StoreError> {
    let source = inventory_view(snapshot, row, now)?;
    let rows = crate::tutorial_flags::inventory(&source.state()?, now);
    let slots = rows.iter().map(|r| r.0).collect::<BTreeSet<_>>();
    if slots.len() != rows.len() {
        return Ok(false);
    }
    let state = row.state()?;
    Ok((9..=40 + crate::tutorial_flags::expansion(&state))
        .all(|slot| slots.contains(&slot) || crate::tutorial_flags::locked(&state, slot)))
}
/// Shared ground-loot and card view. Callers may carry the SQL character
/// or the live Selected row with account material slots already overlaid.
pub(crate) fn inventory_view(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    now: i64,
) -> Result<CharacterRecord, StoreError> {
    let physical = physical_inventory_row(snapshot, row)?;
    crate::inventory::runtime_row(snapshot, &physical, now)
}
fn physical_inventory_row(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
) -> Result<CharacterRecord, StoreError> {
    // Selected may already contain the positive account-material view, while
    // stored rows do not. Only undo a present view before inventory projection.
    let projected = row
        .state()?
        .get("inventory")
        .and_then(Value::as_array)
        .is_some_and(|rows| {
            rows.iter().any(|raw| {
                raw.as_array()
                    .and_then(|cells| cells.first())
                    .and_then(Value::as_i64)
                    .is_some_and(|slot| (363..=374).contains(&slot))
            })
        });
    if projected {
        crate::selection_switch::source_selected_physical(snapshot, row)
    } else {
        Ok(row.clone())
    }
}
fn receipt_state(mut state: Value, key: &str, reserve: bool) -> Result<Value, StoreError> {
    if !reserve
        && !state
            .get("dungeon_reward_receipts")
            .is_some_and(Value::is_object)
    {
        state["dungeon_reward_receipts"] = json!({});
    }
    if state
        .get("dungeon_reward_receipts")
        .is_none_or(Value::is_null)
    {
        state["dungeon_reward_receipts"] = json!({});
    }
    state
        .get_mut("dungeon_reward_receipts")
        .and_then(Value::as_object_mut)
        .ok_or_else(invalid)?
        .insert(key.to_owned(), json!(true));
    Ok(state)
}
struct AssetRequest<'a> {
    key: &'a str,
    item: u32,
    gold: i32,
    cost: i32,
    reserve: bool,
    now: i64,
}
fn proposal(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    request: AssetRequest<'_>,
) -> Result<Option<CardAssetCandidate>, StoreError> {
    let AssetRequest {
        key,
        item,
        gold,
        cost,
        reserve,
        now,
    } = request;
    let before = row.state()?;
    let current = wallet(&before, "gold");
    if gold < 0
        || cost < 0
        || current < cost
        || i64::from(current) + i64::from(gold) - i64::from(cost) > i64::from(i32::MAX)
    {
        return Ok(None);
    }
    let mut state = if reserve {
        if !bag_full(snapshot, row, now)? || has_receipt(row, key)? {
            return Ok(None);
        }
        let mut state = before.clone();
        if state
            .get("pending_story_card_mail")
            .is_none_or(Value::is_null)
        {
            state["pending_story_card_mail"] = json!({});
        }
        let pending = state
            .get_mut("pending_story_card_mail")
            .and_then(Value::as_object_mut)
            .ok_or_else(invalid)?;
        if pending.contains_key(key) {
            return Ok(None);
        }
        pending.insert(key.to_owned(), json!(item));
        state
    } else {
        let physical = physical_inventory_row(snapshot, row)?;
        let Some(state) = receive_gear(snapshot, &physical, i64::from(item), now)? else {
            return Ok(None);
        };
        state
    };
    if !consume_story(&mut state, key, item, gold) {
        return Ok(None);
    }
    if gold > 0 || cost > 0 {
        state["gold"] = json!(i64::from(current) + i64::from(gold) - i64::from(cost));
    }
    let state = receipt_state(state, key, reserve)?;
    Ok(Some(CardAssetCandidate {
        character: commit_candidate(snapshot, row, state, now)?,
        globals: credit_gold(snapshot, row, gold, now)?,
    }))
}
fn apply(
    snapshot: &NativeAccountSnapshot,
    out: &mut CardClaimPlan,
    row: CharacterRecord,
    globals: Value,
) -> Result<(), StoreError> {
    out.runtime.accepted_quests = crate::quests::accepted_ids(&row.state()?)?;
    let mut projected = snapshot.clone();
    projected.globals = globals.clone();
    out.character = crate::selection_switch::source_selected_runtime(&projected, &row)?;
    out.stored_character = row;
    out.globals = globals;
    Ok(())
}
fn new_mail(
    document: &mut Value,
    row: &CharacterRecord,
    item: u32,
    now: i64,
) -> Result<(), StoreError> {
    let data = catalog()?;
    let mut mail = data.default_mail.clone();
    let mut attachment = data.default_attachment.clone();
    let id = document
        .get("NextId")
        .and_then(Value::as_u64)
        .ok_or_else(invalid)?;
    document["NextId"] = json!(id.wrapping_add(1));
    mail["Id"] = json!(id);
    mail["ToCharId"] = json!(row.id);
    mail["ToAccount"] = json!(row.account_id);
    mail["Sender"] = json!("赛丽亚");
    mail["Title"] = json!("地下城通关奖励");
    mail["Body"] = json!("装备栏已满，通关翻牌获得的装备已寄到邮箱。请腾出空间后领取。");
    mail["CreatedAt"] = json!(now);
    mail["ExpiresAt"] = json!(now.checked_add(30 * 86400).ok_or_else(invalid)?);
    attachment["ItemId"] = json!(item);
    attachment["Count"] = json!(1);
    mail["Items"] = json!([attachment]);
    document
        .get_mut("Mails")
        .and_then(Value::as_array_mut)
        .ok_or_else(invalid)?
        .push(mail);
    Ok(())
}
fn deliver(
    snapshot: &NativeAccountSnapshot,
    out: &mut CardClaimPlan,
    context: &CardClaimContext<'_>,
) -> Result<(), StoreError> {
    let row = out.character.clone();
    let state = row.state()?;
    let Some(pending) = state
        .get("pending_story_card_mail")
        .and_then(Value::as_object)
    else {
        return Ok(());
    };
    let mut runtime = crate::journey::NativeJourneyCatalog::pinned()?.document(context.mailbox)?;
    if !runtime.get("Pending").is_none_or(Value::is_null) {
        return Err(invalid());
    }
    let mut sent = false;
    let mut confirmed = vec![];
    for (key, item) in pending {
        if !key.starts_with("card:")
            || state
                .get("dungeon_reward_receipts")
                .and_then(|v| v.get(key))
                .and_then(Value::as_bool)
                != Some(true)
        {
            continue;
        }
        let Some(item) = item.as_u64().and_then(|v| u32::try_from(v).ok()) else {
            return Err(invalid());
        };
        if !catalog()?.items.iter().any(|r| r.item == i64::from(item)) {
            return Err(invalid());
        }
        let marker = format!("{}/{}/{key}", row.account_id, row.id);
        let exists = runtime
            .get("StoryCardDeliveries")
            .and_then(Value::as_array)
            .ok_or_else(invalid)?
            .iter()
            .any(|v| v.as_str() == Some(&marker));
        if !exists {
            runtime
                .get_mut("StoryCardDeliveries")
                .and_then(Value::as_array_mut)
                .ok_or_else(invalid)?
                .push(json!(marker));
            new_mail(&mut runtime, &row, item, context.now)?;
            out.mail_candidate = Some(runtime.clone());
            if !context.mail_store_ok {
                // Source removes the failed letter/marker but deliberately does
                // not restore NextId; that unsaved cache gap survives this process.
                runtime
                    .get_mut("Mails")
                    .and_then(Value::as_array_mut)
                    .ok_or_else(invalid)?
                    .pop();
                runtime
                    .get_mut("StoryCardDeliveries")
                    .and_then(Value::as_array_mut)
                    .ok_or_else(invalid)?
                    .retain(|v| v.as_str() != Some(&marker));
                break;
            }
            out.persisted_document = Some(runtime.clone());
            sent = true;
        }
        confirmed.push((key.clone(), marker));
    }
    if !confirmed.is_empty() {
        let mut next = state;
        let queue = next
            .get_mut("pending_story_card_mail")
            .and_then(Value::as_object_mut)
            .ok_or_else(invalid)?;
        for (key, _) in &confirmed {
            queue.remove(key);
        }
        if queue.is_empty() {
            next.as_object_mut()
                .ok_or_else(invalid)?
                .remove("pending_story_card_mail");
        }
        let candidate = commit_candidate(snapshot, &row, next, context.now)?;
        out.confirm_candidate = Some(candidate.clone());
        if context.confirm_store_ok {
            let globals = out.globals.clone();
            apply(snapshot, out, candidate, globals)?;
            runtime
                .get_mut("StoryCardDeliveries")
                .and_then(Value::as_array_mut)
                .ok_or_else(invalid)?
                .retain(|v| {
                    !confirmed
                        .iter()
                        .any(|(_, marker)| v.as_str() == Some(marker))
                });
        }
    }
    out.runtime_document = Some(runtime.clone());
    if sent {
        let unread = runtime
            .get("Mails")
            .and_then(Value::as_array)
            .ok_or_else(invalid)?
            .iter()
            .filter(|m| {
                m.get("Read").and_then(Value::as_bool) != Some(true)
                    && m.get("ToCharId").and_then(Value::as_u64) == Some(u64::from(row.id))
                    && m.get("ToAccount")
                        .and_then(Value::as_str)
                        .is_none_or(|v| v.is_empty() || v == row.account_id)
                    && m.get("ExpiresAt")
                        .and_then(Value::as_i64)
                        .is_some_and(|end| end > context.now)
            })
            .count()
            .min(usize::from(u16::MAX));
        out.packets
            .push(packet(0, 99, (unread as u16).to_le_bytes().to_vec()));
    }
    Ok(())
}
/// Original independent DeliverStoryCardMailAsync retry used by town recovery.
/// It confirms the saved scalar queue without granting its gold/item again.
pub fn resume_mail(
    snapshot: &NativeAccountSnapshot,
    selected: &CharacterRecord,
    context: &CardClaimContext<'_>,
) -> Result<CardClaimPlan, StoreError> {
    let current = snapshot
        .characters
        .iter()
        .find(|r| r.id == selected.id && r.account_id == selected.account_id)
        .ok_or_else(invalid)?;
    let mut out = unchanged(snapshot, selected, context)?;
    if snapshot.account.id != selected.account_id {
        return Err(invalid());
    }
    let current_view = crate::inventory::runtime_row(snapshot, current, context.now)?;
    if selected.state()? != current.state()? && selected.state()? != current_view.state()? {
        return Ok(out.synchronized());
    }
    deliver(snapshot, &mut out, context)?;
    Ok(out.synchronized())
}
fn claim_route(runtime: &RoomRuntime, selected: &CharacterRecord) -> Result<bool, StoreError> {
    if runtime.campaign86 {
        return Ok(runtime.settlement_published
            && runtime.dungeon_entered_at_ticks > 0
            && (runtime
                .accepted_quests
                .contains(&runtime.siroco_chain_quest)
                || runtime.handed_in_this_clear(selected)?)
            && crate::campaign86::boss(runtime)?);
    }
    Ok(crate::ordinary_catalog::native_ordinary(runtime.dungeon_id)
        && runtime.active_dungeon_route.is_none())
}

pub fn plan71(
    snapshot: &NativeAccountSnapshot,
    selected: &CharacterRecord,
    body: &[u8],
    context: &CardClaimContext<'_>,
) -> Result<CardClaimPlan, StoreError> {
    plan71_stage(snapshot, selected, body, context, true)
}
fn plan71_stage(
    snapshot: &NativeAccountSnapshot,
    selected: &CharacterRecord,
    body: &[u8],
    context: &CardClaimContext<'_>,
    with_mail: bool,
) -> Result<CardClaimPlan, StoreError> {
    let current = snapshot
        .characters
        .iter()
        .find(|r| r.id == selected.id && r.account_id == selected.account_id)
        .ok_or_else(invalid)?;
    let mut out = unchanged(snapshot, selected, context)?;
    if !context.current_owner {
        out.packets.push(packet(1, 71, vec![0, 20, 0]));
        return Ok(out.synchronized());
    }
    if !out.cards.card_layout_ready
        || !out.runtime.settlement_published
        || out.runtime.phase != "Dungeon"
    {
        out.packets.push(packet(1, 71, card_rejection(20)));
        return Ok(out.synchronized());
    }
    if !(body.len() == 1 && body[0] < 4 || body.len() == 2 && body[0] <= 1 && body[1] < 4) {
        out.packets.push(packet(1, 71, card_rejection(20)));
        return Ok(out.synchronized());
    }
    if snapshot.account.id != selected.account_id
        || !claim_route(&out.runtime, selected)?
        || (!out.runtime.campaign86 && out.runtime.siroco_chain_quest != 0)
    {
        return Err(invalid());
    }
    let paid = body.len() == 2 && body[0] == 1;
    let card = i32::from(*body.last().ok_or_else(invalid)?);
    let round = out.cards.round.as_ref().ok_or_else(invalid)?;
    if round.members != [selected.id]
        || !round.daybreak_counts.is_empty()
        || !round.hope_counts.is_empty()
        || !round.field_card_mail.is_empty()
        || !round.published_raid_loot.is_empty()
    {
        return Err(invalid());
    }
    let already = if paid {
        out.cards.paid_card_revealed
    } else {
        out.cards.free_card_claimed
    };
    if already {
        if (if paid {
            out.cards.paid_card_index
        } else {
            out.cards.free_card_index
        }) != card
        {
            out.packets.push(packet(1, 71, card_rejection(22)));
            return Ok(out.synchronized());
        }
    } else {
        if (if paid {
            &round.paid_owners
        } else {
            &round.free_owners
        })
        .contains_key(&card)
        {
            out.packets.push(packet(1, 71, card_rejection(22)));
            return Ok(out.synchronized());
        }
        let item = if paid {
            *round.paid_rewards.get(&0).ok_or_else(invalid)?
        } else {
            out.cards.card_equipment
        };
        if item == 0 {
            out.packets.push(packet(1, 71, card_rejection(22)));
            return Ok(out.synchronized());
        }
        if !catalog()?.items.iter().any(|i| i.item == i64::from(item)) {
            return Err(invalid());
        }
        let gold = if paid {
            0
        } else {
            i32::try_from(*round.gold.get(&0).ok_or_else(invalid)?).map_err(|_| invalid())?
        };
        let cost = if paid { catalog()?.paid_cost } else { 0 };
        let key = format!(
            "{}:{}",
            if paid { "paid-card" } else { "card" },
            out.runtime.dungeon_entered_at_ticks
        );
        let before = crate::tutorial_flags::inventory(
            &inventory_view(snapshot, selected, context.now)?.state()?,
            context.now,
        );
        let mut saved = false;
        if has_receipt(selected, &key)? {
            if paid {
                return Err(invalid());
            }
            if has_receipt(current, &key)? {
                apply(
                    snapshot,
                    &mut out,
                    current.clone(),
                    snapshot.globals.clone(),
                )?;
                saved = true;
            }
        } else {
            out.asset_candidate = proposal(
                snapshot,
                selected,
                AssetRequest {
                    key: &key,
                    item,
                    gold,
                    cost,
                    reserve: false,
                    now: context.now,
                },
            )?;
            if context.asset_store_ok
                && let Some(asset) = out.asset_candidate.as_ref()
            {
                let row = asset.character.clone();
                let globals = asset.globals.clone();
                apply(snapshot, &mut out, row, globals)?;
                saved = true;
            }
            if !saved && !paid {
                out.reserve_candidate = proposal(
                    snapshot,
                    selected,
                    AssetRequest {
                        key: &key,
                        item,
                        gold,
                        cost: 0,
                        reserve: true,
                        now: context.now,
                    },
                )?;
                if context.reserve_store_ok
                    && let Some(asset) = out.reserve_candidate.as_ref()
                {
                    let row = asset.character.clone();
                    let globals = asset.globals.clone();
                    apply(snapshot, &mut out, row, globals)?;
                    saved = true;
                }
            }
        }
        if !saved {
            if !paid {
                out.cards.auto_card_due_ticks = context
                    .now_ticks
                    .checked_add(50_000_000)
                    .ok_or_else(invalid)?;
            }
            out.packets.push(packet(1, 71, card_rejection(22)));
            return Ok(out.synchronized());
        }
        if paid {
            out.cards.paid_card_index = card;
            out.cards.paid_card_revealed = true;
            out.cards
                .round
                .as_mut()
                .ok_or_else(invalid)?
                .paid_owners
                .insert(card, 0);
        } else {
            out.cards.free_card_index = card;
            out.cards.free_card_claimed = true;
            out.cards.auto_card_due_ticks = 0;
            out.cards
                .round
                .as_mut()
                .ok_or_else(invalid)?
                .free_owners
                .insert(card, 0);
            if with_mail {
                deliver(snapshot, &mut out, context)?;
            }
        }
        let source = inventory_view(snapshot, &out.character, context.now)?;
        let rows = crate::tutorial_flags::inventory(&source.state()?, context.now);
        let granted = rows
            .into_iter()
            .filter(|r| !before.contains(r))
            .collect::<Vec<_>>();
        if paid && !granted.iter().any(|r| r.1 == i64::from(item)) {
            return Err(invalid());
        }
        for (slot, item, count) in granted {
            let durability = if let Some(rule) = catalog()?.items.iter().find(|r| r.item == item) {
                rule.durability
            } else {
                crate::repair_catalog::max_durability(item as u32)?
            };
            out.packets.push(packet(
                0,
                14,
                item_update(&out.character.state()?, slot, item, count, durability)?,
            ));
        }
        out.packets.push(gold_packet(&out.character)?);
    }
    let round = out.cards.round.as_mut().ok_or_else(invalid)?;
    out.packets
        .push(packet(1, 71, card_owners(round, Some(selected.id))));
    round
        .published_free
        .entry(selected.id)
        .or_default()
        .extend(round.free_owners.keys());
    round
        .published_paid
        .entry(selected.id)
        .or_default()
        .extend(round.paid_owners.keys());
    Ok(out.synchronized())
}

pub struct CardActionPlan {
    pub grant: CardClaimPlan,
    pub attempted: bool,
    pub claim_succeeded: bool,
    /// Generic ordinary C72 ACK is followed by the original C42 teardown.
    pub town_exit_requested: bool,
}
impl CardActionPlan {
    fn synchronized(mut self) -> Self {
        self.grant = self.grant.synchronized();
        self
    }
}
fn random_free(
    snapshot: &NativeAccountSnapshot,
    selected: &CharacterRecord,
    context: &CardClaimContext<'_>,
    random: &mut impl crate::ordinary3_combat::LootRandom,
    with_mail: bool,
) -> Result<(CardClaimPlan, bool), StoreError> {
    let round = context.cards.round.as_ref().ok_or_else(invalid)?;
    let available = (0..4)
        .filter(|card| !round.free_owners.contains_key(card))
        .collect::<Vec<_>>();
    if available.is_empty() {
        return Ok((unchanged(snapshot, selected, context)?, false));
    }
    let draw = random.draw(
        crate::ordinary3_combat::DrawKind::NextMax,
        0,
        available.len() as i64,
    )?;
    let card = *available
        .get(usize::try_from(draw).map_err(|_| invalid())?)
        .ok_or_else(invalid)?;
    let mut plan = plan71_stage(snapshot, selected, &[card as u8], context, with_mail)?;
    let success = plan.cards.free_card_claimed && plan.cards.free_card_index == card;
    if !success {
        // Private ClaimFreeCard returns false; only its caller owns a failure
        // ACK. Automatic and exit helpers emit none, C72 emits its own format.
        plan.packets.retain(|p| !(p.class == 1 && p.opcode == 71));
    }
    Ok((plan, success))
}
/// Original automatic idle edge. The poll timestamp controls readiness; the
/// real command clock in context controls failed-save retry dates and mail.
pub fn plan_automatic(
    snapshot: &NativeAccountSnapshot,
    selected: &CharacterRecord,
    context: &CardClaimContext<'_>,
    poll_ticks: i64,
    random: &mut impl crate::ordinary3_combat::LootRandom,
) -> Result<CardActionPlan, StoreError> {
    automatic_stage(snapshot, selected, context, poll_ticks, random, true)
}
fn automatic_stage(
    snapshot: &NativeAccountSnapshot,
    selected: &CharacterRecord,
    context: &CardClaimContext<'_>,
    poll_ticks: i64,
    random: &mut impl crate::ordinary3_combat::LootRandom,
    with_mail: bool,
) -> Result<CardActionPlan, StoreError> {
    let empty = unchanged(snapshot, selected, context)?;
    let due = context
        .cards
        .round
        .as_ref()
        .map_or(context.cards.auto_card_due_ticks, |r| r.deadline_ticks);
    if !context.current_owner
        || due == 0
        || poll_ticks < due
        || context.runtime.phase != "Dungeon"
        || !context.runtime.settlement_published
        || !context.cards.card_layout_ready
        || context.cards.free_card_index >= 0
        || context.cards.auto_card_due_ticks == 0
        || poll_ticks < context.cards.auto_card_due_ticks
    {
        return Ok(CardActionPlan {
            grant: empty,
            attempted: false,
            claim_succeeded: false,
            town_exit_requested: false,
        });
    }
    if !claim_route(context.runtime, selected)? {
        return Err(invalid());
    }
    let (grant, success) = random_free(snapshot, selected, context, random, with_mail)?;
    Ok(CardActionPlan {
        grant,
        attempted: true,
        claim_succeeded: success,
        town_exit_requested: false,
    })
}
pub fn next_automatic_wait_millis(
    runtime: &RoomRuntime,
    cards: &OrdinaryCardState,
    now_ticks: i64,
) -> Option<u64> {
    let due = cards
        .round
        .as_ref()
        .map_or(cards.auto_card_due_ticks, |r| r.deadline_ticks);
    if due == 0
        || runtime.phase != "Dungeon"
        || !runtime.settlement_published
        || !cards.card_layout_ready
        || cards.free_card_index >= 0
        || cards.auto_card_due_ticks == 0
    {
        return None;
    }
    let remaining = due
        .max(cards.auto_card_due_ticks)
        .saturating_sub(now_ticks)
        .max(0);
    Some((remaining as u64).saturating_add(9999) / 10000)
}
/// Original ClaimFreeCardOnExitAsync: failed free assets do not manufacture a
/// C42 failure. The caller continues the original town transition afterwards.
pub fn plan_exit_free(
    snapshot: &NativeAccountSnapshot,
    selected: &CharacterRecord,
    context: &CardClaimContext<'_>,
    random: &mut impl crate::ordinary3_combat::LootRandom,
) -> Result<CardActionPlan, StoreError> {
    exit_stage(snapshot, selected, context, random, true)
}
fn exit_stage(
    snapshot: &NativeAccountSnapshot,
    selected: &CharacterRecord,
    context: &CardClaimContext<'_>,
    random: &mut impl crate::ordinary3_combat::LootRandom,
    with_mail: bool,
) -> Result<CardActionPlan, StoreError> {
    let empty = unchanged(snapshot, selected, context)?;
    if !context.current_owner
        || context.cards.free_card_index >= 0
        || !context.runtime.settlement_published
        || context.runtime.phase != "Dungeon"
        || context.cards.card_equipment == 0
    {
        return Ok(CardActionPlan {
            grant: empty,
            attempted: false,
            claim_succeeded: false,
            town_exit_requested: false,
        });
    }
    if !claim_route(context.runtime, selected)? {
        return Err(invalid());
    }
    let mut cards = context.cards.clone();
    cards.card_layout_ready = true;
    let configured = CardClaimContext {
        runtime: context.runtime,
        cards: &cards,
        current_owner: context.current_owner,
        now: context.now,
        now_ticks: context.now_ticks,
        mailbox: context.mailbox,
        persisted_mailbox: context.persisted_mailbox,
        asset_store_ok: context.asset_store_ok,
        reserve_store_ok: context.reserve_store_ok,
        mail_store_ok: context.mail_store_ok,
        confirm_store_ok: context.confirm_store_ok,
    };
    let (grant, success) = random_free(snapshot, selected, &configured, random, with_mail)?;
    Ok(CardActionPlan {
        grant,
        attempted: true,
        claim_succeeded: success,
        town_exit_requested: false,
    })
}
pub fn plan72(
    snapshot: &NativeAccountSnapshot,
    selected: &CharacterRecord,
    body: &[u8],
    context: &CardClaimContext<'_>,
    random: &mut impl crate::ordinary3_combat::LootRandom,
) -> Result<CardActionPlan, StoreError> {
    choice_stage(snapshot, selected, body, context, random, true)
}
fn choice_stage(
    snapshot: &NativeAccountSnapshot,
    selected: &CharacterRecord,
    body: &[u8],
    context: &CardClaimContext<'_>,
    random: &mut impl crate::ordinary3_combat::LootRandom,
    with_mail: bool,
) -> Result<CardActionPlan, StoreError> {
    let mut out = CardActionPlan {
        grant: unchanged(snapshot, selected, context)?,
        attempted: false,
        claim_succeeded: false,
        town_exit_requested: false,
    };
    if !context.current_owner {
        out.grant.packets.push(packet(1, 72, vec![0, 20, 0]));
        return Ok(out.synchronized());
    }
    if !claim_route(context.runtime, selected)? {
        return Err(invalid());
    }
    if context.runtime.settlement_published
        && context.cards.card_layout_ready
        && context.runtime.phase == "Dungeon"
        && !context.cards.free_card_claimed
    {
        let (grant, success) = random_free(snapshot, selected, context, random, with_mail)?;
        out.grant = grant;
        out.attempted = true;
        out.claim_succeeded = success;
        if !success {
            out.grant.packets.push(packet(
                1,
                72,
                vec![0, 22, 0, body.get(1).copied().unwrap_or(0)],
            ));
            return Ok(out.synchronized());
        }
    }
    let valid = matches!(body.len(), 2 | 3)
        && matches!(body[0], 1 | 2)
        && body[1] <= 3
        && (body[0] != 2 || body.len() == 3 && body[2] == 1);
    if !out.grant.runtime.settlement_published
        || !out.grant.cards.free_card_claimed
        || out.grant.runtime.phase != "Dungeon"
        || !valid
    {
        return Ok(out.synchronized());
    }
    out.grant
        .packets
        .push(packet(1, 72, vec![1, body[0], body[1]]));
    out.town_exit_requested = body[0] == 1;
    Ok(out.synchronized())
}

#[derive(Clone, Copy)]
pub(crate) enum CardAssetAction {
    Claim,
    Choice,
    Automatic(i64),
    Exit,
}
/// Original card core up to its independent delivery stage. Generated packets
/// are held by the service until mail/confirm have completed; owner publication
/// sets are adopted only after their actual successful ACK write.
pub(crate) fn plan_assets(
    snapshot: &NativeAccountSnapshot,
    selected: &CharacterRecord,
    body: &[u8],
    context: &CardClaimContext<'_>,
    action: CardAssetAction,
    random: &mut impl crate::ordinary3_combat::LootRandom,
) -> Result<CardActionPlan, StoreError> {
    match action {
        CardAssetAction::Claim => {
            let grant = plan71_stage(snapshot, selected, body, context, false)?;
            let claim_succeeded = grant.cards.free_card_claimed;
            Ok(CardActionPlan {
                grant,
                attempted: false,
                claim_succeeded,
                town_exit_requested: false,
            })
        }
        CardAssetAction::Choice => choice_stage(snapshot, selected, body, context, random, false),
        CardAssetAction::Automatic(poll) => {
            automatic_stage(snapshot, selected, context, poll, random, false)
        }
        CardAssetAction::Exit => exit_stage(snapshot, selected, context, random, false),
    }
}

pub(crate) struct CardMailEntry {
    pub marker: String,
    pub document: Option<Value>,
    pub failed_cache: Value,
}
pub(crate) fn mail_entry(
    row: &CharacterRecord,
    key: &str,
    item: &Value,
    document: &Value,
    now: i64,
) -> Result<Option<CardMailEntry>, StoreError> {
    let state = row.state()?;
    if !key.starts_with("card:")
        || state
            .get("dungeon_reward_receipts")
            .and_then(|v| v.get(key))
            .and_then(Value::as_bool)
            != Some(true)
    {
        return Ok(None);
    }
    let item = item
        .as_u64()
        .and_then(|v| u32::try_from(v).ok())
        .ok_or_else(invalid)?;
    if !catalog()?.items.iter().any(|r| r.item == i64::from(item)) {
        return Err(invalid());
    }
    let marker = format!("{}/{}/{key}", row.account_id, row.id);
    let mut next = document.clone();
    let markers = next
        .get_mut("StoryCardDeliveries")
        .and_then(Value::as_array_mut)
        .ok_or_else(invalid)?;
    if markers.iter().any(|v| v.as_str() == Some(&marker)) {
        return Ok(Some(CardMailEntry {
            marker,
            document: None,
            failed_cache: next,
        }));
    }
    markers.push(json!(marker));
    new_mail(&mut next, row, item, now)?;
    let mut failed_cache = next.clone();
    failed_cache
        .get_mut("Mails")
        .and_then(Value::as_array_mut)
        .ok_or_else(invalid)?
        .pop();
    failed_cache
        .get_mut("StoryCardDeliveries")
        .and_then(Value::as_array_mut)
        .ok_or_else(invalid)?
        .retain(|v| v.as_str() != Some(&marker));
    Ok(Some(CardMailEntry {
        marker,
        document: Some(next),
        failed_cache,
    }))
}
pub(crate) fn unread_mail(
    document: &Value,
    row: &CharacterRecord,
    now: i64,
) -> Result<EntryPacket, StoreError> {
    let unread = document
        .get("Mails")
        .and_then(Value::as_array)
        .ok_or_else(invalid)?
        .iter()
        .filter(|m| {
            m.get("Read").and_then(Value::as_bool) != Some(true)
                && m.get("ToCharId").and_then(Value::as_u64) == Some(u64::from(row.id))
                && m.get("ToAccount")
                    .and_then(Value::as_str)
                    .is_none_or(|v| v.is_empty() || v == row.account_id)
                && m.get("ExpiresAt")
                    .and_then(Value::as_i64)
                    .is_some_and(|end| end > now)
        })
        .count()
        .min(usize::from(u16::MAX));
    Ok(packet(0, 99, (unread as u16).to_le_bytes().to_vec()))
}

#[cfg(test)]
mod synthetic_receipt_state_test {
    use super::receipt_state;
    use serde_json::json;

    #[test]
    fn repeated_receipt_confirmation_preserves_unrelated_state() {
        let initial = json!({
            "unrelated": {"value": 42},
            "dungeon_reward_receipts": {"synthetic-first": true}
        });
        let reserved = receipt_state(initial, "synthetic-second", true).unwrap();
        let confirmed = receipt_state(reserved.clone(), "synthetic-second", false).unwrap();
        assert_eq!(reserved, confirmed);
        assert_eq!(
            confirmed,
            json!({
                "unrelated": {"value": 42},
                "dungeon_reward_receipts": {
                    "synthetic-first": true,
                    "synthetic-second": true
                }
            })
        );
    }

    #[test]
    fn missing_or_null_receipt_container_starts_empty() {
        for initial in [
            json!({"unrelated": 3}),
            json!({"unrelated": 3, "dungeon_reward_receipts": null}),
        ] {
            let reserved = receipt_state(initial, "synthetic-only", true).unwrap();
            assert_eq!(
                reserved,
                json!({
                    "unrelated": 3,
                    "dungeon_reward_receipts": {"synthetic-only": true}
                })
            );
        }
    }

    #[test]
    fn malformed_receipt_container_rejects_reservation() {
        for malformed in [json!([]), json!("invalid"), json!(4), json!(false)] {
            let initial = json!({
                "unrelated": 9,
                "dungeon_reward_receipts": malformed
            });
            assert!(receipt_state(initial.clone(), "synthetic-only", true).is_err());
            assert_ne!(initial["dungeon_reward_receipts"], json!({}));
        }
    }
}

#[cfg(test)]
mod synthetic_mail_boundary_test {
    use super::{mail_entry, unread_mail};
    use crate::store::{CharacterRecord, StoreError};
    use serde_json::{Value, json};
    use std::collections::BTreeMap;

    fn synthetic_character(state: Value) -> CharacterRecord {
        CharacterRecord {
            id: 1,
            account_id: "synthetic-account".into(),
            slot: 0,
            name: "Synthetic".into(),
            level: 1,
            job: 0,
            state_json: state.to_string(),
            favorite_slot: 0,
            other: BTreeMap::new(),
        }
    }

    #[test]
    fn unread_mail_excludes_other_recipients_and_expired_or_read_rows() {
        let row = synthetic_character(json!({}));
        let mail = json!({
            "Mails": [
                {"ToCharId": 1, "ToAccount": "synthetic-account", "Read": false, "ExpiresAt": 51},
                {"ToCharId": 1, "ToAccount": "synthetic-account", "Read": false, "ExpiresAt": 49},
                {"ToCharId": 1, "ToAccount": "synthetic-account", "Read": false, "ExpiresAt": 50},
                {"ToCharId": 1, "ToAccount": "synthetic-account", "Read": true, "ExpiresAt": 51},
                {"ToCharId": 2, "ToAccount": "synthetic-account", "Read": false, "ExpiresAt": 51},
                {"ToCharId": 1, "ToAccount": "synthetic-other", "Read": false, "ExpiresAt": 51},
                {"ToCharId": 1, "ToAccount": "synthetic-account", "Read": false}
            ]
        });
        let prior = mail.clone();
        let count = unread_mail(&mail, &row, 50).unwrap();
        assert_eq!(count.body, 1u16.to_le_bytes());
        assert_eq!(mail, prior);
        let expired = unread_mail(&mail, &row, 51).unwrap();
        assert_eq!(expired.body, 0u16.to_le_bytes());
    }

    #[test]
    fn malformed_mail_container_is_not_silently_normalized() {
        let row = synthetic_character(json!({}));
        for doc in [json!({}), json!({"Mails": {}}), json!({"Mails": null})] {
            assert!(matches!(
                unread_mail(&doc, &row, 0),
                Err(StoreError::InvalidRecord)
            ));
        }
    }

    #[test]
    fn missing_or_invalid_reservation_cannot_create_mail() {
        let document = json!({"Mails": [], "StoryCardDeliveries": [], "NextId": 1});
        let previous = document.clone();
        for state in [
            json!({}),
            json!({"dungeon_reward_receipts": {"card:synthetic": false}}),
            json!({"dungeon_reward_receipts": {"card:synthetic": "true"}}),
            json!({"dungeon_reward_receipts": {"card:other-synthetic": true}}),
        ] {
            let row = synthetic_character(state);
            assert!(
                mail_entry(&row, "card:synthetic", &Value::Null, &document, 0)
                    .unwrap()
                    .is_none()
            );
        }
        assert_eq!(document, previous);
    }
}

#[cfg(test)]
mod synthetic_card_timing_test {
    use super::next_automatic_wait_millis;
    use crate::{
        ordinary3_settlement::{OrdinaryCardRound, OrdinaryCardState},
        room_loading::RoomRuntime,
    };

    fn ready() -> (RoomRuntime, OrdinaryCardState) {
        (
            RoomRuntime {
                phase: "Dungeon".into(),
                settlement_published: true,
                ..RoomRuntime::default()
            },
            OrdinaryCardState {
                card_layout_ready: true,
                auto_card_due_ticks: 100_000,
                ..OrdinaryCardState::default()
            },
        )
    }

    #[test]
    fn scheduler_only_arms_for_current_ready_unclaimed_state() {
        let (runtime, cards) = ready();
        assert_eq!(next_automatic_wait_millis(&runtime, &cards, 0), Some(10));

        let mut wrong_phase = runtime.clone();
        wrong_phase.phase = "Town".into();
        assert_eq!(next_automatic_wait_millis(&wrong_phase, &cards, 0), None);
        let mut unpublished = runtime.clone();
        unpublished.settlement_published = false;
        assert_eq!(next_automatic_wait_millis(&unpublished, &cards, 0), None);

        for invalid in [
            OrdinaryCardState {
                card_layout_ready: false,
                ..cards.clone()
            },
            OrdinaryCardState {
                free_card_index: 0,
                ..cards.clone()
            },
            OrdinaryCardState {
                auto_card_due_ticks: 0,
                ..cards.clone()
            },
            OrdinaryCardState {
                round: Some(OrdinaryCardRound::default()),
                ..cards.clone()
            },
        ] {
            assert_eq!(next_automatic_wait_millis(&runtime, &invalid, 0), None);
        }
    }

    #[test]
    fn independent_deadlines_use_later_time_and_round_up() {
        let (runtime, mut cards) = ready();
        cards.round = Some(OrdinaryCardRound {
            deadline_ticks: 120_001,
            ..OrdinaryCardRound::default()
        });
        assert_eq!(
            next_automatic_wait_millis(&runtime, &cards, 100_000),
            Some(3)
        );
        assert_eq!(
            next_automatic_wait_millis(&runtime, &cards, 120_000),
            Some(1)
        );
        assert_eq!(
            next_automatic_wait_millis(&runtime, &cards, 120_001),
            Some(0)
        );
        assert_eq!(
            next_automatic_wait_millis(&runtime, &cards, 120_002),
            Some(0)
        );

        cards.round.as_mut().unwrap().deadline_ticks = 90_000;
        assert_eq!(
            next_automatic_wait_millis(&runtime, &cards, 99_999),
            Some(1)
        );
    }

    #[test]
    fn extreme_elapsed_time_saturates_without_wrapping() {
        let (runtime, mut cards) = ready();
        cards.auto_card_due_ticks = i64::MAX;
        let expected = (i64::MAX as u64).saturating_add(9_999) / 10_000;
        assert_eq!(
            next_automatic_wait_millis(&runtime, &cards, i64::MIN),
            Some(expected)
        );
    }
}
