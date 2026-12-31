//! C4 publications from the row that existed at each source send boundary.
use crate::{
    adventure::NativeAdventureProfile,
    adventure_account::normalized_account,
    challenges::ChallengeCatalog,
    character_options::character_options,
    entry_actor::{ActorContext, detailed_actor, scene_actor},
    entry_dungeons::ozma_draft_body,
    entry_selection::source_getter_selection_bodies,
    entry_static::{TownLiteral, channel1_body},
    guild::{GuildRuntime, NativeGuildEntry},
    inventory::arad_inventory_body,
    mailbox::TownMailbox,
    premium_state::PremiumView,
    quest_progress::{NativeQuestProgressCatalog, NativeQuestProgressView},
    quests::{NativeQuestCatalog, QuestEnvironment},
    skills::{NativeTpCatalog, skill19_body},
    store::{CharacterRecord, NativeAccountSnapshot, StoreError},
    town_entry::{EntryPacket, source_entry_packets_with_switch_guild},
};
use base64::{Engine, engine::general_purpose::STANDARD};
use std::collections::BTreeSet;

#[derive(Clone, Copy)]
pub struct SelectionPacketContext {
    pub now: i64,
    pub legacy_room: bool,
    pub account_options_due: bool,
}
#[derive(Clone, Copy)]
pub struct SelectionPacketView<'a> {
    pub snapshot: &'a NativeAccountSnapshot,
    pub row: &'a CharacterRecord,
    /// Guild scene getters resolve leaders and members across accounts, not
    /// just the selected account. Keep account-only projections separate.
    pub guild_roster: &'a [CharacterRecord],
}
fn invalid() -> StoreError {
    StoreError::InvalidRecord
}
fn checked(view: SelectionPacketView<'_>) -> Result<(), StoreError> {
    crate::town_entry::validate_ordinary_entry_character_with_switch(view.row)?;
    // Read-only packet getters do not consult the disabled pass ledger.
    // Actual C4 execution retains its separate trusted activity-policy guard.
    if crate::town_entry::retained_closed_pass_account(view.snapshot).is_err() {
        crate::town_entry::growth_welcome_packet_account(view.snapshot, view.row)?;
    }
    if view.row.account_id != view.snapshot.account.id
        || !view.snapshot.characters.iter().any(|row| row == view.row)
    {
        return Err(invalid());
    }
    Ok(())
}
/// A failed legacy starter save leaves the physical equipment field missing;
/// explicit null also suppresses the starter. GetEquipment reads both as an
/// empty list. Canonicalize only this packet view, never the staged/save row.
fn getter_view(
    view: SelectionPacketView<'_>,
) -> Result<(NativeAccountSnapshot, CharacterRecord), StoreError> {
    checked(view)?;
    let mut row = view.row.clone();
    let mut snapshot = NativeAccountSnapshot {
        revision: view.snapshot.revision,
        globals: view.snapshot.globals.clone(),
        account: view.snapshot.account.clone(),
        characters: view.snapshot.characters.clone(),
    };
    let mut state = row.state()?;
    let positive = snapshot
        .globals
        .get("AccountFixedMaterials")
        .and_then(|v| v.get(&row.account_id))
        .and_then(|v| v.get("Counts"))
        .and_then(serde_json::Value::as_array)
        .is_some_and(|v| v.iter().any(|v| v.as_i64().is_some_and(|v| v > 0)));
    let empty_equipment = state
        .get("equipment")
        .is_none_or(serde_json::Value::is_null);
    if empty_equipment || positive {
        if empty_equipment {
            state["equipment"] = serde_json::json!([]);
        }
        if !positive && !row.state_json.contains("\"skill_switch_cn\"") {
            state
                .as_object_mut()
                .ok_or_else(invalid)?
                .remove("skill_switch_cn");
        }
        row.state_json = state.to_string();
        for stored in &mut snapshot.characters {
            if stored.id == row.id && stored.account_id == row.account_id {
                *stored = row.clone();
            }
        }
    }
    Ok((snapshot, row))
}
fn packet(opcode: u16, body: impl Into<Vec<u8>>) -> EntryPacket {
    EntryPacket {
        class: 0,
        opcode,
        body: body.into(),
        compressed: false,
    }
}
fn guild(
    view: SelectionPacketView<'_>,
    context: SelectionPacketContext,
) -> Result<NativeGuildEntry, StoreError> {
    let mut roster = view.guild_roster.to_vec();
    for role in &view.snapshot.characters {
        if let Some(existing) = roster
            .iter_mut()
            .find(|r| r.id == role.id && r.account_id == role.account_id)
        {
            *existing = role.clone();
        } else {
            roster.push(role.clone());
        }
    }
    NativeGuildEntry::prepare(
        &view.snapshot.globals,
        view.row,
        &roster,
        context.now,
        &GuildRuntime::default(),
    )
}
fn actor(
    view: SelectionPacketView<'_>,
    context: SelectionPacketContext,
    detail: Option<bool>,
) -> Result<Vec<u8>, StoreError> {
    actor_kind(view, context, detail, false)
}
fn actor_kind(
    view: SelectionPacketView<'_>,
    context: SelectionPacketContext,
    detail: Option<bool>,
    c1_selected: bool,
) -> Result<Vec<u8>, StoreError> {
    let profile = NativeAdventureProfile::from_snapshot(view.snapshot, context.now)?;
    let premium = PremiumView::read(&view.snapshot.globals, &view.row.account_id)?;
    let guild = guild(view, context)?;
    let facts = ActorContext {
        region: 99,
        channel: 14,
        adventure_name: &profile.name,
        adventure_level: profile.level,
        has_room: context.legacy_room,
        black_diamond: false,
        skill_contract: premium.skill_contract(context.now),
        speech_standing: crate::social_state::standing(
            &view.snapshot.globals,
            &view.row.account_id,
            i32::from(view.row.id),
        )?,
        guild_id: guild.scene_guild,
        guild_group: guild.scene_circle,
    };
    match detail {
        Some(false) if c1_selected => {
            crate::entry_actor::selected_equipment_actor(view.row, &facts, context.now)
        }
        Some(town) => detailed_actor(view.row, &facts, town, context.now),
        None => scene_actor(view.row, &facts, context.now),
    }
}
/// ACK precedes the persistent RefreshDailyFatigue. Its GetFatigue getter
/// nevertheless normalizes a temporary view, including the old-day refill.
pub fn select_ack(
    row: &CharacterRecord,
    context: SelectionPacketContext,
) -> Result<Vec<EntryPacket>, StoreError> {
    crate::town_entry::validate_ordinary_entry_character_with_switch(row)?;
    Ok(vec![EntryPacket {
        class: 1,
        opcode: 4,
        body: source_getter_selection_bodies(row, context.now, context.legacy_room)?.reply4,
        compressed: false,
    }])
}
/// SelectBurst runs after its avatar/daily stores but before all TownBurst
/// migrations. Its 561/342/21 must not see the later account quest sync.
pub fn select_burst(
    view: SelectionPacketView<'_>,
    context: SelectionPacketContext,
    mailbox: &TownMailbox,
) -> Result<Vec<EntryPacket>, StoreError> {
    select_burst_kind(view, context, mailbox, false)
}
pub fn select_burst_c1(
    view: SelectionPacketView<'_>,
    context: SelectionPacketContext,
    mailbox: &TownMailbox,
) -> Result<Vec<EntryPacket>, StoreError> {
    select_burst_kind(view, context, mailbox, true)
}
fn select_burst_kind(
    view: SelectionPacketView<'_>,
    context: SelectionPacketContext,
    mailbox: &TownMailbox,
    c1_selected: bool,
) -> Result<Vec<EntryPacket>, StoreError> {
    let (snapshot, row) = getter_view(view)?;
    let view = SelectionPacketView {
        snapshot: &snapshot,
        row: &row,
        guild_roster: view.guild_roster,
    };
    let row = view.row;
    let snapshot = view.snapshot;
    let (options, keys) = character_options(snapshot, row)?;
    let quests = NativeQuestCatalog::pinned()?;
    let events = BTreeSet::new();
    let environment = QuestEnvironment {
        visible_events: &events,
        sanctuary_week: -1,
    };
    let quest_row = crate::inventory::runtime_row(snapshot, row, context.now)?;
    let quest_view = quests.entry_view(&quest_row, &environment)?;
    let mut out = vec![EntryPacket {
        class: 0,
        opcode: 108,
        body: STANDARD
            .decode("eJxjYZjHyMiABM6hch+hcidyonAZAHHzAvQ=")
            .map_err(|_| invalid())?,
        compressed: true,
    }];
    if context.account_options_due {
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
    out.extend([
        packet(376, options),
        packet(440, keys),
        packet(1141, crate::career_change::count1141(row)?),
        packet(
            402,
            include_bytes!("../resources/native-entry/Select402.bin").to_vec(),
        ),
        packet(426, crate::second_notice::body(&row.state()?)?),
        packet(
            397,
            include_bytes!("../resources/native-entry/Select397.bin").to_vec(),
        ),
        packet(
            1372,
            include_bytes!("../resources/native-entry/Select1372.bin").to_vec(),
        ),
        packet(
            715,
            crate::tutorial_flags::initial_flags715(&snapshot.globals, &row.account_id)?,
        ),
    ]);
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
    out.push(packet(
        36,
        source_getter_selection_bodies(row, context.now, context.legacy_room)?
            .fatigue36
            .to_vec(),
    ));
    for body in [
        include_bytes!("../resources/native-entry/Select344_0.bin"),
        include_bytes!("../resources/native-entry/Select344_1.bin"),
        include_bytes!("../resources/native-entry/Select344_2.bin"),
        include_bytes!("../resources/native-entry/Select344_3.bin"),
        include_bytes!("../resources/native-entry/Select344_4.bin"),
    ] {
        out.push(packet(344, body.to_vec()));
    }
    out.extend([
        packet(
            1585,
            include_bytes!("../resources/native-entry/Select1585.bin").to_vec(),
        ),
        packet(
            362,
            include_bytes!("../resources/native-entry/Select362.bin").to_vec(),
        ),
        packet(1, channel1_body(99, 14, context.now)?),
        packet(105, vec![0]),
        packet(2, actor(view, context, None)?),
        packet(2, actor_kind(view, context, Some(false), c1_selected)?),
        packet(345, vec![0; 20]),
        packet(
            561,
            NativeQuestProgressView::new(
                &quest_row,
                quests,
                NativeQuestProgressCatalog::pinned()?,
                context.now,
            )?
            .active561()?,
        ),
    ]);
    out.push(EntryPacket {
        class: 0,
        opcode: 342,
        body: quests.completed342_body(row)?,
        compressed: true,
    });
    out.extend([
        // The original SendAsync overrides this digest at its actual send
        // boundary, using the live display document and current store options.
        packet(1370, u32::from(row.level).to_le_bytes().to_vec()),
        packet(21, quest_view.available_quest21().to_vec()),
        packet(124, u32::from(row.id).to_le_bytes().to_vec()),
    ]);
    let craft = crate::craft::NativeCraftView::read(&row.state()?)?;
    for p in &mut out {
        craft.project_packet(p.class, p.opcode, &mut p.body)?;
    }
    Ok(out)
}
pub fn town_prelude(row: &CharacterRecord) -> Result<Vec<EntryPacket>, StoreError> {
    Ok(if row.level >= 100 {
        vec![packet(2071, ozma_draft_body(row)?)]
    } else {
        Vec::new()
    })
}
pub fn town_area(
    view: SelectionPacketView<'_>,
    context: SelectionPacketContext,
) -> Result<Vec<EntryPacket>, StoreError> {
    let (snapshot, row) = getter_view(view)?;
    let view = SelectionPacketView {
        snapshot: &snapshot,
        row: &row,
        guild_roster: view.guild_roster,
    };
    let location = source_getter_selection_bodies(view.row, context.now, context.legacy_room)?;
    Ok(vec![
        packet(23, location.area23),
        packet(24, location.self24),
        packet(9, vec![1, 0, 15, 39, 0, 0, 99, 14, 0, 3, 0]),
        packet(105, TownLiteral::Party105.body()),
        packet(2, actor(view, context, None)?),
    ])
}
pub fn adventure_login(
    view: SelectionPacketView<'_>,
    context: SelectionPacketContext,
) -> Result<Vec<EntryPacket>, StoreError> {
    let (snapshot, row) = getter_view(view)?;
    let view = SelectionPacketView {
        snapshot: &snapshot,
        row: &row,
        guild_roster: view.guild_roster,
    };
    let account = normalized_account(
        view.snapshot
            .globals
            .get("AdventureAccounts")
            .and_then(|v| v.get(&view.row.account_id)),
        context.now,
    )?;
    let profile = NativeAdventureProfile::from_snapshot(view.snapshot, context.now)?;
    let mut out = vec![
        packet(
            1763,
            ChallengeCatalog::pinned()?.notification1763(&account, false)?,
        ),
        packet(13, arad_inventory_body(&account["Materials"])?),
        packet(1331, profile.info_body(view.row.id, false)?),
        packet(
            1762,
            crate::elite::elite1762_body(view.snapshot, context.now)?,
        ),
    ];
    if view.row.level >= 100
        && crate::tutorial_combat::character_mastery(&view.snapshot.globals, view.row)? > 0
    {
        out.push(crate::tutorial_combat::experience_packet(
            view.row,
            &view.snapshot.globals,
        )?);
    }
    Ok(out)
}
/// Same-owner C4 retains its displayed challenge/material state through a
/// direct reselection; C7 is the operation that clears this source cache.
pub fn adventure_login_cached(
    view: SelectionPacketView<'_>,
    context: SelectionPacketContext,
    previous: Option<&crate::adventure_session::AdventureSession>,
) -> Result<Vec<EntryPacket>, StoreError> {
    let Some(previous) = previous.filter(|p| p.owner == view.row.id) else {
        return adventure_login(view, context);
    };
    let (snapshot, row) = getter_view(view)?;
    let view = SelectionPacketView {
        snapshot: &snapshot,
        row: &row,
        guild_roster: view.guild_roster,
    };
    let account = normalized_account(
        snapshot
            .globals
            .get("AdventureAccounts")
            .and_then(|v| v.get(&row.account_id)),
        context.now,
    )?;
    let profile = NativeAdventureProfile::from_snapshot(&snapshot, context.now)?;
    let challenges = ChallengeCatalog::pinned()?.notification1763(&account, false)?;
    let mut out = if previous.challenges.is_empty() {
        vec![packet(1763, challenges)]
    } else {
        crate::adventure_session::challenge_changes(&previous.challenges, &challenges)?
    };
    if previous.progress.materials != account["Materials"] {
        out.push(packet(13, arad_inventory_body(&account["Materials"])?));
    }
    out.push(packet(1331, profile.info_body(row.id, false)?));
    if previous.progress.level != profile.level {
        let arad = crate::arad_state::AradAccountState::read_native(account["AradState"].as_str())?;
        let today = i32::try_from(
            dof100_domain::FatigueDay::from_unix_seconds(context.now).ordinal() + 719_162,
        )
        .map_err(|_| invalid())?;
        let overview = crate::arad_packets::AradOverview {
            state: &arad,
            characters: &snapshot.characters,
            team_level: i32::from(profile.level),
            team_coins: account["Coins"]
                .as_i64()
                .and_then(|v| i32::try_from(v).ok())
                .ok_or_else(invalid)?,
            today,
            region: 0,
        };
        out.push(packet(1878, overview.skills()?));
        let mut body = actor(view, context, Some(true))?;
        crate::craft::NativeCraftView::read(&row.state()?)?.project_packet(0, 2, &mut body)?;
        out.push(packet(2, body));
    }
    out.push(packet(
        1762,
        crate::elite::elite1762_body(&snapshot, context.now)?,
    ));
    if row.level >= 100 && crate::tutorial_combat::character_mastery(&snapshot.globals, &row)? > 0 {
        out.push(crate::tutorial_combat::experience_packet(
            &row,
            &snapshot.globals,
        )?);
    }
    Ok(out)
}
pub fn town_details(
    view: SelectionPacketView<'_>,
    context: SelectionPacketContext,
) -> Result<Vec<EntryPacket>, StoreError> {
    town_details_kind(view, context, false)
}
pub fn town_details_c1(
    view: SelectionPacketView<'_>,
    context: SelectionPacketContext,
) -> Result<Vec<EntryPacket>, StoreError> {
    town_details_kind(view, context, true)
}
fn town_details_kind(
    view: SelectionPacketView<'_>,
    context: SelectionPacketContext,
    early_pets: bool,
) -> Result<Vec<EntryPacket>, StoreError> {
    let (snapshot, row) = getter_view(view)?;
    let view = SelectionPacketView {
        snapshot: &snapshot,
        row: &row,
        guild_roster: view.guild_roster,
    };
    let mut out = vec![
        packet(13, TownLiteral::ItemHead13.body()),
        packet(1437, TownLiteral::N1437.body()),
        packet(13, vec![47, 0, 0]),
    ];
    if crate::skill_switch_projection::wears_learned_light_sword(view.row, context.now)? {
        let premium = PremiumView::read(&view.snapshot.globals, &view.row.account_id)?;
        out.push(packet(
            19,
            skill19_body(
                view.row,
                NativeTpCatalog::pinned()?,
                premium.skill_contract(context.now),
            )?,
        ));
    }
    if early_pets {
        let pets = crate::pet_inventory::read_pets(view.row)?;
        out.push(packet(105, crate::pet_inventory::pet_details_body(&pets)?));
        out.push(packet(13, crate::pet_inventory::pet_bag_body(&pets)?));
        let (worn, weapon) =
            crate::worn_inventory::ordinary_worn13_and_weapon14(view.row, context.now)?;
        out.push(packet(13, worn));
        out.push(packet(14, weapon));
    }
    out.push(packet(2, actor(view, context, Some(true))?));
    let craft = crate::craft::NativeCraftView::read(&view.row.state()?)?;
    for p in &mut out {
        craft.project_packet(p.class, p.opcode, &mut p.body)?;
    }
    Ok(out)
}
/// Reuse the tested town encoders starting strictly after EnsureLevel100Mail.
/// Its optional unread alarm immediately precedes the main bag publication.
pub fn after_mail(
    view: SelectionPacketView<'_>,
    context: SelectionPacketContext,
    mailbox: &TownMailbox,
) -> Result<Vec<EntryPacket>, StoreError> {
    let (snapshot, row) = getter_view(view)?;
    let view = SelectionPacketView {
        snapshot: &snapshot,
        row: &row,
        guild_roster: view.guild_roster,
    };
    let entry = guild(view, context)?;
    let full = source_entry_packets_with_switch_guild(
        view.snapshot,
        view.row,
        context.now,
        context.legacy_room,
        context.account_options_due,
        mailbox,
        entry,
    )?;
    let main = full
        .iter()
        .position(|p| p.class == 0 && p.opcode == 733)
        .ok_or_else(invalid)?
        .checked_sub(1)
        .ok_or_else(invalid)?;
    let start = if mailbox.created {
        main.checked_sub(1).ok_or_else(invalid)?
    } else {
        main
    };
    if full[main].class != 0
        || full[main].opcode != 13
        || mailbox.created && (full[start].class != 0 || full[start].opcode != 99)
    {
        return Err(invalid());
    }
    Ok(full.into_iter().skip(start).collect())
}

#[derive(Clone, Copy)]
pub enum SelectionTailPart {
    BeforeArad,
    BeforeAradC1,
    AradToGuild,
    AfterGuild,
}
/// The service owns the intervening Arad/Guild saves. Empty guild packets
/// here deliberately reserve their original boundary for the actual late
/// GuildLogin result; no planned earlier guild row is published or persisted.
pub fn tail_part(
    view: SelectionPacketView<'_>,
    context: SelectionPacketContext,
    mailbox: &TownMailbox,
    part: SelectionTailPart,
) -> Result<Vec<EntryPacket>, StoreError> {
    let (snapshot, row) = getter_view(view)?;
    let view = SelectionPacketView {
        snapshot: &snapshot,
        row: &row,
        guild_roster: view.guild_roster,
    };
    if matches!(
        part,
        SelectionTailPart::BeforeArad | SelectionTailPart::BeforeAradC1
    ) {
        // These sends precede InitializeArad's save. Do not build future Arad
        // notifications from the still-empty account state merely to slice them.
        let mut out = vec![
            packet(
                13,
                crate::inventory::main_bag_body(&snapshot, &row, context.now)?,
            ),
            packet(733, crate::npc_favor::body(&row, context.now)?),
        ];
        for body in crate::inventory::quickbar_updates(&snapshot, &row, context.now)? {
            out.push(packet(14, body));
        }
        out.push(packet(
            13,
            crate::avatar_inventory::bag_body(&row, context.now)?,
        ));
        if !matches!(part, SelectionTailPart::BeforeAradC1) {
            let pets = crate::pet_inventory::read_pets(&row)?;
            out.push(packet(105, crate::pet_inventory::pet_details_body(&pets)?));
            out.push(packet(13, crate::pet_inventory::pet_bag_body(&pets)?));
            let (worn, weapon) =
                crate::worn_inventory::ordinary_worn13_and_weapon14(&row, context.now)?;
            out.push(packet(13, worn));
            out.push(packet(14, weapon));
        }
        out.push(packet(13, vec![31, 0, 0]));
        let craft = crate::craft::NativeCraftView::read(&row.state()?)?;
        for packet in &mut out {
            craft.project_packet(packet.class, packet.opcode, &mut packet.body)?;
        }
        return Ok(out);
    }
    let scene = guild(view, context)?;
    let empty = NativeGuildEntry {
        scene_guild: scene.scene_guild,
        scene_circle: scene.scene_circle,
        packets: Vec::new(),
        book: None,
        row: row.clone(),
        circles: scene.circles,
    };
    let full = source_entry_packets_with_switch_guild(
        &snapshot,
        &row,
        context.now,
        context.legacy_room,
        context.account_options_due,
        mailbox,
        empty,
    )?;
    let main = full
        .iter()
        .position(|p| p.class == 0 && p.opcode == 733)
        .ok_or_else(invalid)?
        .checked_sub(1)
        .ok_or_else(invalid)?;
    let arad = full
        .iter()
        .position(|p| p.class == 0 && p.opcode == 707)
        .ok_or_else(invalid)?;
    let guild = full
        .iter()
        .position(|p| p.class == 0 && p.opcode == 273)
        .ok_or_else(invalid)?;
    if !(main < arad && arad < guild) {
        return Err(invalid());
    }
    let (start, end) = match part {
        SelectionTailPart::BeforeArad | SelectionTailPart::BeforeAradC1 => (main, arad),
        SelectionTailPart::AradToGuild => (arad, guild),
        SelectionTailPart::AfterGuild => (guild, full.len()),
    };
    Ok(full.into_iter().skip(start).take(end - start).collect())
}
