use super::{
    AccountRecord, CharacterRecord, NativeAccountSnapshot, NativeMysqlStore, StoreError, roles,
};
use crate::town_entry::EntryPacket;
use mysql::{TxOpts, params, prelude::Queryable};
use serde_json::Value;

pub struct PreparedSessionCommand {
    pub snapshot: NativeAccountSnapshot,
    pub character: CharacterRecord,
    pub packets: Vec<EntryPacket>,
}
pub struct PreparedTutorialCommand {
    pub prepared: PreparedSessionCommand,
    pub runtime: crate::room_loading::RoomRuntime,
    pub adventure: crate::adventure_session::AdventureSession,
}
#[derive(Clone, Copy)]
pub enum TownRestOperation<'a> {
    Update,
    Leave,
    Recover(&'a [u8]),
}
struct SessionMutation {
    globals: Value,
    character: CharacterRecord,
    packets: Vec<EntryPacket>,
    mailbox: Option<Value>,
}

impl NativeMysqlStore {
    /// Exactly one already planned original CommitCharacterState boundary.
    /// Callers keep separate original commits separate, including partial failure.
    pub(crate) fn commit_exit_character(
        &self,
        expected: &CharacterRecord,
        candidate: &CharacterRecord,
    ) -> Result<PreparedSessionCommand, StoreError> {
        self.prepare_session_command(expected, |snapshot, _| {
            if candidate.id != expected.id || candidate.account_id != expected.account_id {
                return Err(StoreError::InvalidRecord);
            }
            Ok((snapshot.globals.clone(), candidate.clone(), Vec::new()))
        })
    }
    /// One original source store boundary. Recover's outer Update is a second
    /// call, so its failure cannot retract the already published core reply.
    pub fn prepare_town_rest(
        &self,
        expected: &CharacterRecord,
        cache: Option<&crate::town_rest::TownRestCache>,
        operation: TownRestOperation<'_>,
        context: &crate::town_rest::TownRestContext<'_>,
    ) -> Result<
        (
            PreparedSessionCommand,
            Option<crate::town_rest::TownRestCache>,
        ),
        StoreError,
    > {
        let mut next_cache = cache.cloned();
        let prepared = self.prepare_session_command(expected, |snapshot, row| {
            let context = crate::town_rest::TownRestContext {
                store_ok: true,
                ..*context
            };
            let plan = match operation {
                TownRestOperation::Update => {
                    crate::town_rest::update(snapshot, Some(row), cache, &context)?
                }
                TownRestOperation::Leave => crate::town_rest::leave(
                    snapshot,
                    Some(row),
                    &row.account_id,
                    row.id,
                    cache,
                    &context,
                )?,
                TownRestOperation::Recover(body) => {
                    crate::town_rest::plan9(snapshot, Some(row), cache, body, &context)?
                }
            };
            next_cache = plan.cache;
            Ok((
                snapshot.globals.clone(),
                plan.character.ok_or(StoreError::InvalidRecord)?,
                plan.packets,
            ))
        })?;
        Ok((prepared, next_cache))
    }

    pub fn prepare_ordinary3_entry(
        &self,
        expected: &CharacterRecord,
        runtime: &crate::room_loading::RoomRuntime,
        body: &[u8],
        now: i64,
        entered_ticks: i64,
        guild: (u32, u32),
    ) -> Result<(PreparedSessionCommand, crate::room_loading::RoomRuntime), StoreError> {
        let mut next = runtime.clone();
        let prepared = self.prepare_session_command(expected, |snapshot, row| {
            let profile = crate::adventure::NativeAdventureProfile::from_snapshot(snapshot, now)?;
            let premium =
                crate::premium_state::PremiumView::read(&snapshot.globals, &snapshot.account.id)?;
            let actor = crate::entry_actor::ActorContext {
                region: 99,
                channel: 14,
                adventure_name: &profile.name,
                adventure_level: profile.level,
                has_room: true,
                black_diamond: false,
                skill_contract: premium.skill_contract(now),
                speech_standing: crate::social_state::standing(
                    &snapshot.globals,
                    &snapshot.account.id,
                    i32::from(row.id),
                )?,
                guild_id: guild.0,
                guild_group: guild.1,
            };
            let plan = crate::ordinary3_entry::plan(
                snapshot,
                row,
                body,
                &crate::ordinary3_entry::Ordinary3Context {
                    selected: true,
                    current_owner: true,
                    now,
                    entered_ticks,
                    loopback: true,
                    runtime,
                    actor: &actor,
                },
            )?;
            next = plan.runtime;
            Ok((snapshot.globals.clone(), plan.character, plan.packets))
        })?;
        Ok((prepared, next))
    }

