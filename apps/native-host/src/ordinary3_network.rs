//! Post-core assembly shared by ordinary-three C39 and C43 dispatchers.
//!
//! This is a pure plan. In particular it does not turn the earlier N38,
//! experience save, durability save, or Journey document save into a single
//! transaction. The host executes their original boundaries before this step.
use crate::{
    adventure_session::{AdventureCommandContext, AdventureSession, after_tutorial_command},
    mailbox::prepare_level100_mail,
    ordinary3_combat::{LootItem, OrdinaryCombatContext, plan39_with_outcome},
    ordinary3_pickup::OrdinaryPickupPlan,
    room_loading::RoomRuntime,
    store::{CharacterRecord, NativeAccountSnapshot, StoreError},
    town_entry::EntryPacket,
    tutorial_combat::{CombatEntropy, expert_level_packet},
};
use serde_json::Value;

pub struct OrdinaryNetworkContext<'a> {
    pub before: &'a CharacterRecord,
    pub runtime: &'a RoomRuntime,
    pub cache: &'a AdventureSession,
    pub mailbox: Option<&'a Value>,
    pub current_owner: bool,
    pub opcode: u16,
    pub now: i64,
    pub guild: (u32, u32),
    /// The source SendAsync N37 projection changes this cache during Core.
    /// Pass the actual core result, not a total inferred from final HUD frames.
    pub core_mastery_experience: Option<u64>,
    /// Original timed Arad refresh is a separate authority path.
    pub arad_refresh_at: i64,
}

/// Original SyncAdventureAfterCommandAsync skips stable non-forced commands.
/// An unrelated authority change must not make an empty heartbeat, card UI or
/// picked replay publish challenge HUD updates earlier than the source does.
pub fn adventure_sync_needed(
    before: &CharacterRecord,
    row: &CharacterRecord,
    cache: &AdventureSession,
    opcode: u16,
    now: i64,
) -> Result<bool, StoreError> {
    if before.id != row.id || cache.owner != row.id || before.account_id != row.account_id {
        return Ok(false);
    }
    Ok(cache.day < crate::journey::service_day(now)?
        || before.state_json != row.state_json
        || before.level != row.level
        || matches!(opcode, 34 | 39 | 42 | 46 | 1793..=1805 | 1833..=1836))
}

