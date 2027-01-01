//! Generic C37 loading after specialized dungeon dispatch. Entry identity and
//! kill history survive every replay; persistent hooks commit before publication.
use crate::{
    entry_selection::ordinary_selection_bodies,
    entry_static::pc_room_buff_body,
    skills::{NativeTpCatalog, skill19_body},
    store::{CharacterRecord, StoreError},
    town_entry::EntryPacket,
    tutorial_bootstrap::TutorialRuntime,
};
use base64::{Engine, engine::general_purpose::STANDARD};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::OnceLock,
};

fn invalid() -> StoreError {
    StoreError::InvalidRecord
}
fn packet(class: u8, opcode: u16, body: Vec<u8>) -> EntryPacket {
    EntryPacket {
        class,
        opcode,
        body,
        compressed: false,
    }
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct NativeRoomLoadingCatalog {
    schema: u8,
    source_commit: String,
    templates: BTreeMap<String, String>,
}
impl NativeRoomLoadingCatalog {
    pub fn pinned() -> Result<&'static Self, StoreError> {
        static DATA: OnceLock<Result<NativeRoomLoadingCatalog, StoreError>> = OnceLock::new();
        DATA.get_or_init(|| {
            let data: Self = serde_json::from_slice(include_bytes!(
                "../resources/native-entry/room-loading-catalog.json"
            ))
            .map_err(|_| invalid())?;
            if data.schema != 1
                || data.source_commit != "68d38fbd5e2a26e6cbef6a500325a27299ddac1f"
                || data.templates.len() != 5
            {
                return Err(invalid());
            }
            Ok(data)
        })
        .as_ref()
        .map_err(|error| *error)
    }
    pub fn metadata() -> Result<Value, StoreError> {
        serde_json::from_slice(include_bytes!(
            "../resources/native-entry/room-loading-catalog.json"
        ))
        .map_err(|_| invalid())
    }
    fn template(&self, name: &str) -> Result<Vec<u8>, StoreError> {
        STANDARD
            .decode(self.templates.get(name).ok_or_else(invalid)?)
            .map_err(|_| invalid())
    }
}

/// A successful C34 may retire this visit's quest before C46 or the card exit.
/// Never reconstruct a visit from a character's historical completion list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CampaignHandin {
    account: String,
    character: u16,
    quest: u32,
    dungeon: u32,
    map: u32,
    entered: i64,
}