    pub fn prepare_tutorial_life(
        &self,
        expected: &CharacterRecord,
        runtime: &crate::room_loading::RoomRuntime,
        opcode: u16,
        body: &[u8],
        now: i64,
    ) -> Result<(PreparedSessionCommand, crate::room_loading::RoomRuntime), StoreError> {
        let mut next = runtime.clone();
        let prepared = self.prepare_session_command(expected, |snapshot, row| {
            let plan = match opcode {
                40 => crate::tutorial_life::plan40(row, runtime, true, body)?,
                41 => crate::tutorial_life::plan41(row, runtime, true, body, now)?,
                _ => return Err(StoreError::InvalidRecord),
            };
            next = plan.runtime;
            Ok((snapshot.globals.clone(), plan.character, plan.packets))
        })?;
        Ok((prepared, next))
    }

    pub fn prepare_tutorial_finish(
        &self,
        expected: &CharacterRecord,
        runtime: &crate::room_loading::RoomRuntime,
        opcode: u16,
        body: &[u8],
    ) -> Result<(PreparedSessionCommand, crate::room_loading::RoomRuntime), StoreError> {
        let mut next = runtime.clone();
        let prepared = self.prepare_session_command(expected, |snapshot, row| {
            let plan = match opcode {
                46 => crate::tutorial_finish::plan46(row, runtime, true)?,
                117 => crate::tutorial_finish::plan117(row, runtime, true, body)?,
                _ => return Err(StoreError::InvalidRecord),
            };
            next = plan.runtime;
            Ok((snapshot.globals.clone(), plan.character, plan.packets))
        })?;
        Ok((prepared, next))
    }

    pub fn prepare_tutorial_command(
        &self,
        context: &crate::adventure_session::AdventureCommandContext<'_>,
        opcode: u16,
        body: &[u8],
    ) -> Result<PreparedTutorialCommand, StoreError> {
        let mut next_runtime = context.runtime.clone();
        let mut next_cache = context.cache.clone();
        let prepared = self.prepare_session_command_inner(
            context.before,
            opcode == 39,
            |snapshot, row, prior_mailbox| {
                let (globals, mut character, mut runtime, mut packets, mastery) = if opcode == 39 {
                    let plan = crate::tutorial_combat::plan39(
                        snapshot,
                        row,
                        context.runtime,
                        true,
                        body,
                        context.now,
                        crate::room_session::combat_entropy()?,
                    )?;
                    (
                        plan.globals,
                        plan.character,
                        plan.runtime,
                        plan.packets,
                        plan.last_mastery_experience,
                    )
                } else if opcode == 43 {
                    let plan = crate::tutorial_combat::plan43(
                        snapshot,
                        row,
                        context.runtime,
                        true,
                        body,
                        context.now,
                    )?;
                    (
                        plan.globals,
                        plan.character,
                        plan.runtime,
                        plan.packets,
                        None,
                    )
                } else {
                    return Err(StoreError::InvalidRecord);
                };
                let mut mailbox = prior_mailbox.cloned();
                if row.level < 100 && character.level >= 100 {
                    let mail = crate::mailbox::prepare_level100_mail(
                        prior_mailbox,
                        &character,
                        context.now,
                    )?;
                    character = mail.character;
                    mailbox = mail.document;
                    // Source ApplyTicketRow runs after a repaired delivery flag.
                    runtime.accepted_quests = crate::quests::accepted_ids(&character.state()?)?;
                    if mail.notifications.created {
                        packets.push(EntryPacket {
                            class: 0,
                            opcode: 99,
                            body: mail.notifications.after.to_le_bytes().to_vec(),
                            compressed: false,
                        });
                    }
                }
                if let Some(packet) = crate::tutorial_combat::expert_level_packet(row, &character)?
                {
                    packets.push(packet);
                }
                let next = NativeAccountSnapshot {
                    revision: snapshot.revision,
                    globals,
                    account: snapshot.account.clone(),
                    characters: snapshot
                        .characters
                        .iter()
                        .map(|r| {
                            if r.id == row.id {
                                character.clone()
                            } else {
                                r.clone()
                            }
                        })
                        .collect(),
                };
                let mut cache = context.cache.clone();
                if let Some(total) = mastery {
                    cache.last_mastery_experience = total;
                }
                let post = crate::adventure_session::after_tutorial_command(
                    &next,
                    &character,
                    &crate::adventure_session::AdventureCommandContext {
                        before: row,
                        runtime: &runtime,
                        cache: &cache,
                        now: context.now,
                        guild: context.guild,
                    },
                )?;
                packets.extend(post.packets);
                next_runtime = runtime;
                next_cache = post.cache;
                Ok(SessionMutation {
                    globals: post.globals,
                    character,
                    packets,
                    mailbox,
                })
            },
        )?;
        Ok(PreparedTutorialCommand {
            prepared,
            runtime: next_runtime,
            adventure: next_cache,
        })
    }

