//! Complete ordinary entry ordering from supported native character state. Each
//! dynamic body comes from the current owner snapshot, never a response trace.
use crate::{
    adventure::NativeAdventureProfile,
    adventure_account::{normalized_account, weekly_dungeons_body},
    arad_catalog::AradCatalog,
    arad_packets::AradOverview,
    arad_state::AradAccountState,
    challenges::ChallengeCatalog,
    character_options::character_options,
    elite::elite1762_body,
    entry_actor::{ActorContext, detailed_actor, scene_actor},
    entry_dungeons::{altar_counts, dazzlement_window, land_count, ozma_draft_body},
    entry_selection::ordinary_selection_bodies,
    entry_static::{TownLiteral, channel1_body, pc_room_buff_body, town86_body},
    festival::{NativeFestivalCatalog, abaddon_packets, dazzle_roster, grave_body},
    guild::{GuildRuntime, NativeGuildEntry},
    inventory::{arad_inventory_body, main_bag_body},
    mailbox::TownMailbox,
    pet_inventory::{pet_bag_body, pet_details_body, read_pets},
    quest_progress::{NativeQuestProgressCatalog, NativeQuestProgressView},
    quests::{NativeQuestCatalog, QuestEnvironment},
    skills::{NativeTpCatalog, skill19_body},
    skins::skin_packets_for,
    store::{CharacterRecord, NativeAccountSnapshot, StoreError},
    worn_inventory::ordinary_worn13_and_weapon14,
};
use base64::{Engine, engine::general_purpose::STANDARD};
use dof100_domain::FatigueDay;
use dof100_domain::native_encoded_name::{
    VERIFIED_NATIVE_NAME_PROFILE_ID, VerifiedNativeNameProfile,
};
use serde_json::Value;
use std::{collections::BTreeSet, sync::OnceLock};