#[derive(Clone, Default, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "PascalCase")]
pub struct RoomRuntime {
    #[serde(skip)]
    pub campaign86: bool,
    #[serde(skip)]
    pub campaign_handin: Option<CampaignHandin>,
    #[serde(skip)]
    pub tournament_choices: Option<[u8; 2]>,
    /// Only assigned on a paid, single-player C16 from the live 86 stage.
    #[serde(skip)]
    pub hell86: Option<crate::ordinary_hell::Run>,
    /// Created by successful paid Wisdom entry, never read from an external room view.
    #[serde(skip)]
    pub wisdom: Option<crate::wisdom_pillar::Run>,
    pub phase: String,
    pub town: u32,
    pub area: u32,
    pub x: i32,
    pub y: i32,
    pub dir: u8,
    pub pre_dungeon_town: u32,
    pub pre_dungeon_area: u32,
    pub pre_dungeon_x: i32,
    pub pre_dungeon_y: i32,
    pub pre_dungeon_dir: u8,
    pub dungeon_id: u32,
    pub dungeon_difficulty: u8,
    pub map_id: u32,
    pub room: i32,
    pub pending_room: Option<[u32; 3]>,
    /// X, Y, map, in original insertion order; one entry per coordinate.
    pub loaded_rooms: Vec<[u32; 3]>,
    pub dungeon_entered_at_ticks: i64,
    pub paid_revival_entry_ticks: i64,
    pub room_kills: BTreeSet<u32>,
    pub destroyed_quest_objects: BTreeMap<u32, BTreeMap<u32, i32>>,
    pub killed_by_map: BTreeMap<u32, BTreeSet<u32>>,
    pub picked_drops: BTreeSet<u32>,
    pub ground_drops: BTreeMap<u32, RoomGroundDrop>,
    pub special_peer_ready_map: u32,
    pub special_peer_published_map: u32,
    pub kills: i32,
    pub op43_count: i32,
    pub op31_sent: bool,
    pub settlement_started: bool,
    pub settlement_published: bool,
    /// Opaque live authority, never loaded from a stored or external room view.
    #[serde(skip)]
    pub story3146_terminal: Option<crate::story3146_combat::VerifiedStory3146PostTerminal>,
    #[serde(skip)]
    pub story3146_settled: Option<crate::story3146_combat::VerifiedStory3146Settled>,
    /// Actual same-visit pickup commits; never deserialized from a room view.
    #[serde(skip)]
    pub story3146_pickup_ledger: Option<crate::story3146_pickup::Story3146PickupLedger>,
    /// Verified only by the actual successful ordinary entry transaction.
    #[serde(skip)]
    pub story3147_entry: Option<crate::store::VerifiedStory3147Entry>,
    /// Actual successful source ordinary fourth entry, connection-local only.
    #[serde(skip)]
    pub story3148_entry: Option<crate::store::VerifiedStory3148Entry>,
    /// Actual successful current fifth story entry; never read from serialized runtime.
    #[serde(skip)]
    pub story3149_entry: Option<crate::store::VerifiedStory3149Entry>,
    /// Actual current 3147 ready commit, never reconstructed from serialized state.
    #[serde(skip)]
    pub story3147_terminal: Option<crate::story3147_combat::VerifiedStory3147PostTerminal>,
    #[serde(skip)]
    pub story3147_settled: Option<crate::story3147_settlement::VerifiedStory3147Settled>,
    /// Actual successful third-visit pickups, never reconstructed from serialized state.
    #[serde(skip)]
    pub story3147_pickup_ledger: Option<crate::story3147_pickup::Story3147PickupLedger>,
    /// Actual current fourth visit readiness, card and pickup witnesses are never deserialized.
    #[serde(skip)]
    pub story3148_terminal: Option<crate::story3148_combat::VerifiedStory3148PostTerminal>,
    #[serde(skip)]
    pub story3148_settled: Option<crate::story3148_settlement::VerifiedStory3148Settled>,
    #[serde(skip)]
    pub story3148_pickup_ledger: Option<crate::story3148_pickup::Story3148PickupLedger>,
    #[serde(skip)]
    pub story3149_terminal: Option<crate::story3149_combat::VerifiedStory3149PostTerminal>,
    #[serde(skip)]
    pub story3149_settled: Option<crate::story3149_settlement::VerifiedStory3149Settled>,
    #[serde(skip)]
    pub story3149_pickup_ledger: Option<crate::story3149_pickup::Story3149PickupLedger>,
    /// Actual one-event post-commit observation; never read from a room view.
    #[serde(skip)]
    pub story3150_event: Option<crate::story3150_entry::VerifiedStory3150Event>,
    #[serde(skip)]
    pub story3150_terminal: Option<crate::story3150_entry::VerifiedStory3150Terminal>,
    #[serde(skip)]
    pub story3150_settled: Option<crate::story3150_settlement::VerifiedStory3150Settled>,
    #[serde(skip)]
    pub story3150_claimed: Option<crate::story3150_settlement::VerifiedStory3150Claimed>,
    /// Actual current paid 3151 first-cell observation, never deserialized.
    #[serde(skip)]
    pub story3151_entry: Option<crate::story3151_entry::VerifiedStory3151Entry>,
    /// Original session card state; selection changes retain the same round.
    #[serde(default)]
    pub cards: crate::ordinary3_settlement::OrdinaryCardState,
    pub player_dead: bool,
    pub pc_room_buff: u32,
    pub privilege_buff_entry: i64,
    pub room_load: bool,
    pub need_town_avatar_resend: bool,
    pub town_avatar_refresh_pending: bool,
    pub potion_ready_at: BTreeMap<i32, i64>,
    pub pending_story_object: Option<Value>,
    pub accepted_quests: Vec<u32>,
    pub backpack_init_sent: bool,
    pub channel_entry_area_pending: bool,
    pub in_login_room: bool,
    pub seria_entry_town: u32,
    pub seria_door_sent_until: i64,
    pub seria_motion: Option<crate::town_movement::SeriaMotion>,
    pub pending_story_walk: Option<Value>,
    pub active_dungeon_route: Option<Value>,
    /// Original independent session chain; a route may survive after it changes.
    pub siroco_chain_quest: u32,
    pub entry_pet_serial: u32,
    pub material_run_paid: bool,
    pub pet_fatigue_paid: i32,
}