    pub fn prepare_town_exit_command(
        &self,
        expected: &CharacterRecord,
        runtime: &crate::room_loading::RoomRuntime,
        opcode: u16,
        body: &[u8],
        now: i64,
        guild: (u32, u32),
    ) -> Result<(PreparedSessionCommand, crate::room_loading::RoomRuntime), StoreError> {
        let mut next = runtime.clone();
        let prepared = self.prepare_session_command(expected, |snapshot, row| {
            let profile = crate::adventure::NativeAdventureProfile::from_snapshot(snapshot, now)?;
            let premium =
                crate::premium_state::PremiumView::read(&snapshot.globals, &snapshot.account.id)?;
            let actor = crate::entry_actor::ActorContext {
                region: 99,
                channel: 14,
                adventure_name: &profile.name,
                adventure_level: profile.level,
                has_room: true,
                black_diamond: false,
                skill_contract: premium.skill_contract(now),
                speech_standing: crate::social_state::standing(
                    &snapshot.globals,
                    &snapshot.account.id,
                    i32::from(row.id),
                )?,
                guild_id: guild.0,
                guild_group: guild.1,
            };
            let view = runtime.exit_view();
            let context = crate::town_exit::TownExitContext {
                selected: true,
                current_owner: true,
                now,
                runtime: &view,
                actor: &actor,
            };
            let plan = if opcode == 42 {
                crate::town_exit::plan(snapshot, row, body, &context)?
            } else {
                crate::town_exit::appearance_after_readiness(row, opcode, body, &context)?
            };
            next.apply_exit(plan.runtime);
            Ok((snapshot.globals.clone(), plan.character, plan.packets))
        })?;
        Ok((prepared, next))
    }

    pub fn prepare_room_loading(
        &self,
        expected: &CharacterRecord,
        runtime: &crate::room_loading::RoomRuntime,
        now: i64,
    ) -> Result<(PreparedSessionCommand, crate::room_loading::RoomRuntime), StoreError> {
        let mut next = runtime.clone();
        let prepared = self.prepare_session_command(expected, |snapshot, row| {
            let premium =
                crate::premium_state::PremiumView::read(&snapshot.globals, &snapshot.account.id)?;
            // Ordinary town admission currently permits only default festival
            // privilege and no DevilServices. Tutorial entries have group zero,
            // no special run and no pending on-entry story quest.
            let context = crate::room_loading::RoomLoadingContext {
                current_owner: true,
                now,
                has_room: true,
                room_type: Some(128),
                skill_contract: premium.skill_contract(now),
                privilege_enabled: false,
                privilege_until: 0,
            };
            let mut plan = crate::room_loading::plan_loading(Some(row), runtime, &context)?;
            let mut character = row.clone();
            if plan.accepted {
                let complete = crate::tutorial_combat::complete_native_room(row, &plan.runtime)?;
                character = complete.character;
                plan.runtime = complete.runtime;
                plan.packets.extend(complete.packets);
                if let Some(life) = crate::room_loading::preserved_life(&character, &plan.runtime) {
                    plan.packets.push(life);
                }
            }
            next = plan.runtime;
            Ok((snapshot.globals.clone(), character, plan.packets))
        })?;
        Ok((prepared, next))
    }