pub struct EntryPacket {
    pub class: u8,
    pub opcode: u16,
    pub body: Vec<u8>,
    pub compressed: bool,
}
fn invalid() -> StoreError {
    StoreError::InvalidRecord
}
fn packet(opcode: u16, body: impl Into<Vec<u8>>) -> EntryPacket {
    EntryPacket {
        class: 0,
        opcode,
        body: body.into(),
        compressed: false,
    }
}
fn ordinary_career_count_packet(row: &CharacterRecord) -> Result<EntryPacket, StoreError> {
    Ok(packet(1141, crate::career_change::count1141(row)?))
}
pub(crate) fn activity_body(text: &str, short: bool) -> Result<Vec<u8>, StoreError> {
    let bytes = VerifiedNativeNameProfile::require(VERIFIED_NATIVE_NAME_PROFILE_ID)
        .map_err(|_| invalid())?
        .encode_text(text)
        .map_err(|_| invalid())?;
    if bytes.len() > 1000 {
        return Err(invalid());
    }
    let mut body = vec![if short { 3 } else { 2 }];
    body.extend((bytes.len() as u32).to_le_bytes());
    body.extend(bytes);
    Ok(body)
}
/// Conservative source-owned namespace. It includes every identifier-like
/// literal from the pinned source (not just direct JsonNode indexers), so
/// unsupported/deferred Source fields cannot masquerade as unknown extensions.
/// Computed root names retain their reviewed prefixes. Unknown values stay in
/// the physical JSON; this classification does not interpret, strip or rewrite them.
#[derive(serde::Deserialize)]
#[serde(rename_all = "PascalCase")]
struct ReservedCharacterKeys {
    schema: u32,
    source_commit: String,
    keys: Vec<String>,
    prefixes: Vec<String>,
}
fn reserved_character_key(name: &str) -> Result<bool, StoreError> {
    static CATALOG: OnceLock<Option<ReservedCharacterKeys>> = OnceLock::new();
    let catalog = CATALOG
        .get_or_init(|| {
            let parsed: ReservedCharacterKeys = serde_json::from_str(include_str!(
                "../resources/native-entry/character-reserved-keys.json"
            ))
            .ok()?;
            (parsed.schema == 1
                && parsed.source_commit == "68d38fbd5e2a26e6cbef6a500325a27299ddac1f"
                && parsed.keys.windows(2).all(|pair| pair[0] < pair[1])
                && parsed.prefixes.iter().all(|prefix| !prefix.is_empty()))
            .then_some(parsed)
        })
        .as_ref()
        .ok_or_else(invalid)?;
    Ok(catalog
        .keys
        .binary_search_by(|key| key.as_str().cmp(name))
        .is_ok()
        || catalog
            .prefixes
            .iter()
            .any(|prefix| name.starts_with(prefix)))
}
pub fn validate_ordinary_entry_character(row: &CharacterRecord) -> Result<(), StoreError> {
    let state = row.state()?;
    // Deferred systems must never be represented by empty inventory or receipts.
    const KNOWN: &[&str] = &[
        "dungeon_reward_receipts",
        "job",
        "grow_type",
        "low_level_career_changes", // Original implemented C777 price count.
        "level",
        "town_id",
        "area_id",
        "pos_x",
        "pos_y",
        "exp",
        "gold",
        "cera",
        "fatigue",
        "fatigue_limit",
        "fatigue_day",
        "tutorial_finished",
        "watched_cutscenes",
        "accepted_quests",
        "completed_quests",
        "skills",
        "sp_spent",
        "equipment",
        "inventory",
        "avatar_inventory",
        "inventory_expansion_stage",
        "personal_cargo_expansion_stage",
        "created",
        "gm_sp",
        "gm_tp",
        "tp_spent",
        "ex_equip_slot_stat",
        "skill_commands",
        "npc_quest_ready",
        "epic_hunt_counts",
        "quest_clear_counts",
        "wisdom_map_ready",
        "quest_hunt_ready",
        "story_map_ready",
        "story_books",
        "faction_choice",
        "faction_question_answers",
        "quest_airship_used",
        "solo_duel_grade",
        "solo_duel_drills",
        "solo_duel_wins",
        "duel_4745",
        "quest_last_clear_day",
        "quest_reward_receipts",
        "title_actions", // C483 and native title progress share this durable counter.
        "quest_daily_day",
        "altar_entry_day",
        "infinite_altar_entries",
        "ultimate_altar_entries",
        "lost_land_day",
        "tower_dazzlement",
        "level100_highest_mail_sent",
        "mail_receipts",
        "ozma_compound_v1",
        "expert_job", // N205 and the profession scene are real saved state.
        "equipment_lock",
        "inventory_locks",
        "sort_lock",
        "worn_avatars",
        "avatar_dyes",
        "avatar_locks", // Historical avatar-slot locks constrain dye and related operations.
        "avatar_expansion_stage",
        "pet_inventory",
        "pet_supply_until",
        "pet_quest_serial", // validated persisted native pet task-instance bindings
        "jade_inventory",   // existing known raw153 rows, read-only projection
        "miang_compasses",  // existing source-known compass rows, display only
        "inform_notice_2nd", // existing role-owned informational notice markers
        "watcher_gauge",    // bounded original persisted balance, display only
        "unsealed",
        "durability",
        "equipment_craft",
        "change_ability",
        "medal_inventory",
        "talisman_inventory",
        "worn_talisman",
        "personal_cargo_items",
        "adventure_item_expiry",
        "spirit_stone_cargo_week",
        "raid_ticket_cargo_week",
        "pc_room_cargo_day",
        "special_item_cargo_week",
        "monday_shop_cargo_week",
        "cash_item_cargo_month",
        "spirit_stone_inventory_week",
        "raid_ticket_inventory_week",
        "pc_room_inventory_day",
        "special_item_inventory_week",
        "monday_shop_inventory_week",
        "cash_item_inventory_month",
        "town_rest_seconds",
        // Source keeps arbitrary saved values; TownResume.Read decides whether
        // an object can restore a public location after ordinary C4 admission.
        "last_public_town",
        "pending_story_card_mail",
        "collect_box",
        "mood_id",
        "name_tag",         // validated existing timed decoration; display only
        "skin_choices_cn",  // source categories 0–4, checked below
        "character_rename", // ordinary validated, durable C135 state
        "earring_trade_day",
        "earring_trade_count",
        "terranium_sale_count",
        // Original N733 is a complete, read-only per-character projection.
        "npc_favor_cn",
        "epic_production",
        "role_friends", // validated durable per-role friend IDs
    ];
    crate::epic_liquid::validate_row(row)?;
    crate::character_rename::validate_archive(&state)?;
    if !crate::entry_actor::valid_name_tag_archive(&state) {
        return Err(invalid());
    }
    crate::pet_moves::validate_pet_quest_serial(&state)?;
    let _ = crate::pet_moves::existing_jades(&state)?;
    let _ = crate::compass_display::body(&state)?;
    let _ = crate::second_notice::body(&state)?;
    if crate::watcher_balance::read(&state).is_none() {
        return Err(invalid());
    }
    crate::role_friends::ids(row)?;
    if !crate::skins::known_role_choices(&state) || !(1..=100).contains(&row.level) || row.job > 15
    {
        return Err(invalid());
    }
    for key in state.as_object().ok_or_else(invalid)?.keys() {
        if key == "potion_cooldowns" {
            // Only the exact retained ordinary kept-potion ledger proven by
            // the fixed source lifecycle. This read-only admission neither
            // writes a timer nor authorizes a use.
            if !crate::ordinary_kept_potion::retained_archive(&state) {
                return Err(invalid());
            }
            continue;
        }
        if key == "gm_room_fatigue" {
            // ApplyRoomAndDiamond already implements this ledger and the
            // independent Perks save can write it before C4 ACK. Admit only
            // the numeric shape that method actually produces.
            let ledger = state[key].as_object().ok_or_else(invalid)?;
            let in_range = |field: &str, max: i64| {
                ledger
                    .get(field)
                    .and_then(serde_json::Value::as_i64)
                    .is_some_and(|value| (0..=max).contains(&value))
            };
            if !in_range("extra", 156)
                || !in_range("baseLeft", 65535)
                || (ledger.contains_key("spentAboveLimit")
                    && !in_range("spentAboveLimit", i64::from(i32::MAX)))
                || ledger.keys().any(|field| {
                    !matches!(field.as_str(), "extra" | "baseLeft" | "spentAboveLimit")
                })
            {
                return Err(invalid());
            }
            continue;
        }
        if key == "story3147_abandoned_visits" {
            if !crate::story3147_abandoned::reselect_archive_observed(row)? {
                return Err(invalid());
            }
            continue;
        }
        if key == "pending_story_cards" {
            // Exact original 3150 current pending owner reservation. This
            // admission is read-only; TownBurst performs its own real CAS.
            if !crate::story3150_settlement::valid_pending_card_archive(row)? {
                return Err(invalid());
            }
            continue;
        }
        if key == "story_clear_entry" {
            // Only the supported ordinary story consumed-card archives can
            // be displayed on a legitimate subsequent selection. Selection
            // grants no settlement authority; exact pending 3150 recovery is
            // its own source TownBurst owner transaction.
            if crate::story3145_exit::validate_reselect_archive(row).is_err()
                && !crate::story3146_archive::reselect_archive_observed(
                    &row.state()?,
                    row.job,
                    row.level,
                )
                && !crate::story3147_archive::reselect_archive_observed(
                    &row.state()?,
                    row.job,
                    row.level,
                )
                && !crate::story3147_abandoned::reselect_archive_observed(row)?
                && !crate::story3148_entry::reselect_archive_observed(
                    &row.state()?,
                    row.job,
                    row.level,
                )
                && !crate::story3148_archive::reselect_archive_observed(
                    &row.state()?,
                    row.job,
                    row.level,
                )
                && !crate::story3149_entry::reselect_archive_observed(
                    &row.state()?,
                    row.job,
                    row.level,
                )
                && !crate::story3149_archive::reselect_archive_observed(
                    &row.state()?,
                    row.job,
                    row.level,
                )
                && !crate::story3149_archive::next_3150_reselect_archive_observed(
                    &state, row.job, row.level,
                )
                && !crate::story3150_archive::reselect_archive_observed(&state, row.job, row.level)
                && !crate::story3150_archive::continued(&state, row.job, row.level)
                && !crate::story3150_archive::next_3151_reselect_archive_observed(
                    &state, row.job, row.level,
                )
            {
                return Err(invalid());
            }
            continue;
        }
        if key == "airship_used_at_ms" {
            // The verified ordinary current-owner boarding route writes
            // this original typed durable stamp. Recognize its retained
            // physical archive only; C4 authenticates ownership elsewhere
            // and never evaluates or resets the item's use cooldown.
            if !crate::game::mia_boarding_delivery::reselect_archive(row, &state) {
                return Err(invalid());
            }
            continue;
        }
        if !KNOWN.contains(&key.as_str()) && reserved_character_key(key)? {
            return Err(invalid());
        }
    }
    Ok(())
}
/// Opt-in admission used only after the caller applies the source selection
/// mutators and their individual CommitCharacterState switch projections.
pub fn validate_ordinary_entry_character_with_switch(
    row: &CharacterRecord,
) -> Result<(), StoreError> {
    let mut view = row.clone();
    let mut state = row.state()?;
    state
        .as_object_mut()
        .ok_or_else(invalid)?
        .remove("skill_switch_cn");
    view.state_json = state.to_string();
    validate_ordinary_entry_character(&view)
}
pub(crate) fn pristine_account(snapshot: &NativeAccountSnapshot) -> Result<(), StoreError> {
    for key in ["DevilServices", "BattlePass", "BladeSong", "RubyChests"] {
        if snapshot
            .globals
            .get(key)
            .and_then(|v| v.get(&snapshot.account.id))
            .is_some_and(|v| !v.is_null())
        {
            return Err(invalid());
        }
    }
    Ok(())
}
/// Fixed closed-activity C4 only. Other deferred owner systems retain the
/// original guard, and this reads rather than normalizes the saved pass.
pub fn retained_closed_pass_account(snapshot: &NativeAccountSnapshot) -> Result<(), StoreError> {
    for key in ["DevilServices", "BattlePass", "BladeSong", "RubyChests"] {
        if let Some(value) = snapshot
            .globals
            .get(key)
            .and_then(|book| book.get(&snapshot.account.id))
            .filter(|value| !value.is_null())
        {
            if key != "BattlePass" {
                return Err(invalid());
            }
            crate::growth_equip_ticket::pass::retained_closed_ledger(value, &snapshot.account.id)?;
        }
    }
    Ok(())
}
/// Exact read-only ordinary packet getter shape. Never establishes selection authority.
pub(crate) fn growth_welcome_packet_account(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
) -> Result<(), StoreError> {
    let owner = &row.account_id;
    let state = row.state()?;
    if owner.is_empty()
        || snapshot.account.id != *owner
        || snapshot.characters.as_slice() != std::slice::from_ref(row)
        || row.id == 0
        || row.slot != 0
        || !crate::growth_welcome_first::welcome_role(row)
        || row.job != 2
        || state.get("blade_song").is_some()
        || state.get("cera").is_some_and(|v| v.as_i64() != Some(0))
    {
        return Err(invalid());
    }
    for key in ["DevilServices", "BattlePass", "RubyChests"] {
        if snapshot
            .globals
            .get(key)
            .and_then(|v| v.get(owner))
            .is_some_and(|v| !v.is_null())
        {
            return Err(invalid());
        }
    }
    let blade = snapshot
        .globals
        .get("BladeSong")
        .and_then(Value::as_object)
        .ok_or_else(invalid)?;
    let saved = blade
        .get(owner)
        .filter(|_| blade.len() == 1)
        .ok_or_else(invalid)?;
    let registered = saved
        .get("RegisteredAt")
        .and_then(Value::as_i64)
        .filter(|v| *v > 0)
        .ok_or_else(invalid)?;
    let revision = saved
        .get("Revision")
        .and_then(Value::as_i64)
        .ok_or_else(invalid)?;
    if crate::growth_welcome_first::admission::expected_registration_for_row(
        row, registered, revision,
    )
    .as_ref()
        != Some(saved)
    {
        return Err(invalid());
    }
    let cera = snapshot
        .globals
        .get("AccountCera")
        .and_then(Value::as_object)
        .ok_or_else(invalid)?;
    let adv = snapshot
        .globals
        .get("AdventureAccounts")
        .and_then(Value::as_object)
        .ok_or_else(invalid)?;
    let own_adv = adv
        .get(owner)
        .filter(|_| adv.len() == 1)
        .ok_or_else(invalid)?;
    let day = crate::journey::service_day(registered)?;
    if cera.len() != 1
        || cera.get(owner).and_then(Value::as_i64) != Some(0)
        || own_adv.get("LoginDay").and_then(Value::as_i64) != Some(i64::from(day))
        || own_adv.get("LoginDays").and_then(Value::as_i64) != Some(1)
    {
        return Err(invalid());
    }
    Ok(())
}
fn fresh_reward_counts() -> Result<Vec<u8>, StoreError> {
    let original = include_bytes!("../resources/native-entry/ExitOp1734.bin");
    let mut rows = original[1..]
        .chunks_exact(5)
        .map(|r| {
            (
                u32::from_le_bytes(r[..4].try_into().expect("four bytes")),
                r[4],
            )
        })
        .collect::<Vec<_>>();
    if rows.len() != usize::from(original[0]) {
        return Err(invalid());
    }
    // Original OculusRules mode order, then Exile and BlackCrow keys.
    for id in [
        100000007, 400000389, 100002669, 100000213, 100002668, 100000386, 100000381, 100000522,
        100000523, 100000524, 100000525, 100000521, 100000526, 100000527, 100002663,
    ] {
        if let Some(row) = rows.iter_mut().find(|r| r.0 == id) {
            row.1 = 1;
        } else {
            rows.push((id, 1));
        }
    }
    let mut out = vec![u8::try_from(rows.len()).map_err(|_| invalid())?];
    for (id, count) in rows {
        out.extend(id.to_le_bytes());
        out.push(count);
    }
    Ok(out)
}
pub fn ordinary_entry_packets(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    now: i64,
    legacy_room: bool,
    account_options_due: bool,
    mailbox: &TownMailbox,
) -> Result<Vec<EntryPacket>, StoreError> {
    let guild = NativeGuildEntry::prepare(
        &snapshot.globals,
        row,
        &snapshot.characters,
        now,
        &GuildRuntime::default(),
    )?;
    ordinary_entry_packets_with_guild(
        snapshot,
        row,
        now,
        legacy_room,
        account_options_due,
        mailbox,
        guild,
    )
}
/// Complete town packets for the independently verified switch-capable path.
/// The original default entry guard stays closed until its store integration
/// selects this API. No physical field is removed by this packet-only view.
pub fn ordinary_entry_packets_with_switch(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    now: i64,
    legacy_room: bool,
    account_options_due: bool,
    mailbox: &TownMailbox,
) -> Result<Vec<EntryPacket>, StoreError> {
    let guild = NativeGuildEntry::prepare(
        &snapshot.globals,
        row,
        &snapshot.characters,
        now,
        &GuildRuntime::default(),
    )?;
    ordinary_entry_packets_with_switch_guild(
        snapshot,
        row,
        now,
        legacy_room,
        account_options_due,
        mailbox,
        guild,
    )
}
pub(crate) fn ordinary_entry_packets_with_switch_guild(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    now: i64,
    legacy_room: bool,
    account_options_due: bool,
    mailbox: &TownMailbox,
    guild: NativeGuildEntry,
) -> Result<Vec<EntryPacket>, StoreError> {
    switch_guild_packets(
        snapshot,
        row,
        now,
        (legacy_room, account_options_due),
        mailbox,
        guild,
        false,
    )
}
pub(crate) fn source_entry_packets_with_switch_guild(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    now: i64,
    legacy_room: bool,
    account_options_due: bool,
    mailbox: &TownMailbox,
    guild: NativeGuildEntry,
) -> Result<Vec<EntryPacket>, StoreError> {
    switch_guild_packets(
        snapshot,
        row,
        now,
        (legacy_room, account_options_due),
        mailbox,
        guild,
        true,
    )
}
fn switch_guild_packets(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    now: i64,
    flags: (bool, bool),
    mailbox: &TownMailbox,
    guild: NativeGuildEntry,
    source_getters: bool,
) -> Result<Vec<EntryPacket>, StoreError> {
    let (legacy_room, account_options_due) = flags;
    validate_ordinary_entry_character_with_switch(row)?;
    if row.account_id != snapshot.account.id
        || !snapshot.characters.iter().any(|stored| stored == row)
    {
        return Err(invalid());
    }
    let mut view = row.clone();
    let mut state = row.state()?;
    state
        .as_object_mut()
        .ok_or_else(invalid)?
        .remove("skill_switch_cn");
    view.state_json = state.to_string();
    let mut projected = NativeAccountSnapshot {
        revision: snapshot.revision,
        account: snapshot.account.clone(),
        globals: snapshot.globals.clone(),
        characters: snapshot.characters.clone(),
    };
    for stored in &mut projected.characters {
        if stored.id == row.id && stored.account_id == row.account_id {
            *stored = view.clone();
        }
    }
    let mut out = guild_packets(
        &projected,
        &view,
        now,
        (legacy_room, account_options_due),
        mailbox,
        guild,
        source_getters,
    )?;
    let premium = crate::premium_state::PremiumView::read(&snapshot.globals, &row.account_id)?;
    let loadout = crate::skill_switch_projection::active_switch(row, now, premium.active(22, now))?;
    let switch = out
        .iter_mut()
        .find(|packet| packet.class == 0 && packet.opcode == 1361)
        .ok_or_else(invalid)?;
    switch.body = crate::skill_switch_projection::inventory_body(&loadout)?;
    if crate::skill_switch_projection::wears_learned_light_sword(row, now)? {
        let skill = out
            .iter()
            .position(|packet| packet.class == 0 && packet.opcode == 19)
            .ok_or_else(invalid)?;
        let packet = out.remove(skill);
        let anchor = out
            .iter()
            .position(|packet| packet.class == 0 && packet.opcode == 1437)
            .ok_or_else(invalid)?;
        let actor = out
            .iter()
            .enumerate()
            .skip(anchor + 1)
            .find(|(_, packet)| packet.class == 0 && packet.opcode == 2)
            .map(|(index, _)| index)
            .ok_or_else(invalid)?;
        out.insert(actor, packet);
    }
    Ok(out)
}
pub(crate) fn ordinary_entry_packets_with_guild(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    now: i64,
    legacy_room: bool,
    account_options_due: bool,
    mailbox: &TownMailbox,
    guild: NativeGuildEntry,
) -> Result<Vec<EntryPacket>, StoreError> {
    guild_packets(
        snapshot,
        row,
        now,
        (legacy_room, account_options_due),
        mailbox,
        guild,
        false,
    )
}
fn guild_packets(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    now: i64,
    flags: (bool, bool),
    mailbox: &TownMailbox,
    guild: NativeGuildEntry,
    source_getters: bool,
) -> Result<Vec<EntryPacket>, StoreError> {
    let (legacy_room, account_options_due) = flags;
    validate_ordinary_entry_character(row)?;
    if source_getters {
        if retained_closed_pass_account(snapshot).is_err() {
            growth_welcome_packet_account(snapshot, row)?;
        }
    } else {
        pristine_account(snapshot)?;
    }
    if row.account_id != snapshot.account.id || !snapshot.characters.iter().any(|r| r == row) {
        return Err(invalid());
    }
    let profile = NativeAdventureProfile::from_snapshot(snapshot, now)?;
    let account = normalized_account(
        snapshot
            .globals
            .get("AdventureAccounts")
            .and_then(|v| v.get(&row.account_id)),
        now,
    )?;
    let catalog = AradCatalog::pinned()?;
    let challenge = ChallengeCatalog::pinned()?;
    if challenge.has_unclaimed_awards(&account)? {
        return Err(invalid());
    }
    let arad = AradAccountState::read_native(account["AradState"].as_str())?;
    let coins = account["Coins"]
        .as_i64()
        .and_then(|v| i32::try_from(v).ok())
        .ok_or_else(invalid)?;
    let today = i32::try_from(FatigueDay::from_unix_seconds(now).ordinal() + 719_162)
        .map_err(|_| invalid())?;
    let overview = AradOverview {
        state: &arad,
        characters: &snapshot.characters,
        team_level: i32::from(profile.level),
        team_coins: coins,
        today,
        region: 0,
    }
    .initial_notifications(catalog)?;
    let location = if source_getters {
        crate::entry_selection::source_getter_selection_bodies(row, now, legacy_room)?
    } else {
        ordinary_selection_bodies(row, now, legacy_room)?
    };
    let premium = crate::premium_state::PremiumView::read(&snapshot.globals, &snapshot.account.id)?;
    let context = ActorContext {
        region: 99,
        channel: 14,
        adventure_name: &profile.name,
        adventure_level: profile.level,
        has_room: legacy_room,
        black_diamond: false,
        skill_contract: premium.skill_contract(now),
        speech_standing: crate::social_state::standing(
            &snapshot.globals,
            &snapshot.account.id,
            i32::from(row.id),
        )?,
        guild_id: guild.scene_guild,
        guild_group: guild.scene_circle,
    };
    let quests = NativeQuestCatalog::pinned()?;
    let events = BTreeSet::new();
    let environment = QuestEnvironment {
        visible_events: &events,
        sanctuary_week: -1,
    };
    let quest_row = crate::inventory::runtime_row(snapshot, row, now)?;
    let quest_view = quests.entry_view(&quest_row, &environment)?;
    let (options, keys) = character_options(snapshot, row)?;
    let (worn, weapon) = ordinary_worn13_and_weapon14(row, now)?;
    let pets = read_pets(row)?;
    let mut out = vec![EntryPacket {
        class: 1,
        opcode: 4,
        body: location.reply4,
        compressed: false,
    }];
    out.push(EntryPacket {
        class: 0,
        opcode: 108,
        body: STANDARD
            .decode("eJxjYZjHyMiABM6hch+hcidyonAZAHHzAvQ=")
            .map_err(|_| invalid())?,
        compressed: true,
    });
    if account_options_due {
        out.push(packet(
            173,
            crate::game::account_options(
                snapshot
                    .globals
                    .get("NativeOptions")
                    .and_then(|v| v.get(&row.account_id)),
            )
            .map_err(|_| invalid())?,
        ));
    }
    out.push(packet(376, options));
    out.push(packet(440, keys));
    out.push(ordinary_career_count_packet(row)?);
    out.push(packet(
        402,
        include_bytes!("../resources/native-entry/Select402.bin").to_vec(),
    ));
    out.push(packet(426, crate::second_notice::body(&row.state()?)?));
    out.push(packet(
        397,
        include_bytes!("../resources/native-entry/Select397.bin").to_vec(),
    ));
    out.push(packet(
        1372,
        include_bytes!("../resources/native-entry/Select1372.bin").to_vec(),
    ));
    out.push(packet(
        715,
        crate::tutorial_flags::initial_flags715(&snapshot.globals, &snapshot.account.id)?,
    ));
    if let Some(gauge) = crate::watcher_balance::read(&row.state()?) {
        out.push(packet(2086, gauge.to_le_bytes().to_vec()));
    }
    let mut service = vec![0; 77];
    service[0] = 1;
    service[1] = 1;
    out.push(EntryPacket {
        class: 1,
        opcode: 897,
        body: service,
        compressed: false,
    });
    out.push(packet(99, mailbox.before.to_le_bytes().to_vec()));
    out.push(packet(36, location.fatigue36.to_vec()));
    for body in [
        include_bytes!("../resources/native-entry/Select344_0.bin"),
        include_bytes!("../resources/native-entry/Select344_1.bin"),
        include_bytes!("../resources/native-entry/Select344_2.bin"),
        include_bytes!("../resources/native-entry/Select344_3.bin"),
        include_bytes!("../resources/native-entry/Select344_4.bin"),
    ] {
        out.push(packet(344, body.to_vec()));
    }
    out.push(packet(
        1585,
        include_bytes!("../resources/native-entry/Select1585.bin").to_vec(),
    ));
    out.push(packet(
        362,
        include_bytes!("../resources/native-entry/Select362.bin").to_vec(),
    ));
    out.push(packet(1, channel1_body(99, 14, now)?));
    out.push(packet(105, vec![0]));
    out.push(packet(2, scene_actor(row, &context, now)?));
    out.push(packet(2, detailed_actor(row, &context, false, now)?));
    out.push(packet(345, vec![0; 20]));
    out.push(packet(
        561,
        NativeQuestProgressView::new(
            &quest_row,
            quests,
            NativeQuestProgressCatalog::pinned()?,
            now,
        )?
        .active561()?,
    ));
    out.push(EntryPacket {
        class: 0,
        opcode: 342,
        body: quests.completed342_body(row)?,
        compressed: true,
    });
    // Preserve the staged row here. The actual native writer applies the
    // current client-view policy and saved story receipt immediately on send.
    out.push(packet(1370, u32::from(row.level).to_le_bytes().to_vec()));
    out.push(packet(21, quest_view.available_quest21().to_vec()));
    out.push(packet(124, u32::from(row.id).to_le_bytes().to_vec()));
    if row.level >= 100 {
        out.push(packet(2071, ozma_draft_body(row)?));
    }
    out.push(packet(23, location.area23));
    out.push(packet(24, location.self24));
    out.push(packet(9, vec![1, 0, 15, 39, 0, 0, 99, 14, 0, 3, 0]));
    out.push(packet(105, TownLiteral::Party105.body()));
    out.push(packet(2, scene_actor(row, &context, now)?));
    out.push(packet(1763, challenge.notification1763(&account, false)?));
    out.push(packet(13, arad_inventory_body(&account["Materials"])?));
    out.push(packet(1331, profile.info_body(row.id, false)?));
    out.push(packet(1762, elite1762_body(snapshot, now)?));
    if row.level >= 100 && crate::tutorial_combat::character_mastery(&snapshot.globals, row)? > 0 {
        out.push(crate::tutorial_combat::experience_packet(
            row,
            &snapshot.globals,
        )?);
    }
    out.push(packet(13, TownLiteral::ItemHead13.body()));
    out.push(packet(1437, TownLiteral::N1437.body()));
    out.push(packet(13, vec![47, 0, 0]));
    out.push(packet(2, detailed_actor(row, &context, true, now)?));
    if mailbox.created {
        out.push(packet(99, mailbox.after.to_le_bytes().to_vec()));
    }
    out.push(packet(13, main_bag_body(snapshot, row, now)?));
    out.push(packet(733, crate::npc_favor::body(row, now)?));
    for body in crate::inventory::quickbar_updates(snapshot, row, now)? {
        out.push(packet(14, body));
    }
    out.push(packet(13, crate::avatar_inventory::bag_body(row, now)?));
    out.push(packet(105, pet_details_body(&pets)?));
    out.push(packet(13, pet_bag_body(&pets)?));
    out.push(packet(13, worn));
    out.push(packet(14, weapon));
    out.push(packet(13, vec![31, 0, 0]));
    out.push(packet(707, Vec::new()));
    out.push(packet(708, weekly_dungeons_body(&account)?.to_vec()));
    out.push(packet(13, arad_inventory_body(&account["Materials"])?));
    for notification in overview {
        out.push(packet(notification.opcode, notification.body));
    }
    out.push(packet(13, crate::medal_rune::medal_inventory(row)?));
    out.push(packet(13, crate::medal_rune::talisman_inventory(row)?));
    for update in crate::medal_rune::worn_updates(row)? {
        out.push(packet(14, update));
    }
    out.push(packet(13, crate::pet_moves::existing_jades(&row.state()?)?));
    out.push(packet(13, crate::compass_display::body(&row.state()?)?));
    out.push(packet(
        13,
        crate::personal_cargo::personal_cargo_body(row, now)?,
    ));
    out.push(packet(
        13,
        crate::account_cargo::account_cargo_body(snapshot, row, now)?,
    ));
    out.push(packet(205, crate::expert_machine::details(&row.state()?)?));
    for literal in [
        TownLiteral::Dungeon537Part0,
        TownLiteral::Dungeon537Part1,
        TownLiteral::Dungeon537Part2,
        TownLiteral::Dungeon537Part3,
    ] {
        out.push(packet(literal.opcode(), literal.body()));
    }
    for body in altar_counts(row, now)? {
        out.push(packet(537, body));
    }
    let mut blackcrow = 100000521u32.to_le_bytes().to_vec();
    blackcrow.extend([1, 2]);
    out.push(packet(537, blackcrow));
    out.push(packet(1734, fresh_reward_counts()?));
    let mut raid = vec![4];
    for id in [2, 3, 6, 7] {
        raid.push(id);
        raid.extend([0; 13]);
    }
    out.push(packet(1434, raid));
    out.push(packet(
        1295,
        vec![1, 0, 10, 0, 2, 0, 10, 0, 3, 0, 10, 0, 4, 0, 10, 0],
    ));
    for (opcode, limit) in [(1448, 4000u32), (1449, 650)] {
        let mut song = vec![1, 0];
        song.extend(10308807u32.to_le_bytes());
        song.extend(0u32.to_le_bytes());
        song.extend(limit.to_le_bytes());
        out.push(packet(opcode, song));
    }
    out.push(packet(1947, vec![0; 3]));
    out.push(packet(
        14,
        include_bytes!("../resources/native-entry/ItemUpdate14A.bin").to_vec(),
    ));
    out.push(packet(
        14,
        include_bytes!("../resources/native-entry/ItemUpdate14B.bin").to_vec(),
    ));
    for notification in premium.packets(now, legacy_room.then_some(128), false)? {
        out.push(packet(notification.opcode, notification.body));
    }
    let claims =
        crate::premium_state::PcClaimView::read(&snapshot.globals, &snapshot.account.id, now)?;
    let (login, rental) = claims.flags(Some(row.id), legacy_room, legacy_room);
    out.push(packet(1505, login.to_vec()));
    out.push(packet(1627, rental.to_vec()));
    out.push(packet(1740, vec![u8::from(legacy_room)]));
    out.push(packet(1617, TownLiteral::N1617.body()));
    out.push(packet(86, town86_body(row.id)));
    out.push(packet(251, TownLiteral::N251.body()));
    for skin in skin_packets_for(
        row,
        catalog,
        crate::skins::read_emotes(&snapshot.globals, &row.account_id).as_ref(),
        0..=4,
        now,
    )? {
        out.push(packet(skin.opcode, skin.body));
    }
    out.push(packet(
        19,
        skill19_body(row, NativeTpCatalog::pinned()?, premium.skill_contract(now))?,
    ));
    out.push(packet(120, TownLiteral::N120.body()));
    if let Some(body) = crate::epic_liquid::view(row, now) {
        out.push(packet(1346, body));
    }
    out.push(packet(
        1140,
        crate::epic_catalog::view(&snapshot.globals, &row.account_id)?,
    ));
    out.push(packet(1361, vec![0; 3]));
    for literal in [TownLiteral::N172, TownLiteral::N174, TownLiteral::N528] {
        out.push(packet(literal.opcode(), literal.body()));
    }
    if legacy_room {
        out.push(packet(473, pc_room_buff_body(1249, now)?));
    }
    out.push(packet(
        183,
        vec![0, u8::from(crate::closed_market::MARKET_ENABLED)],
    ));
    out.push(packet(183, vec![1, 0]));
    let craft = crate::craft::NativeCraftView::read(&row.state()?)?;
    for p in &mut out {
        craft.project_packet(p.class, p.opcode, &mut p.body)?;
    }
    out.extend(guild.packets);
    out.push(packet(273, vec![0; 8]));
    let mut privilege = vec![0; 26];
    privilege[0] = 2;
    privilege[17..21].copy_from_slice(&8u32.to_le_bytes());
    out.push(packet(1632, privilege));
    let default_festival = NativeFestivalCatalog::pinned()?.normalize_account(None)?;
    let festival = mailbox.festival.as_ref().unwrap_or(&default_festival);
    if row.level >= 95 {
        for notification in abaddon_packets(festival, row, &snapshot.characters, now)? {
            out.push(packet(notification.opcode, notification.body));
        }
        if row.level >= 100 {
            if let Some(grave) = &mailbox.grave {
                if grave.pending {
                    out.push(packet(488, activity_body(&grave.text, false)?));
                    out.push(packet(488, activity_body(&grave.text, true)?));
                } else {
                    out.push(packet(99, grave.after.to_le_bytes().to_vec()));
                    out.push(packet(488, activity_body(&grave.text, false)?));
                }
            }
            if let Some(body) = grave_body(festival, row, now)? {
                out.push(packet(2052, body));
            }
        }
        out.push(packet(
            1596,
            dazzle_roster(festival, row, &snapshot.characters, now)?,
        ));
        out.push(packet(1593, dazzlement_window(row, now)?));
    }
    if let Some(body) = land_count(row, now)? {
        out.push(packet(537, body));
    }
    out.push(packet(1605, vec![0; 14]));
    out.push(packet(1606, vec![0; 12]));
    out.push(packet(1, channel1_body(99, 14, now)?));
    Ok(out)
}