/// Outcomes of the two independent original saves, supplied by the service
/// after actual SQL. A rejected experience save aborts DispatchAsync; a
/// rejected durability commit is caught by the source and Core continues.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CombatSaveBoundary {
    ExperienceRejected,
    WearRejected,
    Committed,
}
pub struct CombatBoundaryPlan {
    pub character: CharacterRecord,
    pub globals: Value,
    pub runtime: RoomRuntime,
    pub packets: Vec<EntryPacket>,
    pub last_mastery_experience: Option<u64>,
    pub core_completed: bool,
    /// Exact low-level experience-only SaveRosterRow candidate. Wear has its
    /// own CommitCharacterState candidate and never joins this write.
    pub experience_candidate: Option<CharacterRecord>,
    pub wear_candidate: Option<CharacterRecord>,
}
/// Plan the already-published prefix and surviving state at a C39 save
/// boundary. The ordinary base scope has no accepted objective/event writers;
/// their earlier source side effects must be added before expanding admission.
pub fn combat_save_boundary(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    body: &[u8],
    context: &OrdinaryCombatContext<'_>,
    loot: &[LootItem],
    outcome: CombatSaveBoundary,
) -> Result<CombatBoundaryPlan, StoreError> {
    let no_wear = OrdinaryCombatContext {
        runtime: context.runtime,
        current_owner: context.current_owner,
        battle_pass_open: context.battle_pass_open,
        now: context.now,
        wear: CombatEntropy {
            weapon_roll: 1,
            armor_roll: 1,
            armor_part_roll: 0,
        },
        equipment_percent: context.equipment_percent,
        world_percent: context.world_percent,
    };
    let experience = plan39_with_outcome(snapshot, row, body, &no_wear, loot)?;
    let Some(experience_packet) = experience
        .packets
        .iter()
        .position(|packet| packet.class == 0 && packet.opcode == 37)
    else {
        if outcome != CombatSaveBoundary::Committed {
            return Err(StoreError::InvalidRecord);
        }
        return Ok(CombatBoundaryPlan {
            character: experience.character,
            globals: experience.globals,
            runtime: experience.runtime,
            packets: experience.packets,
            last_mastery_experience: experience.last_mastery_experience,
            core_completed: true,
            experience_candidate: None,
            wear_candidate: None,
        });
    };
    let experience_candidate = (row.level < 100).then(|| experience.character.clone());
    if outcome == CombatSaveBoundary::ExperienceRejected {
        // CreditMaxLevelAdventure is a different source writer and failure
        // contract; this AddExp rejection path deliberately covers <100 only.
        if row.level >= 100 {
            return Err(StoreError::InvalidRecord);
        }
        let mut runtime = context.runtime.clone();
        runtime.kills = experience.runtime.kills;
        runtime.ground_drops = experience.runtime.ground_drops;
        return Ok(CombatBoundaryPlan {
            character: row.clone(),
            globals: snapshot.globals.clone(),
            runtime,
            packets: experience
                .packets
                .into_iter()
                .take(experience_packet)
                .collect(),
            last_mastery_experience: None,
            core_completed: false,
            experience_candidate,
            wear_candidate: None,
        });
    }
    let complete = plan39_with_outcome(snapshot, row, body, context, loot)?;
    let wear_candidate =
        (complete.character != experience.character).then(|| complete.character.clone());
    let result = if outcome == CombatSaveBoundary::WearRejected {
        experience
    } else {
        complete
    };
    Ok(CombatBoundaryPlan {
        character: result.character,
        globals: result.globals,
        runtime: result.runtime,
        packets: result.packets,
        last_mastery_experience: result.last_mastery_experience,
        core_completed: true,
        experience_candidate,
        wear_candidate,
    })
}
pub struct OrdinaryNetworkPlan {
    pub character: CharacterRecord,
    pub globals: Value,
    pub cache: AdventureSession,
    /// Independent post-core mailbox candidate. The service must retain the
    /// source document/role commit sequence and its own failure semantics.
    pub mailbox: Option<Value>,
    pub packets: Vec<EntryPacket>,
}
pub struct PickupDocumentAbort {
    pub character: CharacterRecord,
    pub globals: Value,
    pub runtime: RoomRuntime,
    pub packets: Vec<EntryPacket>,
    pub close_transport: bool,
}
/// Original EnsureAuctionState/type failures escape after the successful
/// role/world grant and Picked assignment but before ACK43. SaveAuctionState
/// returning false is a different, non-aborting branch and must not use this.
pub fn abort_pickup_document_load(
    grant: OrdinaryPickupPlan,
) -> Result<PickupDocumentAbort, StoreError> {
    if grant.journey_item_trigger.is_none()
        || !crate::ordinary_catalog::native_ordinary(grant.runtime.dungeon_id)
        || grant.runtime.phase != "Dungeon"
    {
        return Err(StoreError::InvalidRecord);
    }
    Ok(PickupDocumentAbort {
        character: grant.character,
        globals: grant.globals,
        runtime: grant.runtime,
        packets: Vec::new(),
        close_transport: true,
    })
}
/// Assemble only the successfully returned ordinary-three core's suffix.
/// Exceptions from AddExp never reach this point; a rejected durability CAS
/// returns normally and still does. Caller-owned committed state is input.
pub fn after_core(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    context: &OrdinaryNetworkContext<'_>,
) -> Result<OrdinaryNetworkPlan, StoreError> {
    if !matches!(context.opcode, 39 | 43)
        || !crate::ordinary_catalog::native_ordinary(context.runtime.dungeon_id)
        || context.runtime.phase != "Dungeon"
        || !context.current_owner
        || row.id != context.before.id
        || row.account_id != snapshot.account.id
        || (context.arad_refresh_at > 0 && context.now >= context.arad_refresh_at)
    {
        return Err(StoreError::InvalidRecord);
    }
    let mut character = row.clone();
    let mut packets = Vec::new();
    let mut mailbox = None;
    if context.before.level < 100 && row.level >= 100 {
        let mail = prepare_level100_mail(context.mailbox, row, context.now)?;
        character = mail.character;
        mailbox = mail.document;
        if mail.notifications.created {
            packets.push(EntryPacket {
                class: 0,
                opcode: 99,
                body: mail.notifications.after.to_le_bytes().to_vec(),
                compressed: false,
            });
        }
    }
    if let Some(expert) = expert_level_packet(context.before, &character)? {
        packets.push(expert);
    }
    let mut next = snapshot.clone();
    let Some(index) = next.characters.iter().position(|r| r.id == character.id) else {
        return Err(StoreError::InvalidRecord);
    };
    // The supplied snapshot is the committed physical authority. Selected may
    // be an older replay view or include transient fixed rows. Only an actual
    // post-core mail-marker candidate belongs in the projected next roster.
    if character != *row {
        next.characters[index] = character.clone();
    }
    let mut cache = context.cache.clone();
    if let Some(total) = context.core_mastery_experience {
        cache.last_mastery_experience = total;
    }
    if !adventure_sync_needed(
        context.before,
        &character,
        &cache,
        context.opcode,
        context.now,
    )? {
        return Ok(OrdinaryNetworkPlan {
            character,
            globals: next.globals,
            cache,
            mailbox,
            packets,
        });
    }
    let adventure = after_tutorial_command(
        &next,
        &character,
        &AdventureCommandContext {
            before: context.before,
            runtime: context.runtime,
            cache: &cache,
            now: context.now,
            guild: context.guild,
        },
    )?;
    packets.extend(adventure.packets);
    Ok(OrdinaryNetworkPlan {
        character,
        globals: adventure.globals,
        cache: adventure.cache,
        mailbox,
        packets,
    })
}