    pub fn prepare_room_transition(
        &self,
        expected: &CharacterRecord,
        runtime: &crate::room_loading::RoomRuntime,
        body: &[u8],
        now: i64,
    ) -> Result<(PreparedSessionCommand, crate::room_loading::RoomRuntime), StoreError> {
        let mut next = runtime.clone();
        let prepared = self.prepare_session_command(expected, |snapshot, row| {
            if crate::ordinary_catalog::native_ordinary(runtime.dungeon_id) {
                let plan = crate::ordinary3_room::plan(
                    row,
                    body,
                    &crate::ordinary3_room::Ordinary3RoomContext {
                        selected: true,
                        current_owner: true,
                        now,
                        loopback: true,
                        siroco_chain_quest: runtime.siroco_chain_quest,
                        runtime,
                    },
                )?;
                next = plan.runtime;
                return Ok((snapshot.globals.clone(), plan.character, plan.packets));
            }
            let view = runtime.transition_view();
            let plan = crate::room_transition::plan(
                row,
                body,
                &crate::room_transition::RoomTransitionContext {
                    selected: true,
                    current_owner: true,
                    now,
                    runtime: &view,
                },
            )?;
            next.apply_transition(plan.runtime);
            Ok((snapshot.globals.clone(), plan.character, plan.packets))
        })?;
        Ok((prepared, next))
    }

    pub fn prepare_completion_projection(
        &self,
        expected: &CharacterRecord,
        now: i64,
        guild: (u32, u32),
    ) -> Result<PreparedSessionCommand, StoreError> {
        self.prepare_session_command(expected, |snapshot, row| {
            let profile = crate::adventure::NativeAdventureProfile::from_snapshot(snapshot, now)?;
            let premium =
                crate::premium_state::PremiumView::read(&snapshot.globals, &snapshot.account.id)?;
            let context = crate::entry_actor::ActorContext {
                region: 99,
                channel: 14,
                adventure_name: &profile.name,
                adventure_level: profile.level,
                has_room: true,
                black_diamond: false,
                skill_contract: premium.skill_contract(now),
                speech_standing: crate::social_state::standing(
                    &snapshot.globals,
                    &snapshot.account.id,
                    i32::from(row.id),
                )?,
                guild_id: guild.0,
                guild_group: guild.1,
            };
            let plan = crate::completion_projection::plan(snapshot, row, now, &context)?;
            Ok((snapshot.globals.clone(), plan.character, plan.packets))
        })
    }

    pub fn prepare_social_blocks(
        &self,
        expected: &CharacterRecord,
        context: &crate::tutorial_bootstrap::TutorialBootstrapContext<'_>,
        guild: (u32, u32),
    ) -> Result<
        (
            PreparedSessionCommand,
            Option<crate::tutorial_bootstrap::TutorialRuntime>,
        ),
        StoreError,
    > {
        let mut runtime = None;
        let prepared = self.prepare_session_command(expected, |snapshot, row| {
            let mut packets = vec![EntryPacket {
                class: 1,
                opcode: 120,
                body: crate::social_state::block_list_body(
                    &snapshot.globals,
                    &snapshot.account.id,
                )?,
                compressed: false,
            }];
            let Some(plan) = crate::tutorial_bootstrap::plan_bootstrap(row, context)? else {
                return Ok((snapshot.globals.clone(), row.clone(), packets));
            };
            let profile =
                crate::adventure::NativeAdventureProfile::from_snapshot(snapshot, context.now)?;
            let premium =
                crate::premium_state::PremiumView::read(&snapshot.globals, &snapshot.account.id)?;
            let actor = crate::entry_actor::ActorContext {
                region: context.region,
                channel: context.channel,
                adventure_name: &profile.name,
                adventure_level: profile.level,
                has_room: context.legacy_room,
                black_diamond: false,
                skill_contract: premium.skill_contract(context.now),
                speech_standing: crate::social_state::standing(
                    &snapshot.globals,
                    &snapshot.account.id,
                    i32::from(row.id),
                )?,
                guild_id: guild.0,
                guild_group: guild.1,
            };
            packets.extend(plan.before_profile);
            packets.extend(crate::dungeon_entry::profile(
                snapshot,
                &plan.character,
                &actor,
                context.now,
                plan.route.dungeon,
                plan.permission5,
            )?);
            packets.extend(plan.after_profile);
            runtime = Some(plan.runtime);
            Ok((snapshot.globals.clone(), plan.character, packets))
        })?;
        Ok((prepared, runtime))
    }

