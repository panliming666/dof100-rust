//! Atomic C16 admission for native ordinary parties. No mutation is published
//! until every member has a matching live row and an admitted base route.
use super::*;
use crate::ordinary3_entry::{Ordinary3Context, plan};
use crate::room_loading::RoomRuntime;

type Member<'a> = (&'a CharacterRecord, &'a RoomRuntime, (u32, u32));
type Entry = (PreparedSessionCommand, RoomRuntime);

fn compatible(rows: &[Member<'_>]) -> bool {
    (2..=4).contains(&rows.len())
        && rows.iter().enumerate().all(|(index, (row, rt, _))| {
            rt.phase == "Town"
                && (rt.town, rt.area) == (rows[0].1.town, rows[0].1.area)
                && rows[..index]
                    .iter()
                    .all(|(other, _, _)| other.id != row.id && other.account_id != row.account_id)
        })
}

impl NativeMysqlStore {
    pub(crate) fn prepare_party_entry(
        &self,
        party: &crate::ordinary_party::Party,
        members: &[Member<'_>],
        body: &[u8],
        now: i64,
        ticks: i64,
    ) -> Result<Option<Vec<Entry>>, StoreError> {
        self.launch_config()
            .require_live_startup_ready()
            .map_err(|_| StoreError::InvalidRecord)?;
        if !compatible(members)
            || body.len() < 5
            || party.members.len() != members.len()
            || !party
                .members
                .iter()
                .zip(members)
                .all(|(owner, (row, _, _))| {
                    owner.character == row.id && owner.account == row.account_id
                })
        {
            return Ok(None);
        }
        let dungeon = u32::from_le_bytes(body[..4].try_into().unwrap());
        if !crate::ordinary_catalog::native_ordinary(dungeon) {
            return Ok(None);
        }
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
        if revision < 0 {
            return Err(invalid());
        }
        let next = revision.checked_add(1).ok_or_else(invalid)?;
        let globals: Value = serde_json::from_str(&raw).map_err(|_| invalid())?;
        let roles = roles::read_roles(&mut tx)?;
        let mut result: Vec<Entry> = Vec::with_capacity(members.len());
        for &(row, runtime, guild) in members {
            let raw_account: String = tx
                .exec_first(
                    "SELECT snapshot_json FROM cn100_accounts WHERE account_id=:id",
                    params! {"id"=>&row.account_id},
                )
                .map_err(|_| StoreError::Unavailable)?
                .ok_or_else(invalid)?;
            let account: AccountRecord =
                serde_json::from_str(&raw_account).map_err(|_| invalid())?;
            if account.id != row.account_id {
                return Err(invalid());
            }
            let mut characters: Vec<_> = roles
                .iter()
                .filter(|r| r.account_id == account.id)
                .cloned()
                .collect();
            characters.sort_by_key(|r| (r.slot, r.id));
            let Some(index) = characters.iter().position(|r| r == row) else {
                return Err(StoreError::RevisionConflict);
            };
            let mut snapshot = NativeAccountSnapshot {
                revision,
                globals: globals.clone(),
                account,
                characters,
            };
            let profile = crate::adventure::NativeAdventureProfile::from_snapshot(&snapshot, now)?;
            let actor = crate::ordinary3_exit_session::actor(
                &snapshot,
                row,
                &profile.name,
                profile.level,
                now,
                guild,
            )?;
            let entry = plan(
                &snapshot,
                row,
                body,
                &Ordinary3Context {
                    selected: true,
                    current_owner: true,
                    now,
                    entered_ticks: ticks,
                    loopback: true,
                    runtime,
                    actor: &actor,
                },
            )?;
            // Story routes need independent quest-layer and signed entry authorities.
            let rt = &entry.runtime;
            if !entry.admitted
                || rt.hell86.is_some()
                || rt.campaign86
                || rt.active_dungeon_route.is_some()
                || rt.siroco_chain_quest != 0
                || rt.dungeon_id != dungeon
                || !crate::ordinary3_combat::ordinary_quest_scope(dungeon, &rt.accepted_quests)
                || snapshot
                    .globals
                    .get("DevilServices")
                    .and_then(|v| v.get(&row.account_id))
                    .is_some_and(|v| !v.is_null())
                || result.first().is_some_and(|(_, first)| {
                    (first.map_id, first.dungeon_difficulty, first.pending_room)
                        != (rt.map_id, rt.dungeon_difficulty, rt.pending_room)
                })
            {
                return Ok(None);
            }
            let character = entry.character;
            if character.id != row.id
                || character.account_id != row.account_id
                || character.slot != row.slot
            {
                return Err(invalid());
            }
            crate::legacy_fixed::preserve_row(&globals, row, &character)?;
            snapshot.characters[index] = character.clone();
            snapshot.revision = next;
            result.push((
                PreparedSessionCommand {
                    snapshot,
                    character,
                    packets: entry.packets,
                },
                entry.runtime,
            ));
        }
        // N9 must retain the real party and each member's paid fatigue.
        // Reusing solo N9 here removes peers on the native client.
        let fatigue = result
            .iter()
            .map(|(command, _)| {
                let body = &command
                    .packets
                    .iter()
                    .find(|p| p.class == 0 && p.opcode == 36 && p.body.len() >= 4)
                    .ok_or_else(invalid)?
                    .body;
                Ok((
                    u16::from_le_bytes([body[0], body[1]]),
                    u16::from_le_bytes([body[2], body[3]]),
                ))
            })
            .collect::<Result<Vec<_>, StoreError>>()?;
        let view = crate::ordinary_party::view_with_refresh(party, 99, 14, &fatigue, true)
            .ok_or_else(invalid)?;
        for (command, _) in &mut result {
            command
                .packets
                .iter_mut()
                .find(|p| p.class == 0 && p.opcode == 9)
                .ok_or_else(invalid)?
                .body = view.clone();
        }
        for (command, _) in &result {
            let row = &command.character;
            let expected = members
                .iter()
                .find(|(r, _, _)| r.id == row.id)
                .ok_or_else(invalid)?
                .0;
            let old: String = tx.exec_first(
                "SELECT snapshot_json FROM cn100_characters WHERE character_id=:id AND account_id=:account FOR UPDATE",
                params!{"id"=>row.id,"account"=>&row.account_id}
            ).map_err(|_|StoreError::Unavailable)?.ok_or(StoreError::RevisionConflict)?;
            if serde_json::from_str::<CharacterRecord>(&old).map_err(|_| invalid())? != *expected {
                return Err(StoreError::RevisionConflict);
            }
            tx.exec_drop("UPDATE cn100_characters SET snapshot_json=:payload WHERE character_id=:id AND account_id=:account AND snapshot_json=:old",
                params!{"payload"=>serde_json::to_string(row).map_err(|_|invalid())?,"id"=>row.id,"account"=>&row.account_id,"old"=>old})
                .map_err(|_|StoreError::Unavailable)?;
            if tx.affected_rows() != 1 {
                return Err(StoreError::RevisionConflict);
            }
        }
        tx.exec_drop(
            "UPDATE cn100_world SET revision=:next WHERE singleton=1 AND revision=:old",
            params! {"next"=>next,"old"=>revision},
        )
        .map_err(|_| StoreError::Unavailable)?;
        if tx.affected_rows() != 1 {
            return Err(StoreError::RevisionConflict);
        }
        tx.commit().map_err(|_| StoreError::CommitOutcomeUnknown)?;
        Ok(Some(result))
    }
}
