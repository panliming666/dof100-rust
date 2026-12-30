use super::{
    AccountRecord, CharacterRecord, NativeAccountSnapshot, NativeMysqlStore, StoreError, roles,
};
use crate::{
    adventure_account::note_login,
    arad_catalog::AradCatalog,
    arad_progress::{advance_campaign, rollover_gabriel},
    arad_roster::synchronize_owned,
    arad_state::AradAccountState,
    challenges::ChallengeCatalog,
    daily_fatigue::normalize_fatigue,
    guild::{GuildRuntime, NativeGuildEntry},
    mailbox::prepare_mail,
    town_entry::{
        EntryPacket, ordinary_entry_packets_with_guild, validate_ordinary_entry_character,
    },
};
use dof100_domain::FatigueDay;
use mysql::{TxOpts, params, prelude::Queryable};
use serde_json::{Value, json};

pub struct PreparedTownEntry {
    pub snapshot: NativeAccountSnapshot,
    pub character: CharacterRecord,
    pub packets: Vec<EntryPacket>,
    pub guild_circles: Value,
    pub scene_guild: u32,
    pub scene_circle: u32,
}
impl NativeMysqlStore {
    /// Every admission body is validated before the single durable commit.
    /// The caller owns the online-session gate until the returned batch is sent.
    pub fn prepare_ordinary_town_entry(
        &self,
        expected: &CharacterRecord,
        now: i64,
        legacy_room: bool,
        options_due: bool,
    ) -> Result<PreparedTownEntry, StoreError> {
        self.prepare_ordinary_town_entry_with_guild(
            expected,
            now,
            legacy_room,
            options_due,
            &GuildRuntime::default(),
        )
    }
    pub fn prepare_ordinary_town_entry_with_guild(
        &self,
        expected: &CharacterRecord,
        now: i64,
        legacy_room: bool,
        options_due: bool,
        guild_runtime: &GuildRuntime,
    ) -> Result<PreparedTownEntry, StoreError> {
        validate_ordinary_entry_character(expected)?;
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
        let raw_account: String = tx
            .exec_first(
                "SELECT snapshot_json FROM cn100_accounts WHERE account_id=:id",
                params! {"id"=>&expected.account_id},
            )
            .map_err(|_| StoreError::Unavailable)?
            .ok_or_else(invalid)?;
        let account: AccountRecord = serde_json::from_str(&raw_account).map_err(|_| invalid())?;
        if account.id != expected.account_id || revision < 0 {
            return Err(invalid());
        }
        // Other document handlers still need their original migration paths.
        let documents: u64 = tx
            .query_first(
                "SELECT COUNT(*) FROM cn100_documents WHERE document_key<>'auction-mailbox'",
            )
            .map_err(|_| StoreError::Unavailable)?
            .ok_or_else(invalid)?;
        if documents != 0 {
            return Err(invalid());
        }
        let stored_mailbox: Option<(i64,String)> = tx.query_first("SELECT revision,payload FROM cn100_documents WHERE document_key='auction-mailbox' FOR UPDATE").map_err(|_|StoreError::Unavailable)?;
        let prior_mailbox: Option<Value> = stored_mailbox
            .as_ref()
            .map(|(revision, raw)| {
                if *revision < 1 || raw.len() > 33_554_432 {
                    return Err(invalid());
                }
                serde_json::from_str(raw).map_err(|_| invalid())
            })
            .transpose()?;
        let mut all_characters = roles::read_roles(&mut tx)?;
        let mut characters = all_characters.clone();
        characters.retain(|r| r.account_id == account.id);
        characters.sort_by_key(|r| (r.slot, r.id));
        let index = characters
            .iter()
            .position(|r| r.id == expected.id)
            .ok_or_else(invalid)?;
        if &characters[index] != expected {
            return Err(StoreError::RevisionConflict);
        }
        let raw_character:String=tx.exec_first("SELECT snapshot_json FROM cn100_characters WHERE character_id=:id AND account_id=:account",params!{"id"=>expected.id,"account"=>&expected.account_id}).map_err(|_|StoreError::Unavailable)?.ok_or_else(invalid)?;
        let globals: Value = serde_json::from_str(&raw).map_err(|_| invalid())?;
        // The isolated alias is admitted only by the real staged C4 contract.
        // If that preflight cannot prove its stages, do not bypass them here.
        if crate::legacy_fixed::blocked(&globals, &expected.account_id) {
            return Err(invalid());
        }
        let premium = crate::premium_state::PremiumView::read(&globals, &expected.account_id)?;
        let normalized =
            crate::avatar_inventory::AvatarOptionCatalog::pinned()?.normalize(expected)?;
        let normalized = crate::premium_reconcile::reconcile_growth(&normalized, &premium, now)?;
        let reconciled =
            crate::quests::NativeQuestCatalog::pinned()?.reconcile_accepted(&normalized)?;
        let before_reset = reconciled.state()?;
        let state = normalize_fatigue(&before_reset, now)?;
        let reset = state != before_reset;
        let mut character = expected.clone();
        if state != expected.state()? {
            character.state_json = state.to_string();
        }
        character = crate::medal_rune::migrate_medals(&character, now)?;
        let mail = prepare_mail(prior_mailbox.as_ref(), &character, now)?;
        character = mail.character;
        characters[index] = character.clone();
        let original_globals = globals.clone();
        let mut snapshot = NativeAccountSnapshot {
            revision,
            globals,
            account,
            characters,
        };
        let wallet = snapshot
            .characters
            .iter()
            .try_fold(0i64, |sum, row| {
                let state = row.state()?;
                let amount = state
                    .get("cera")
                    .and_then(Value::as_i64)
                    .filter(|v| *v >= 0)
                    .ok_or_else(invalid)?;
                sum.checked_add(amount).ok_or_else(invalid)
            })?
            .min(i64::from(i32::MAX));
        snapshot
            .globals
            .as_object_mut()
            .ok_or_else(invalid)?
            .entry("AccountCera")
            .or_insert_with(|| json!({}))
            .as_object_mut()
            .ok_or_else(invalid)?
            .entry(expected.account_id.clone())
            .or_insert_with(|| json!(wallet));
        let prior = snapshot
            .globals
            .get("AdventureAccounts")
            .and_then(|v| v.get(&expected.account_id));
        let data = note_login(prior, now)?;
        snapshot
            .globals
            .as_object_mut()
            .ok_or_else(invalid)?
            .entry("AdventureAccounts")
            .or_insert_with(|| json!({}))
            .as_object_mut()
            .ok_or_else(invalid)?
            .insert(expected.account_id.clone(), data);
        let catalog = AradCatalog::pinned()?;
        let challenges = ChallengeCatalog::pinned()?.refresh_roster(&snapshot, now, catalog)?;
        snapshot.globals["AdventureAccounts"][&expected.account_id] = challenges.account;
        let data = &mut snapshot.globals["AdventureAccounts"][&expected.account_id];
        let arad = AradAccountState::read_native(data["AradState"].as_str())?;
        let mut arad = synchronize_owned(&arad, &snapshot.characters, catalog, now)?;
        let today = i32::try_from(FatigueDay::from_unix_seconds(now).ordinal() + 719_162)
            .map_err(|_| invalid())?;
        rollover_gabriel(&mut arad, today);
        arad.campaign = advance_campaign(&arad.campaign, catalog, now, false)?;
        data["AradState"] = json!(arad.write_native()?);
        for r in &mut all_characters {
            if r.id == character.id {
                *r = character.clone();
            }
        }
        let guild = NativeGuildEntry::prepare(
            &snapshot.globals,
            &character,
            &all_characters,
            now,
            guild_runtime,
        )?;
        let final_character = guild.row.clone();
        let guild_book = guild.book.clone();
        let guild_circles = guild.circles.clone();
        let scene_guild = guild.scene_guild;
        let scene_circle = guild.scene_circle;
        let mut packets = ordinary_entry_packets_with_guild(
            &snapshot,
            &character,
            now,
            legacy_room,
            options_due,
            &mail.notifications,
            guild,
        )?;
        if reset {
            let fatigue =
                crate::entry_selection::ordinary_selection_bodies(&character, now, legacy_room)?
                    .fatigue36;
            packets.insert(
                1,
                EntryPacket {
                    class: 0,
                    opcode: 36,
                    body: fatigue.to_vec(),
                    compressed: false,
                },
            );
        }
        character = final_character;
        snapshot.characters[index] = character.clone();
        if let Some(book) = guild_book {
            snapshot.globals["Guilds"] = book;
        }
        crate::legacy_fixed::preserve_globals(&original_globals, &snapshot.globals)?;
        crate::legacy_fixed::preserve_row(&original_globals, expected, &character)?;
        let mailbox_changed = mail.document != prior_mailbox;
        let changed =
            snapshot.globals != original_globals || character != *expected || mailbox_changed;
        if changed {
            let next = revision.checked_add(1).ok_or_else(invalid)?;
            if mailbox_changed {
                let payload =
                    crate::source_state_json::state(mail.document.as_ref().ok_or_else(invalid)?)?;
                match stored_mailbox.as_ref() {
                    Some((revision,_)) => {
                        tx.exec_drop("UPDATE cn100_documents SET revision=:next,payload=:payload WHERE document_key='auction-mailbox' AND revision=:old",params!{"next"=>revision.checked_add(1).ok_or_else(invalid)?,"payload"=>&payload,"old"=>revision}).map_err(|_|StoreError::Unavailable)?;
                        if tx.affected_rows()!=1 {return Err(StoreError::RevisionConflict);}
                    }
                    None => tx.exec_drop("INSERT INTO cn100_documents(document_key,revision,payload) VALUES('auction-mailbox',1,:payload)",params!{"payload"=>&payload}).map_err(|_|StoreError::Unavailable)?,
                }
            }
            if character != *expected {
                tx.exec_drop("UPDATE cn100_characters SET snapshot_json=:row WHERE character_id=:id AND account_id=:account AND snapshot_json=:old",params!{"row"=>serde_json::to_string(&character).map_err(|_|invalid())?,"id"=>character.id,"account"=>&character.account_id,"old"=>raw_character}).map_err(|_|StoreError::Unavailable)?;
                if tx.affected_rows() != 1 {
                    return Err(StoreError::RevisionConflict);
                }
            }
            tx.exec_drop("UPDATE cn100_world SET revision=:next,globals_json=:globals WHERE singleton=1 AND revision=:old",params!{"next"=>next,"globals"=>snapshot.globals.to_string(),"old"=>revision}).map_err(|_|StoreError::Unavailable)?;
            if tx.affected_rows() != 1 {
                return Err(StoreError::RevisionConflict);
            }
            snapshot.revision = next;
        }
        tx.commit().map_err(|_| StoreError::CommitOutcomeUnknown)?;
        Ok(PreparedTownEntry {
            snapshot,
            character,
            packets,
            guild_circles,
            scene_guild,
            scene_circle,
        })
    }
}