    pub fn prepare_tutorial_flags(
        &self,
        expected: &CharacterRecord,
        body: &[u8],
        now: i64,
        context: &crate::tutorial_flags::TutorialContext<'_>,
    ) -> Result<PreparedSessionCommand, StoreError> {
        self.prepare_session_command(expected, |snapshot, row| {
            let mut plan =
                crate::tutorial_flags::plan143(snapshot, Some(row), body, now, *context)?;
            let character = plan.character.ok_or(StoreError::InvalidRecord)?;
            // The source keeps shared fixed materials in its transient role
            // view. SQL stores only their account pool. Rebuild the full bag
            // from that same owner snapshot when the 7115 receipt publishes it.
            for packet in &mut plan.packets {
                if packet.class == 0 && packet.opcode == 13 && packet.body.first() == Some(&0) {
                    packet.body = crate::inventory::main_bag_body(snapshot, &character, now)?;
                }
            }
            Ok((plan.globals, character, plan.packets))
        })
    }

    /// Lock the owner ledger before planning a session write. No response may
    /// leave the caller until the character and world commit has succeeded.
    pub(crate) fn prepare_session_command<F>(
        &self,
        expected: &CharacterRecord,
        plan: F,
    ) -> Result<PreparedSessionCommand, StoreError>
    where
        F: FnOnce(
            &NativeAccountSnapshot,
            &CharacterRecord,
        ) -> Result<(Value, CharacterRecord, Vec<EntryPacket>), StoreError>,
    {
        self.prepare_session_command_inner(expected, false, |snapshot, row, _| {
            let (globals, character, packets) = plan(snapshot, row)?;
            Ok(SessionMutation {
                globals,
                character,
                packets,
                mailbox: None,
            })
        })
    }

    fn prepare_session_command_inner<F>(
        &self,
        expected: &CharacterRecord,
        with_mailbox: bool,
        plan: F,
    ) -> Result<PreparedSessionCommand, StoreError>
    where
        F: FnOnce(
            &NativeAccountSnapshot,
            &CharacterRecord,
            Option<&Value>,
        ) -> Result<SessionMutation, StoreError>,
    {
        let invalid = || StoreError::InvalidRecord;
        let mut sql = Self::connection(&self.config)?;
        Self::require_schema(&mut sql)?;
        let mut tx = sql
            .start_transaction(TxOpts::default())
            .map_err(|_| StoreError::Unavailable)?;
        let (revision, raw): (i64, String) = tx
            .query_first(
                "SELECT revision,globals_json FROM cn100_world WHERE singleton=1 FOR UPDATE",
            )
            .map_err(|_| StoreError::Unavailable)?
            .ok_or_else(invalid)?;
        let stored_mailbox: Option<(i64, String)> = if with_mailbox {
            tx.query_first("SELECT revision,payload FROM cn100_documents WHERE document_key='auction-mailbox' FOR UPDATE")
                .map_err(|_|StoreError::Unavailable)?
        } else {
            None
        };
        if stored_mailbox
            .as_ref()
            .is_some_and(|(revision, _)| *revision < 0)
        {
            return Err(invalid());
        }
        let prior_mailbox: Option<Value> = stored_mailbox
            .as_ref()
            .map(|(_, raw)| serde_json::from_str(raw).map_err(|_| invalid()))
            .transpose()?;
        let raw_account: String = tx
            .exec_first(
                "SELECT snapshot_json FROM cn100_accounts WHERE account_id=:id",
                params! {"id"=>&expected.account_id},
            )
            .map_err(|_| StoreError::Unavailable)?
            .ok_or_else(invalid)?;
        let account: AccountRecord = serde_json::from_str(&raw_account).map_err(|_| invalid())?;
        if revision < 0 || account.id != expected.account_id {
            return Err(invalid());
        }
        let globals: Value = serde_json::from_str(&raw).map_err(|_| invalid())?;
        let mut characters = roles::read_roles(&mut tx)?;
        characters.retain(|row| row.account_id == account.id);
        characters.sort_by_key(|row| (row.slot, row.id));
        let index = characters
            .iter()
            .position(|row| row.id == expected.id)
            .ok_or_else(invalid)?;
        if characters[index] != *expected {
            return Err(StoreError::RevisionConflict);
        }
        let raw_character: String = tx.exec_first(
            "SELECT snapshot_json FROM cn100_characters WHERE character_id=:id AND account_id=:account",
            params!{"id"=>expected.id,"account"=>&expected.account_id},
        ).map_err(|_| StoreError::Unavailable)?.ok_or_else(invalid)?;
        let mut snapshot = NativeAccountSnapshot {
            revision,
            globals,
            account,
            characters,
        };
        let SessionMutation {
            globals,
            character,
            packets,
            mailbox,
        } = plan(&snapshot, expected, prior_mailbox.as_ref())?;
        if !globals.is_object()
            || character.id != expected.id
            || character.account_id != expected.account_id
            || character.slot != expected.slot
        {
            return Err(invalid());
        }
        if !with_mailbox && mailbox.is_some() {
            return Err(invalid());
        }
        crate::legacy_fixed::preserve_globals(&snapshot.globals, &globals)?;
        crate::legacy_fixed::preserve_row(&snapshot.globals, expected, &character)?;
        let mailbox_changed = mailbox != prior_mailbox;
        let changed = globals != snapshot.globals || character != *expected || mailbox_changed;
        if changed {
            if mailbox_changed {
                let payload = mailbox.as_ref().ok_or_else(invalid)?.to_string();
                match stored_mailbox.as_ref() {
                    Some((revision,_)) => {
                        tx.exec_drop("UPDATE cn100_documents SET revision=:next,payload=:payload WHERE document_key='auction-mailbox' AND revision=:old",
                            params!{"next"=>revision.checked_add(1).ok_or_else(invalid)?,"payload"=>&payload,"old"=>revision})
                            .map_err(|_|StoreError::Unavailable)?;
                        if tx.affected_rows()!=1 { return Err(StoreError::RevisionConflict); }
                    }
                    None => tx.exec_drop("INSERT INTO cn100_documents(document_key,revision,payload) VALUES('auction-mailbox',1,:payload)",
                        params!{"payload"=>&payload}).map_err(|_|StoreError::Unavailable)?,
                }
            }
            if character != *expected {
                tx.exec_drop(
                    "UPDATE cn100_characters SET snapshot_json=:row WHERE character_id=:id AND account_id=:account AND snapshot_json=:old",
                    params!{"row"=>serde_json::to_string(&character).map_err(|_|invalid())?,"id"=>character.id,"account"=>&character.account_id,"old"=>raw_character},
                ).map_err(|_|StoreError::Unavailable)?;
                if tx.affected_rows() != 1 {
                    return Err(StoreError::RevisionConflict);
                }
            }
            let next = revision.checked_add(1).ok_or_else(invalid)?;
            tx.exec_drop(
                "UPDATE cn100_world SET revision=:next,globals_json=:globals WHERE singleton=1 AND revision=:old",
                params!{"next"=>next,"globals"=>globals.to_string(),"old"=>revision},
            ).map_err(|_|StoreError::Unavailable)?;
            if tx.affected_rows() != 1 {
                return Err(StoreError::RevisionConflict);
            }
            snapshot.revision = next;
        }
        snapshot.globals = globals;
        snapshot.characters[index] = character.clone();
        tx.commit().map_err(|_| StoreError::CommitOutcomeUnknown)?;
        Ok(PreparedSessionCommand {
            snapshot,
            character,
            packets,
        })
    }
}

