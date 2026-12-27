//! Post-core assembly shared by ordinary-three C39 and C43 dispatchers.
//!
//! This is a pure plan. In particular it does not turn the earlier N38,
//! experience save, durability save, or Journey document save into a single
//! transaction. The host executes their original boundaries before this step.
use crate::{
    adventure_session::{AdventureCommandContext, AdventureSession, after_tutorial_command},
    mailbox::prepare_mail,
    room_loading::RoomRuntime,
    store::{CharacterRecord, NativeAccountSnapshot, StoreError},
    town_entry::EntryPacket,
    tutorial_combat::expert_level_packet,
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
pub struct OrdinaryNetworkPlan {
    pub character: CharacterRecord,
    pub globals: Value,
    pub cache: AdventureSession,
    /// Independent post-core mailbox candidate. The service must retain the
    /// source document/role commit sequence and its own failure semantics.
    pub mailbox: Option<Value>,
    pub packets: Vec<EntryPacket>,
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
        || context.runtime.dungeon_id != 3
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
        let mail = prepare_mail(context.mailbox, row, context.now)?;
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
    next.characters[index] = character.clone();
    let mut cache = context.cache.clone();
    if let Some(total) = context.core_mastery_experience {
        cache.last_mastery_experience = total;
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