#[cfg(test)]
mod campaign_reselection_tests {
    use super::*;

    #[test]
    fn campaign_reselect_ordinary_roster_builds_each_town_burst() {
        use dof100_domain::{
            native_fresh_role::plan_native_fresh_role,
            native_level_progression::experience_for_level,
        };
        use serde_json::json;
        let now = 1_800_000_000;
        let mailbox = TownMailbox {
            before: 0,
            after: 0,
            created: false,
            festival: None,
            grave: None,
        };
        let mut snapshot = NativeAccountSnapshot {
            revision: 1,
            globals: json!({"AccountCera":{"fixture":0},"AccountFixedMaterials":{"fixture":{
                "Version":1,"Revision":0,"Counts":[0,0,0,0,0,0,0,0,0,0,0,0]
            }}}),
            account: crate::store::AccountRecord {
                id: "fixture".into(),
                created: now - 240,
                password_hash: None,
                other: Default::default(),
            },
            characters: vec![],
        };
        for (slot, job) in [(0, 2), (1, 9)] {
            let plan = plan_native_fresh_role(job, 1, now - 120).unwrap();
            let skills: Vec<_> = plan
                .career()
                .skills()
                .iter()
                .map(|s| json!([s.id, s.rank, s.slot]))
                .collect();
            let equipment: Vec<_> = plan
                .starter_equipment()
                .rows()
                .iter()
                .map(|r| json!([r.metadata.slot.internal_slot(), r.metadata.template]))
                .collect();
            let mut state = json!({
                "job":job, "grow_type":plan.career().branch(), "level":1,
                "exp":0, "gold":5000, "cera":0, "fatigue":128,
                "fatigue_day":crate::store::fatigue_day(plan.fatigue_day().ordinal()),
                "tutorial_finished":true, "accepted_quests":[3152],
                "completed_quests":[3145,4873,3157,3054,3146,3147,3148,4875,3149,3150,3151],
                "npc_quest_ready":{}, "wisdom_map_ready":{},
                "skills":skills,"sp_spent":0,"equipment":equipment,
                "inventory":[[9,10401,1]],"avatar_inventory":[],"created":now-120,
                "dungeon_reward_receipts":{"pickup:70:1":true, "card:70":true, "paid-card:70":true}
            });
            // The generic campaign writes ordinary card/pickup receipts.
            // Only the specialised job 9 route writes story_clear_entry.
            for visit in [10, 20, 30, 40, 50, 60] {
                state["dungeon_reward_receipts"][format!("card:{visit}")] = json!(true);
            }
            if job == 9 && crate::campaign86::configured().unwrap().is_some() {
                state["story_clear_entry"] = json!(60);
            }
            snapshot.characters.push(CharacterRecord {
                id: slot + 1,
                account_id: "fixture".into(),
                slot,
                favorite_slot: 0,
                name: format!("role{job}"),
                level: 1,
                job,
                state_json: state.to_string(),
                other: Default::default(),
            });
        }
        for level in [20, 50, 70, 86] {
            for row in &mut snapshot.characters {
                *row = crate::premium_reconcile::grant_growth_experience(
                    row,
                    experience_for_level(level).unwrap(),
                    level,
                )
                .unwrap();
            }
            let catalog = AradCatalog::pinned().unwrap();
            let mut arad = crate::arad_roster::synchronize_owned(
                &AradAccountState::default(),
                &snapshot.characters,
                catalog,
                now,
            )
            .unwrap();
            arad.campaign =
                crate::arad_progress::advance_campaign(&arad.campaign, catalog, now, false)
                    .unwrap();
            let mut account = crate::adventure_account::note_login(None, now).unwrap();
            account["AradState"] = json!(arad.write_native().unwrap());
            snapshot.globals["AdventureAccounts"] = json!({"fixture":account});
            for row in &snapshot.characters {
                let before = row.clone();
                if row.job == 2 {
                    let mut wrong_route = row.clone();
                    let mut state = row.state().unwrap();
                    state["story_clear_entry"] = json!(60);
                    wrong_route.state_json = state.to_string();
                    assert!(validate_ordinary_entry_character(&wrong_route).is_err());
                }
                let session = crate::selection_session::SelectionSessionState {
                    snapshot: snapshot.clone(),
                    selected: None,
                    runtime: Default::default(),
                    adventure: None,
                    auction: None,
                    guild_circles: json!({}),
                    scene_guild: 0,
                    scene_circle: 0,
                    arad_refresh_at: 0,
                    entry_quest_sync_pending: false,
                };
                let context = crate::selection_session::SelectionContext {
                    target: row.id,
                    legacy_room: true,
                    black_diamond: false,
                    account_options_due: true,
                    channel_reconnect: false,
                    room_type: 128,
                    all_characters: &snapshot.characters,
                    guild_runtime: &GuildRuntime::default(),
                };
                crate::selection_session::validate_admission(&session, row, &context, now)
                    .unwrap_or_else(|e| panic!("admit job {} level {level}: {e}", row.job));
                let tomorrow = now + 86_400;
                crate::selection_session::validate_admission(&session, row, &context, tomorrow)
                    .unwrap_or_else(|e| panic!("next day job {} level {level}: {e}", row.job));
                let refresh = |r| {
                    crate::selection_switch::plan_stage_with_perks(
                        &snapshot,
                        r,
                        crate::selection_switch::SelectionStage::DailyFatigue,
                        tomorrow,
                        true,
                        false,
                    )
                    .unwrap()
                };
                let renewed = refresh(row).next;
                let refreshed = renewed.state().unwrap();
                assert_ne!(
                    refreshed["fatigue_day"],
                    row.state().unwrap()["fatigue_day"]
                );
                assert!(refresh(&renewed).next == renewed);
                assert_eq!(refreshed["fatigue"], 156);
                let loading = crate::room_loading::plan_loading(
                    Some(row),
                    &crate::room_loading::RoomRuntime {
                        phase: "DungeonSelect".into(),
                        dungeon_id: 3,
                        map_id: 58553,
                        ..Default::default()
                    },
                    &crate::room_loading::RoomLoadingContext {
                        current_owner: true,
                        now: tomorrow,
                        has_room: false,
                        room_type: None,
                        skill_contract: false,
                        privilege_enabled: false,
                        privilege_until: 0,
                    },
                );
                if crate::campaign86::configured().unwrap().is_some() {
                    let loaded = loading.unwrap();
                    assert!(loaded.accepted && loaded.first_load);
                    let n36 = loaded.packets.iter().find(|p| p.opcode == 36).unwrap();
                    assert_eq!(&n36.body[..4], &[0, 0, 156, 0]);
                } else {
                    assert!(loading.is_err());
                }
                for key in [
                    "dungeon_reward_receipts",
                    "completed_quests",
                    "accepted_quests",
                    "exp",
                    "level",
                    "equipment",
                ] {
                    assert_eq!(refreshed[key], row.state().unwrap()[key]);
                }
                let guild = NativeGuildEntry::prepare(
                    &snapshot.globals,
                    row,
                    &snapshot.characters,
                    now,
                    &GuildRuntime::default(),
                )
                .unwrap();
                let packets = source_entry_packets_with_switch_guild(
                    &snapshot, row, now, true, true, &mailbox, guild,
                )
                .unwrap_or_else(|e| panic!("job {} level {level}: {e}", row.job));
                assert_eq!((packets[0].class, packets[0].opcode), (1, 4));
                for opcode in [23, 24, 19, 561, 342] {
                    assert!(packets.iter().any(|p| p.class == 0 && p.opcode == opcode));
                }
                assert!(
                    packets
                        .iter()
                        .any(|p| p.opcode == 1370 && p.body == u32::from(level).to_le_bytes())
                );
                assert!(
                    packets
                        .iter()
                        .any(|p| p.opcode == 124 && p.body == u32::from(row.id).to_le_bytes())
                );
                assert!(*row == before);
            }
        }
    }
}