#[cfg(test)]
mod synthetic_exit_persistence_test {
    use super::*;
    use crate::store::NativeMysqlConfig;
    use serde_json::json;
    use std::{
        collections::BTreeMap,
        env,
        net::{Ipv4Addr, SocketAddr},
    };

    pub(super) fn isolated_config() -> NativeMysqlConfig {
        let port = env::var("SYNTHETIC_STORE_PORT")
            .expect("isolated store port")
            .parse::<u16>()
            .expect("valid isolated store port");
        let database = env::var("SYNTHETIC_STORE_DATABASE").expect("isolated store database");
        let username = env::var("SYNTHETIC_STORE_USERNAME").expect("isolated store username");
        let password = env::var("SYNTHETIC_STORE_PASSWORD").expect("isolated store password");
        NativeMysqlConfig::local(
            SocketAddr::from((Ipv4Addr::LOCALHOST, port)),
            &database,
            &username,
            password,
        )
        .expect("valid isolated store config")
    }

    pub(super) fn seed_pair(sql: &mut mysql::Conn, owner: &str, id: u16) {
        let account = AccountRecord {
            id: owner.into(),
            created: 0,
            password_hash: None,
            other: BTreeMap::new(),
        };
        let row = CharacterRecord {
            id,
            account_id: owner.into(),
            slot: 0,
            name: format!("Synthetic{id}"),
            level: 1,
            job: 0,
            state_json: r#"{ "synthetic_stage": 0 }"#.into(),
            favorite_slot: 0,
            other: BTreeMap::new(),
        };
        sql.exec_drop(
            "INSERT INTO cn100_accounts(account_id,ordinal_value,snapshot_json) VALUES(:id,:ordinal,:payload)",
            params! {
                "id" => owner,
                "ordinal" => id,
                "payload" => serde_json::to_string(&account).unwrap(),
            },
        )
        .unwrap_or_else(|_| panic!("isolated account fixture insert failed"));
        sql.exec_drop(
            "INSERT INTO cn100_characters(character_id,account_id,slot_value,character_name,ordinal_value,snapshot_json) VALUES(:id,:owner,:slot,:name,:ordinal,:payload)",
            params! {
                "id" => id,
                "owner" => owner,
                "slot" => 0,
                "name" => &row.name,
                "ordinal" => id,
                "payload" => serde_json::to_string(&row).unwrap(),
            },
        )
        .unwrap_or_else(|_| panic!("isolated character fixture insert failed"));
    }