impl RoomRuntime {
    pub(crate) fn adopt_quest_handin(
        &mut self,
        quest: u32,
        saved: &CharacterRecord,
    ) -> Result<(), StoreError> {
        let state = saved.state()?;
        let accepted = crate::quests::accepted_ids(&state)?;
        if self.campaign86
            && self.phase == "Dungeon"
            && self.siroco_chain_quest == quest
            && self.dungeon_entered_at_ticks > 0
            && self.pending_room.is_none()
            && self.accepted_quests.contains(&quest)
            && !accepted.contains(&quest)
            && crate::quests::ids(&state, "completed_quests")?.contains(&quest)
            && crate::campaign86::boss(self)?
        {
            self.campaign_handin = Some(CampaignHandin {
                account: saved.account_id.clone(),
                character: saved.id,
                quest,
                dungeon: self.dungeon_id,
                map: self.map_id,
                entered: self.dungeon_entered_at_ticks,
            });
        }
        self.accepted_quests = accepted;
        Ok(())
    }

    pub(crate) fn handed_in_this_clear(&self, row: &CharacterRecord) -> Result<bool, StoreError> {
        let Some(proof) = &self.campaign_handin else {
            return Ok(false);
        };
        Ok(self.campaign86
            && self.phase == "Dungeon"
            && self.pending_room.is_none()
            && proof.account == row.account_id
            && proof.character == row.id
            && proof.quest == self.siroco_chain_quest
            && proof.dungeon == self.dungeon_id
            && proof.map == self.map_id
            && proof.entered == self.dungeon_entered_at_ticks
            && !self.accepted_quests.contains(&proof.quest)
            && crate::quests::ids(&row.state()?, "completed_quests")?.contains(&proof.quest))
    }

    // PVF routes reuse the early quest numbers, but never carry the
    // specialized career's visit proofs, combat ledger or settlement tokens.
    pub(crate) fn legacy_story(&self, quest: u32) -> bool {
        !self.campaign86 && self.siroco_chain_quest == quest
    }
}

impl From<&TutorialRuntime> for RoomRuntime {
    fn from(source: &TutorialRuntime) -> Self {
        Self {
            phase: source.phase.to_owned(),
            town: source.town,
            area: source.area,
            x: source.x,
            y: source.y,
            dir: source.dir,
            pre_dungeon_town: source.pre_dungeon_town,
            pre_dungeon_area: source.pre_dungeon_area,
            pre_dungeon_x: source.pre_dungeon_x,
            pre_dungeon_y: source.pre_dungeon_y,
            pre_dungeon_dir: source.pre_dungeon_dir,
            dungeon_id: source.dungeon_id,
            dungeon_difficulty: source.dungeon_difficulty,
            map_id: source.map_id,
            room: source.room,
            pending_room: source.pending_room,
            backpack_init_sent: source.backpack_init_sent,
            ..Self::default()
        }
    }
}
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "PascalCase")]
pub struct RoomGroundDrop {
    pub key: u32,
    pub scene: u16,
    pub item: i64,
    pub count: i64,
    pub map: u32,
    pub picked: bool,
    pub slot: i32,
    /// Original optional byte[] in its standard JSON base64 representation.
    pub raw: Option<String>,
    pub coin_source: Option<RoomCoinSource>,
}
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "PascalCase")]
pub struct RoomCoinSource {
    pub owner: i32,
    pub run: i64,
    pub dungeon: u32,
    pub room: i32,
}
pub struct RoomLoadingContext {
    pub current_owner: bool,
    pub now: i64,
    pub has_room: bool,
    pub room_type: Option<u8>,
    pub skill_contract: bool,
    /// Actual FestivalDiscount entitlement from this session and activity view.
    pub privilege_enabled: bool,
    pub privilege_until: i64,
}
pub struct RoomLoadingPlan {
    pub runtime: RoomRuntime,
    pub packets: Vec<EntryPacket>,
    pub accepted: bool,
    /// Run this persistent hook only for the first accepted load; group zero
    /// has no deployment write. Do not publish runtime before its transaction.
    pub first_load: bool,
}