#[cfg(test)]
mod ordinary_career_count_tests {
    use super::*;

    #[test]
    fn legacy_entry_career_count_uses_original_own_display() {
        // Detached display inputs only: no career operation or state save.
        for (count, expected) in [(0, 0), (1, 1), (9, 9), (127, 127), (128, 127)] {
            let row = CharacterRecord {
                id: 1,
                account_id: "fixture".into(),
                slot: 0,
                favorite_slot: 0,
                name: "fixture".into(),
                level: 20,
                job: 0,
                state_json: serde_json::json!({
                    "grow_type": 1,
                    "low_level_career_changes": count
                })
                .to_string(),
                other: Default::default(),
            };
            let before = row.clone();
            validate_ordinary_entry_character(&row).unwrap();
            let view = ordinary_career_count_packet(&row).unwrap();
            assert_eq!((view.class, view.opcode, view.compressed), (0, 1141, false));
            assert_eq!(view.body, [expected, 0, 0, 0, 0, 0]);
            assert!(row == before);
        }
    }

    #[test]
    #[ignore = "requires the same-run private original ordinary career observation"]
    fn actual_original_career_display_observation_response() {
        let source: serde_json::Value = serde_json::from_slice(
            &std::fs::read(
                std::env::var("CN100_CAREER_DISPLAY_OBSERVATION")
                    .expect("private source observation"),
            )
            .expect("read source observation"),
        )
        .expect("source observation");
        assert_eq!(
            source["SourceCommit"],
            "68d38fbd5e2a26e6cbef6a500325a27299ddac1f"
        );
        assert!(source["RustCommit"] == std::env::var("RUST_COMMIT").expect("revision"));
        assert_eq!(source["Complete"], true);
        assert_eq!(source["ActualFree"], 1);
        assert_eq!(source["ActualPaid"], 1);
        assert_eq!(source["FreshReselect"], 1);
        let observed = &source["Observation"];
        let count = observed["Count"].as_i64().expect("original nonzero count");
        assert_eq!(count, 2);
        // A detached row carrying only the actual source-observed display facts.
        // No selection, owner registry, account snapshot, store or host is used.
        let row = CharacterRecord {
            id: 1,
            account_id: "fixture".into(),
            slot: 0,
            favorite_slot: 0,
            name: "fixture".into(),
            level: u8::try_from(observed["Level"].as_u64().expect("source level")).unwrap(),
            job: u8::try_from(observed["Job"].as_u64().expect("source job")).unwrap(),
            state_json: serde_json::json!({"low_level_career_changes": count}).to_string(),
            other: Default::default(),
        };
        let before = row.clone();
        let original_body = STANDARD
            .decode(
                observed["Body"]
                    .as_str()
                    .expect("original display response"),
            )
            .expect("decode original display response");
        assert_eq!(original_body.len(), 6);
        let actual = ordinary_career_count_packet(&row).unwrap();
        assert_eq!(
            (actual.class, actual.opcode, actual.compressed),
            (0, 1141, false)
        );
        assert!(actual.body == original_body);
        assert!(row == before);
        println!(
            "NATIVE_ORDINARY_CAREER_DISPLAY_OBSERVATION_PASS free=1 paid=1 reselect=1 nonzero=true body=6 read-only=true"
        );
    }
}