    #[test]
    #[ignore = "requires a new isolated MySQL schema; targeted workflow only"]
    fn synthetic_exit_row_cas_and_independent_commit_recovery() {
        let store = NativeMysqlStore::initialize_empty(isolated_config()).unwrap();
        let mut sql = NativeMysqlStore::connection(&isolated_config()).unwrap();
        seed_pair(&mut sql, "synthetic-a", 1);
        seed_pair(&mut sql, "synthetic-b", 2);

        let other = NativeMysqlStore::open(isolated_config()).unwrap();
        let initial_a = store.account_snapshot("synthetic-a").unwrap();
        let initial_b = other.account_snapshot("synthetic-b").unwrap();
        let first_mail = json!({"Mails": [], "NextId": 1, "SyntheticMetadata": "unchanged"});
        let empty_mail = store.load_journey_document().unwrap();
        let mail = store
            .save_ordinary3_mail_document(&empty_mail, first_mail.clone())
            .unwrap();
        assert_eq!(mail.revision, 1);
        assert_eq!(store.world_revision().unwrap(), 0);

        let mut first = initial_a.characters[0].clone();
        first.state_json = r#"{ "synthetic_stage": 1 }"#.into();
        let first_step = store
            .commit_exit_character(&initial_a.characters[0], &first)
            .unwrap();
        assert_eq!(first_step.snapshot.revision, 1);
        assert_eq!(first_step.character, first);
        assert!(first_step.packets.is_empty());

        let mut second_owner = initial_b.characters[0].clone();
        second_owner.state_json = r#"{ "synthetic_stage": 8 }"#.into();
        let second_owner_step = other
            .commit_exit_character(&initial_b.characters[0], &second_owner)
            .unwrap();
        assert_eq!(second_owner_step.snapshot.revision, 2);
        assert_eq!(second_owner_step.character, second_owner);

        let mut second = first.clone();
        second.state_json = r#"{ "synthetic_stage": 2 }"#.into();
        let mut different_raw = first.clone();
        different_raw.state_json = json!({"synthetic_stage": 1}).to_string();
        assert!(matches!(
            store.commit_exit_character(&different_raw, &second),
            Err(StoreError::RevisionConflict)
        ));
        assert!(matches!(
            store.commit_exit_character(&initial_a.characters[0], &second),
            Err(StoreError::RevisionConflict)
        ));
        let mut invalid_candidate = second.clone();
        invalid_candidate.account_id = "synthetic-b".into();
        assert!(matches!(
            store.commit_exit_character(&first, &invalid_candidate),
            Err(StoreError::InvalidRecord)
        ));
        let mut invalid_slot = second.clone();
        invalid_slot.slot = 1;
        assert!(matches!(
            store.commit_exit_character(&first, &invalid_slot),
            Err(StoreError::InvalidRecord)
        ));

        sql.query_drop(
            "ALTER TABLE cn100_world ADD CONSTRAINT synthetic_exit_revision_fault CHECK (revision < 3)",
        )
        .unwrap_or_else(|_| panic!("isolated exit fault setup failed"));
        assert!(matches!(
            store.commit_exit_character(&first, &second),
            Err(StoreError::Unavailable)
        ));
        let retained_a = other.account_snapshot("synthetic-a").unwrap();
        let retained_b = store.account_snapshot("synthetic-b").unwrap();
        assert_eq!(retained_a.revision, 2);
        assert_eq!(retained_a.characters, vec![first.clone()]);
        assert_eq!(retained_b.characters, vec![second_owner.clone()]);
        let retained_mail = store.load_journey_document().unwrap();
        assert_eq!(retained_mail.revision, 1);
        assert_eq!(retained_mail.document.as_ref(), Some(&first_mail));
        sql.query_drop("ALTER TABLE cn100_world DROP CHECK synthetic_exit_revision_fault")
            .unwrap_or_else(|_| panic!("isolated exit fault cleanup failed"));
        drop(sql);

        let second_step = store.commit_exit_character(&first, &second).unwrap();
        assert_eq!(second_step.snapshot.revision, 3);
        assert_eq!(second_step.character, second);
        let unchanged = other.commit_exit_character(&second, &second).unwrap();
        assert_eq!(unchanged.snapshot.revision, 3);
        assert!(unchanged.packets.is_empty());

        let reopened = NativeMysqlStore::open(isolated_config()).unwrap();
        let durable_a = reopened.account_snapshot("synthetic-a").unwrap();
        let durable_b = reopened.account_snapshot("synthetic-b").unwrap();
        let durable_mail = reopened.load_journey_document().unwrap();
        assert_eq!(durable_a.revision, 3);
        assert_eq!(durable_b.revision, 3);
        assert_eq!(durable_a.characters, vec![second]);
        assert_eq!(durable_b.characters, vec![second_owner]);
        assert_eq!(durable_mail.revision, 1);
        assert_eq!(durable_mail.document.as_ref(), Some(&first_mail));
    }
}