fn switch_body(row: &CharacterRecord) -> Result<Vec<u8>, StoreError> {
    // Current town admission excludes this saved field. Nonempty switch
    // projection has a separate live-reference reader; never silently erase it.
    if row.state()?.get("skill_switch_cn").is_some() {
        return Err(invalid());
    }
    Ok(vec![0; 3])
}
fn privilege_dungeon(dungeon: u32) -> bool {
    matches!(
        dungeon,
        100000002 | 100000176..=100000181 | 100000151 | 100002511 | 100002512
    )
}
pub fn pc_room_transition(
    previous: u32,
    room_type: Option<u8>,
    now: i64,
) -> Result<(u32, Vec<EntryPacket>), StoreError> {
    let buff = match room_type {
        Some(128) => 1249,
        Some(129) => 1250,
        _ => 0,
    };
    let mut packets = Vec::new();
    if previous != 0 && previous != buff {
        let mut body = vec![1];
        body.extend(previous.to_le_bytes());
        packets.push(packet(0, 474, body));
    }
    if buff != 0 {
        packets.push(packet(0, 473, pc_room_buff_body(buff, now)?));
    }
    Ok((buff, packets))
}
fn loading_allowed(
    row: Option<&CharacterRecord>,
    runtime: &RoomRuntime,
    context: &RoomLoadingContext,
) -> bool {
    context.current_owner
        && row.is_some()
        && matches!(runtime.phase.as_str(), "DungeonSelect" | "Dungeon")
        && runtime.map_id != 0
        && runtime.dungeon_id != 0
}

