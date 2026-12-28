//! Internal, opt-in gold-only trade entry for an isolated native-host instance.
//! No client opcode or network route is registered here. The host must provide
//! already-authorized, current participants and enforce local presence/exclusivity.
//! Only gold is supported; inventory, equipment, currencies and fees are not
//! inferred from a synthetic trade model.

use super::{CharacterRecord, NativeMysqlStore, StoreError};
use dof100_domain::{
    AccountId, Character, CharacterId, InventoryRules, Trade, TradeAssets, TradeError, TradeOffer,
    TradeParty, TradePhase,
};
use mysql::{Transaction, TxOpts, params, prelude::Queryable};
use serde_json::{Value, json};
use std::{collections::BTreeMap, fmt::Write};

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LocalTradeActor {
    /// Trusted host-side account ID, not an account supplied by a client.
    pub account_id: String,
    pub character_id: u16,
    /// Host session generation must be checked anew before commit.
    pub session_generation: u64,
}

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub enum LocalTradeError {
    Trade(TradeError),
    Store(StoreError),
    Closed,
}
impl From<TradeError> for LocalTradeError {
    fn from(value: TradeError) -> Self {
        Self::Trade(value)
    }
}
impl From<StoreError> for LocalTradeError {
    fn from(value: StoreError) -> Self {
        Self::Store(value)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct LocalGoldTradeReceipt {
    pub id: String,
    pub world_revision: i64,
    pub characters: [CharacterRecord; 2],
}

pub struct LocalGoldTrade {
    id: String,
    actors: [LocalTradeActor; 2],
    parties: [TradeParty; 2],
    domain: Trade,
    locked_rows: [Option<CharacterRecord>; 2],
    wallet_cap: u64,
    retired: bool,
}

impl LocalGoldTrade {
    /// The caller's selection manager has established both accounts, their
    /// current character, live session, permitted location, and no competing
    /// trade. A new internal receipt ID is generated for every invitation.
    pub fn invite(
        from: LocalTradeActor,
        to: LocalTradeActor,
        now: u64,
        wallet_cap: u64,
    ) -> Result<Self, LocalTradeError> {
        if from.account_id.is_empty()
            || to.account_id.is_empty()
            || from.character_id == to.character_id
            || wallet_cap == 0
            || wallet_cap > i32::MAX as u64
        {
            return Err(TradeError::InvalidParty.into());
        }
        let parties = [party(&from, 1)?, party(&to, 2)?];
        let mut bytes = [0u8; 16];
        getrandom::fill(&mut bytes).map_err(|_| StoreError::Unavailable)?;
        let mut id = String::from("local-gold-trade-");
        for byte in bytes {
            write!(&mut id, "{byte:02x}").map_err(|_| StoreError::Unavailable)?;
        }
        Ok(Self {
            id,
            actors: [from, to],
            parties,
            domain: Trade::invite(parties[0], parties[1], now)?,
            locked_rows: [None, None],
            wallet_cap,
            retired: false,
        })
    }
    pub fn id(&self) -> &str {
        &self.id
    }
    pub fn generation(&self) -> u64 {
        self.domain.generation()
    }
    pub fn phase(&self) -> TradePhase {
        self.domain.phase()
    }
    fn side(&self, actor: &LocalTradeActor) -> Result<usize, LocalTradeError> {
        if self.retired {
            return Err(LocalTradeError::Closed);
        }
        self.actors
            .iter()
            .position(|a| a == actor)
            .ok_or(TradeError::InvalidParty.into())
    }
    pub fn answer(
        &mut self,
        actor: &LocalTradeActor,
        accept: bool,
        now: u64,
    ) -> Result<(), LocalTradeError> {
        let side = self.side(actor)?;
        self.domain.answer(self.parties[side], accept, now)?;
        Ok(())
    }
    pub fn offer_gold(
        &mut self,
        store: &NativeMysqlStore,
        actor: &LocalTradeActor,
        generation: u64,
        amount: u64,
    ) -> Result<(), LocalTradeError> {
        let side = self.side(actor)?;
        let (revision, row) = current_role(store, actor)?;
        let ch = gold_view(&row, self.parties[side])?;
        self.domain.replace_offer(
            &TradeAssets {
                party: self.parties[side],
                revision,
                character: &ch,
                transferable: &BTreeMap::new(),
                wallet_cap: self.wallet_cap,
            },
            generation,
            TradeOffer::new(amount, [])?,
        )?;
        self.locked_rows = [None, None];
        Ok(())
    }
    pub fn lock(
        &mut self,
        store: &NativeMysqlStore,
        actor: &LocalTradeActor,
        generation: u64,
    ) -> Result<(), LocalTradeError> {
        let side = self.side(actor)?;
        let (revision, row) = current_role(store, actor)?;
        let ch = gold_view(&row, self.parties[side])?;
        if self.locked_rows[side]
            .as_ref()
            .is_some_and(|previous| previous != &row)
        {
            return Err(TradeError::StaleRevision.into());
        }
        self.domain.lock(
            &TradeAssets {
                party: self.parties[side],
                revision,
                character: &ch,
                transferable: &BTreeMap::new(),
                wallet_cap: self.wallet_cap,
            },
            generation,
        )?;
        self.locked_rows[side] = Some(row);
        Ok(())
    }
    pub fn confirm(
        &mut self,
        actor: &LocalTradeActor,
        generation: u64,
    ) -> Result<(), LocalTradeError> {
        let side = self.side(actor)?;
        self.domain.confirm(self.parties[side], generation)?;
        Ok(())
    }
    pub fn cancel(&mut self, actor: &LocalTradeActor) -> Result<(), LocalTradeError> {
        let side = self.side(actor)?;
        self.domain.cancel(self.parties[side])?;
        Ok(())
    }

    /// Both currently authorized actor tokens must still equal the invitation.
    /// Read the world and exact two roles under locks; calculate from the actual
    /// balances; commit both rows and the unique receipt in one SQL transaction.
    /// No network listener, third-party account, or externally supplied asset
    /// state is involved. Treat an uncertain commit as retired, not retryable.
    pub fn commit(
        &mut self,
        store: &NativeMysqlStore,
        generation: u64,
        current: [&LocalTradeActor; 2],
    ) -> Result<LocalGoldTradeReceipt, LocalTradeError> {
        if self.side(current[0])? != 0 || self.side(current[1])? != 1 {
            return Err(TradeError::InvalidParty.into());
        }
        let mut conn = NativeMysqlStore::connection(&store.config)?;
        NativeMysqlStore::require_schema(&mut conn)?;
        let mut tx = conn
            .start_transaction(TxOpts::default())
            .map_err(|_| StoreError::Unavailable)?;
        let revision: i64 = tx
            .query_first("SELECT revision FROM cn100_world WHERE singleton=1 FOR UPDATE")
            .map_err(|_| StoreError::Unavailable)?
            .ok_or(StoreError::InvalidRecord)?;
        let revision_u64 = u64::try_from(revision).map_err(|_| StoreError::InvalidRecord)?;
        let (a, b) = if self.actors[0].character_id < self.actors[1].character_id {
            (
                locked_role(&mut tx, &self.actors[0])?,
                locked_role(&mut tx, &self.actors[1])?,
            )
        } else {
            let b = locked_role(&mut tx, &self.actors[1])?;
            let a = locked_role(&mut tx, &self.actors[0])?;
            (a, b)
        };
        if self.domain.phase() == TradePhase::Open
            && (self.locked_rows[0].as_ref().is_some_and(|row| row != &a.0)
                || self.locked_rows[1].as_ref().is_some_and(|row| row != &b.0))
        {
            return Err(TradeError::StaleRevision.into());
        }
        let av = gold_view(&a.0, self.parties[0])?;
        let bv = gold_view(&b.0, self.parties[1])?;
        let empty = BTreeMap::new();
        let rules = InventoryRules::new(0, []).map_err(|_| StoreError::InvalidRecord)?;
        let parties = self.parties;
        let wallet_cap = self.wallet_cap;
        let id = self.id.clone();
        let a_assets = TradeAssets {
            party: parties[0],
            revision: revision_u64,
            character: &av,
            transferable: &empty,
            wallet_cap,
        };
        let b_assets = TradeAssets {
            party: parties[1],
            revision: revision_u64,
            character: &bv,
            transferable: &empty,
            wallet_cap,
        };
        let mut outcome = None;
        let result = self.domain.commit(
            generation,
            a_assets,
            b_assets,
            [&rules, &rules],
            |_, next| {
                let r = commit_sql(tx, revision, &id, [a, b], [next[0].gold(), next[1].gold()]);
                let ok = r.is_ok();
                outcome = Some(r);
                ok
            },
        );
        match outcome {
            Some(Ok(receipt)) => {
                result?;
                Ok(receipt)
            }
            Some(Err(error)) => {
                if error == StoreError::CommitOutcomeUnknown {
                    self.retired = true;
                }
                Err(error.into())
            }
            None => {
                result?;
                Err(StoreError::InvalidRecord.into())
            }
        }
    }
}

fn party(actor: &LocalTradeActor, side: u64) -> Result<TradeParty, LocalTradeError> {
    // Internal synthetic account indices keep the shared domain logic private;
    // actual SQL ownership is independently checked against LocalTradeActor.
    Ok(TradeParty {
        account: AccountId::new(side).map_err(|_| TradeError::InvalidParty)?,
        character: CharacterId::new(u64::from(actor.character_id))
            .map_err(|_| TradeError::InvalidParty)?,
        session_generation: actor.session_generation,
    })
}
fn gold_view(row: &CharacterRecord, party: TradeParty) -> Result<Character, StoreError> {
    let state = row.state()?;
    let amount = state
        .get("gold")
        .and_then(Value::as_u64)
        .filter(|&n| n <= i32::MAX as u64)
        .ok_or(StoreError::InvalidRecord)?;
    Character::restore(
        party.character,
        party.account,
        "local-trade".into(),
        1,
        amount,
    )
    .map_err(|_| StoreError::InvalidRecord)
}
fn current_role(
    store: &NativeMysqlStore,
    actor: &LocalTradeActor,
) -> Result<(u64, CharacterRecord), StoreError> {
    let snap = store.account_snapshot(&actor.account_id)?;
    let row = snap
        .characters
        .into_iter()
        .find(|r| r.id == actor.character_id && r.account_id == actor.account_id)
        .ok_or(StoreError::InvalidRecord)?;
    Ok((
        u64::try_from(snap.revision).map_err(|_| StoreError::InvalidRecord)?,
        row,
    ))
}
fn locked_role(
    tx: &mut Transaction<'_>,
    actor: &LocalTradeActor,
) -> Result<(CharacterRecord, String), StoreError> {
    let record:Option<(String,u16,String,String)>=tx.exec_first("SELECT account_id,slot_value,character_name,snapshot_json FROM cn100_characters WHERE character_id=:id AND BINARY account_id=BINARY :owner FOR UPDATE",params!{"id"=>actor.character_id,"owner"=>&actor.account_id}).map_err(|_|StoreError::Unavailable)?;
    let (owner, slot, name, raw) = record.ok_or(StoreError::RevisionConflict)?;
    let row: CharacterRecord = serde_json::from_str(&raw).map_err(|_| StoreError::InvalidRecord)?;
    if row.id != actor.character_id
        || row.account_id != actor.account_id
        || row.account_id != owner
        || row.slot != slot
        || row.name != name
        || row.job > 15
        || row.level == 0
    {
        return Err(StoreError::InvalidRecord);
    }
    Ok((row, raw))
}
fn commit_sql(
    mut tx: Transaction<'_>,
    revision: i64,
    id: &str,
    before: [(CharacterRecord, String); 2],
    next_gold: [u64; 2],
) -> Result<LocalGoldTradeReceipt, StoreError> {
    let next_revision = revision.checked_add(1).ok_or(StoreError::InvalidRecord)?;
    // Unique receipt lookup is done under the same world lock as all writes.
    let existing: Option<i64> = tx
        .exec_first(
            "SELECT revision FROM cn100_documents WHERE document_key=:id FOR UPDATE",
            params! {"id"=>id},
        )
        .map_err(|_| StoreError::Unavailable)?;
    if existing.is_some() {
        return Err(StoreError::RevisionConflict);
    }
    let mut after = [before[0].0.clone(), before[1].0.clone()];
    for i in 0..2 {
        let mut state = after[i].state()?;
        if state["gold"].as_u64() != Some(next_gold[i]) {
            state["gold"] = json!(next_gold[i]);
            after[i].state_json = state.to_string();
            tx.exec_drop("UPDATE cn100_characters SET snapshot_json=:row WHERE character_id=:id AND BINARY account_id=BINARY :owner AND BINARY snapshot_json=BINARY :old",params!{"row"=>serde_json::to_string(&after[i]).map_err(|_|StoreError::InvalidRecord)?,"id"=>after[i].id,"owner"=>&after[i].account_id,"old"=>&before[i].1}).map_err(|_|StoreError::Unavailable)?;
            if tx.affected_rows() != 1 {
                return Err(StoreError::RevisionConflict);
            }
        }
    }
    let payload = json!({"Kind":"local-gold-trade","Characters":[after[0].id,after[1].id],"Accounts":[&after[0].account_id,&after[1].account_id],"BeforeRevision":revision,"AfterRevision":next_revision});
    tx.exec_drop(
        "INSERT INTO cn100_documents(document_key,revision,payload) VALUES(:id,:rev,:payload)",
        params! {"id"=>id,"rev"=>next_revision,"payload"=>payload.to_string()},
    )
    .map_err(|_| StoreError::Unavailable)?;
    tx.exec_drop(
        "UPDATE cn100_world SET revision=:next WHERE singleton=1 AND revision=:old",
        params! {"next"=>next_revision,"old"=>revision},
    )
    .map_err(|_| StoreError::Unavailable)?;
    if tx.affected_rows() != 1 {
        return Err(StoreError::RevisionConflict);
    }
    tx.commit().map_err(|_| StoreError::CommitOutcomeUnknown)?;
    Ok(LocalGoldTradeReceipt {
        id: id.to_owned(),
        world_revision: next_revision,
        characters: after,
    })
}