#[cfg(test)]
mod synthetic_life_rejection_test {
    use super::{
        NativeMysqlStore, StoreError,
        synthetic_exit_persistence_test::{isolated_config, seed_pair},
    };
    use crate::{
        revival_refill::{self, Context},
        room_loading::RoomRuntime,
    };
    use serde_json::json;

    #[test]
    #[ignore = "requires a new isolated MySQL schema; targeted workflow only"]
    fn synthetic_life_rejection_preserves_role_and_runtime() {
        let store = NativeMysqlStore::initialize_empty(isolated_config()).unwrap();
        let mut sql = NativeMysqlStore::connection(&isolated_config()).unwrap();
        seed_pair(&mut sql, "synthetic-owner", 1);
        drop(sql);

        let before = store.account_snapshot("synthetic-owner").unwrap();
        let row = before.characters[0].clone();
        assert_eq!(before.revision, 0);
        let before_document = store.load_journey_document().unwrap();

        // This is an existing registered ordinary runtime, never a new admission.
        let runtime = RoomRuntime {
            dungeon_id: 3,
            phase: "Dungeon".to_owned(),
            ..RoomRuntime::default()
        };
        let mut dead = runtime.clone();
        dead.player_dead = true;
        let mut settled = dead.clone();
        settled.settlement_started = true;
        let mut town = dead.clone();
        town.phase = "Town".to_owned();

        // Only malformed empty inputs; do not construct a valid life action.
        for state in [runtime.clone(), dead, settled, town] {
            for operation in [40, 41] {
                let (prepared, after) = store
                    .prepare_tutorial_life(&row, &state, operation, &[], 0)
                    .unwrap();
                assert_eq!(prepared.snapshot.revision, 0);
                assert_eq!(prepared.character, row);
                assert_eq!(after, state);
            }
        }

        for (selected, owner, phase) in [
            (Some(&row), false, "Dungeon"),
            (Some(&row), true, "CharacterList"),
            (None, true, "Town"),
            (Some(&row), true, "Town"),
        ] {
            let outcome = revival_refill::execute(
                &store,
                selected,
                &[],
                &Context {
                    current_owner: owner,
                    phase,
                    now: 0,
                    retained_snapshot: Some(&before),
                    fixed_revision: None,
                },
            )
            .unwrap();
            assert!(outcome.prepared.is_none());
        }

        let mut stale = row.clone();
        stale.state_json = json!({"synthetic_stage": 0}).to_string();
        assert!(matches!(
            store.prepare_tutorial_life(&stale, &runtime, 41, &[], 0),
            Err(StoreError::RevisionConflict)
        ));

        let reopened = NativeMysqlStore::open(isolated_config()).unwrap();
        let durable = reopened.account_snapshot(&row.account_id).unwrap();
        let durable_document = reopened.load_journey_document().unwrap();
        assert_eq!(durable.revision, 0);
        assert_eq!(durable.characters, before.characters);
        assert_eq!(durable.globals, before.globals);
        assert_eq!(durable_document.revision, before_document.revision);
        assert_eq!(durable_document.document, before_document.document);
    }
}