/// Generic C37 with its complete saved switch UI. The original row remains the
/// live-reference authority; the temporary generic projection is never stored.
/// Premium 22 controls wear eligibility independently of Premium 27 display.
pub fn plan_loading_with_switch(
    row: Option<&CharacterRecord>,
    runtime: &RoomRuntime,
    context: &RoomLoadingContext,
    growth_contract22: bool,
) -> Result<RoomLoadingPlan, StoreError> {
    if !loading_allowed(row, runtime, context) {
        return plan_loading(row, runtime, context);
    }
    let original = row.ok_or_else(invalid)?;
    let mut generic = original.clone();
    let mut state = generic.state()?;
    if let Some(object) = state.as_object_mut() {
        object.remove("skill_switch_cn");
    }
    generic.state_json = state.to_string();
    let mut plan = plan_loading(Some(&generic), runtime, context)?;
    let loadout =
        crate::skill_switch_projection::active_switch(original, context.now, growth_contract22)?;
    let body = crate::skill_switch_projection::inventory_body(&loadout)?;
    let notification = plan
        .packets
        .iter_mut()
        .find(|packet| packet.class == 0 && packet.opcode == 1361)
        .ok_or_else(invalid)?;
    notification.body = body;
    Ok(plan)
}
/// The request body is intentionally absent: source C37 ignores its contents.
/// Boss completion, story resume and service repair follow the generic packets
/// as separate plans; this helper never fabricates their persisted outcomes.
pub fn plan_loading(
    row: Option<&CharacterRecord>,
    runtime: &RoomRuntime,
    context: &RoomLoadingContext,
) -> Result<RoomLoadingPlan, StoreError> {
    let mut next = runtime.clone();
    if !loading_allowed(row, runtime, context) {
        return Ok(RoomLoadingPlan {
            runtime: next,
            packets: vec![packet(1, 37, vec![0, 20, 0])],
            accepted: false,
            first_load: false,
        });
    }
    let row = row.ok_or_else(invalid)?;
    let catalog = NativeRoomLoadingCatalog::pinned()?;
    let mut actor = catalog.template("DungeonOp3")?;
    if actor.len() < 3 {
        return Err(invalid());
    }
    actor[1..3].copy_from_slice(&row.id.to_le_bytes());
    // C37 can straddle the 06:00 reset before its durable daily refresh.
    // Use the C4 read-only getter in the staged realm, not a stale day or
    // a second competing write. The daily session owns persistence.
    let selection = if crate::campaign86::configured()?.is_some() {
        crate::entry_selection::source_getter_selection_bodies
    } else {
        ordinary_selection_bodies
    };
    let fatigue = selection(row, context.now, context.has_room)?
        .fatigue36
        .to_vec();
    let mut packets = vec![
        packet(1, 37, vec![1]),
        packet(0, 30, vec![0; 5]),
        packet(
            0,
            19,
            skill19_body(row, NativeTpCatalog::pinned()?, context.skill_contract)?,
        ),
        packet(0, 1361, switch_body(row)?),
        packet(0, 120, catalog.template("TownOp120Noti")?),
        packet(0, 36, fatigue),
        packet(0, 3, actor),
        packet(0, 172, catalog.template("Town172")?),
        packet(0, 174, catalog.template("Town174")?),
        packet(0, 528, catalog.template("Town528")?),
    ];
    let first_load = next.phase == "DungeonSelect";
    next.phase = "Dungeon".into();
    if let Some(loaded) = next.pending_room.filter(|loaded| loaded[2] == next.map_id) {
        if let Some(prior) = next
            .loaded_rooms
            .iter_mut()
            .find(|prior| prior[..2] == loaded[..2])
        {
            *prior = loaded;
        } else {
            next.loaded_rooms.push(loaded);
        }
    }
    next.pending_room = None;
    next.room_load = false;
    let (buff, pc_packets) = pc_room_transition(next.pc_room_buff, context.room_type, context.now)?;
    packets.extend(pc_packets);
    next.pc_room_buff = buff;
    let active = !next.settlement_started
        && next.dungeon_entered_at_ticks != 0
        && privilege_dungeon(next.dungeon_id)
        && context.privilege_enabled;
    let entry = if active {
        next.dungeon_entered_at_ticks
    } else {
        0
    };
    if entry != next.privilege_buff_entry {
        let mut body = vec![1];
        body.extend(1298u32.to_le_bytes());
        if next.privilege_buff_entry != 0 {
            packets.push(packet(0, 474, body.clone()));
            next.privilege_buff_entry = 0;
        }
        if active {
            body.extend(
                u32::try_from(context.privilege_until)
                    .map_err(|_| invalid())?
                    .to_le_bytes(),
            );
            body.extend(0u32.to_le_bytes());
            body.extend(1u32.to_le_bytes());
            packets.push(packet(0, 473, body));
            next.privilege_buff_entry = entry;
        }
    }
    // This is the final generic packet after the separately composed hooks.
    // Exposed separately so settlement/service packets can precede it.
    Ok(RoomLoadingPlan {
        runtime: next,
        packets,
        accepted: true,
        first_load,
    })
}
pub fn preserved_life(row: &CharacterRecord, runtime: &RoomRuntime) -> Option<EntryPacket> {
    runtime.player_dead.then(|| {
        let mut body = row.id.to_le_bytes().to_vec();
        body.extend([0, 0]);
        packet(0, 32, body)
    })
}
