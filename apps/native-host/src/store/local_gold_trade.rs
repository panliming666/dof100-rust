//! Internal, opt-in gold and one verified ordinary-material trade entry for an isolated host.
//! No client opcode or network route is registered here. The host must provide
//! already-authorized, current participants and enforce local presence/exclusivity.
//! The ordinary material mode explicitly excludes bound, timed, decorated and
//! specialized assets; no network or client-facing implementation is provided.

use super::{CharacterRecord, NativeMysqlStore, StoreError};
use dof100_domain::{
    AccountId, Character, CharacterId, Inventory, InventoryRules, ItemId, Trade, TradeAssets,
    TradeError, TradeOffer, TradeParty, TradePhase,
};
use mysql::{Transaction, TxOpts, params, prelude::Queryable};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    fmt::Write,
};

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
    material: bool,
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
        Self::invite_mode(from, to, now, wallet_cap, false)
    }

    /// Explicit internal opt-in. Only the verified free ordinary stack is
    /// eligible, and only an already-owned physical main-bag amount.
    pub fn invite_material(
        from: LocalTradeActor,
        to: LocalTradeActor,
        now: u64,
        wallet_cap: u64,
    ) -> Result<Self, LocalTradeError> {
        Self::invite_mode(from, to, now, wallet_cap, true)
    }
    fn invite_mode(
        from: LocalTradeActor,
        to: LocalTradeActor,
        now: u64,
        wallet_cap: u64,
        material: bool,
    ) -> Result<Self, LocalTradeError> {
        if from.account_id.is_empty()
            || to.account_id.is_empty()
            || from.character_id == to.character_id
            || (material && from.account_id == to.account_id)
            || wallet_cap == 0
            || wallet_cap > i32::MAX as u64
        {
            return Err(TradeError::InvalidParty.into());
        }
        let parties = [party(&from, 1)?, party(&to, 2)?];
        let mut bytes = [0u8; 16];
        getrandom::fill(&mut bytes).map_err(|_| StoreError::Unavailable)?;
        let mut id = String::from(if material {
            "local-material-trade-"
        } else {
            "local-gold-trade-"
        });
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
            material,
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
        self.offer(store, actor, generation, amount, 0)
    }
    /// Replace both parts of an offer; the material template itself is fixed
    /// by this isolated service, not supplied as a client-controlled ID.
    pub fn offer_material(
        &mut self,
        store: &NativeMysqlStore,
        actor: &LocalTradeActor,
        generation: u64,
        gold: u64,
        quantity: u64,
    ) -> Result<(), LocalTradeError> {
        if !self.material {
            return Err(TradeError::InvalidOffer.into());
        }
        self.offer(store, actor, generation, gold, quantity)
    }
    fn offer(
        &mut self,
        store: &NativeMysqlStore,
        actor: &LocalTradeActor,
        generation: u64,
        amount: u64,
        quantity: u64,
    ) -> Result<(), LocalTradeError> {
        let side = self.side(actor)?;
        let (revision, row) = current_role(store, actor)?;
        let (ch, transferable) = trade_view(&row, self.parties[side], self.material)?;
        let items = if quantity == 0 {
            Vec::new()
        } else {
            vec![(material_id()?, quantity)]
        };
        self.domain.replace_offer(
            &TradeAssets {
                party: self.parties[side],
                revision,
                character: &ch,
                transferable: &transferable,
                wallet_cap: self.wallet_cap,
            },
            generation,
            TradeOffer::new(amount, items)?,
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
        let (ch, transferable) = trade_view(&row, self.parties[side], self.material)?;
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
                transferable: &transferable,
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
    /// balances and existing eligible material cells; commit both rows and the unique receipt in one SQL transaction.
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
        let (av, a_material) = trade_view(&a.0, self.parties[0], self.material)?;
        let (bv, b_material) = trade_view(&b.0, self.parties[1], self.material)?;
        let rules = trade_rules(self.material)?;
        let mode = self.material;
        let item = material_id()?;
        let outgoing = self
            .domain
            .offers()
            .each_ref()
            .map(|offer| offer.items().get(&item).copied().unwrap_or(0));
        let parties = self.parties;
        let wallet_cap = self.wallet_cap;
        let id = self.id.clone();
        let a_assets = TradeAssets {
            party: parties[0],
            revision: revision_u64,
            character: &av,
            transferable: &a_material,
            wallet_cap,
        };
        let b_assets = TradeAssets {
            party: parties[1],
            revision: revision_u64,
            character: &bv,
            transferable: &b_material,
            wallet_cap,
        };
        let mut outcome = None;
        let result = self.domain.commit(
            generation,
            a_assets,
            b_assets,
            [&rules, &rules],
            |_, next| {
                let r = prepare_exchange([&a.0, &b.0], next, mode, outgoing)
                    .and_then(|after| commit_sql(tx, revision, &id, [a, b], after, mode, outgoing));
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
// Pinned source AccountCargoPolicy.Binding(3030) == "[free]", ordinary
// material category and stack cap verified by the embedded source catalog.
const MATERIAL: i64 = 3030;
fn material_id() -> Result<ItemId, StoreError> {
    ItemId::new(MATERIAL as u64).map_err(|_| StoreError::InvalidRecord)
}
fn material_cap() -> Result<u64, StoreError> {
    crate::plain_material_catalog::lookup(MATERIAL)
        .filter(|entry| entry.start == 121)
        .and_then(|entry| u64::try_from(entry.capacity).ok())
        .ok_or(StoreError::InvalidRecord)
}
fn trade_rules(material: bool) -> Result<InventoryRules, StoreError> {
    let limits = if material {
        vec![(material_id()?, material_cap()?)]
    } else {
        Vec::new()
    };
    // This is an aggregate check only. The physical bag transaction below
    // additionally checks actual unlocked empty/stack cells and exact state.
    InventoryRules::new(if material { 56 } else { 0 }, limits)
        .map_err(|_| StoreError::InvalidRecord)
}
fn slot_referenced(v: &Value, slot: i32) -> bool {
    match v {
        Value::Object(map) => map
            .iter()
            .any(|(k, v)| k.parse::<i32>().ok() == Some(slot) || slot_referenced(v, slot)),
        Value::Array(rows) => rows.iter().any(|v| slot_referenced(v, slot)),
        _ => {
            v.as_i64() == Some(i64::from(slot))
                || v.as_str().and_then(|s| s.parse::<i32>().ok()) == Some(slot)
        }
    }
}
fn clean_slot(state: &Value, slot: i32) -> bool {
    if !(121..=152 + crate::tutorial_flags::expansion(state)).contains(&slot)
        || crate::tutorial_flags::locked(state, slot)
    {
        return false;
    }
    state.as_object().is_some_and(|map| {
        map.iter().all(|(name, v)| {
            if matches!(
                name.as_str(),
                "inventory"
                    | "personal_cargo_items"
                    | "skills"
                    | "equipment"
                    | "avatar_inventory"
                    | "talisman_inventory"
                    | "pet_inventory"
                    | "accepted_quests"
                    | "completed_quests"
                    | "inventory_expansion_stage"
            ) {
                return true;
            }
            // Unrecognized slot-oriented records are outside the narrow trade mode;
            // conservatively block even a potential slot reference in another record.
            let key = name.to_ascii_lowercase();
            if matches!(
                key.as_str(),
                "unsealed"
                    | "durability"
                    | "equipment_craft"
                    | "change_ability"
                    | "adventure_item_expiry"
                    | "equipment_lock"
                    | "sort_lock"
                    | "inventory_locks"
            ) && !v.is_null()
                && !v.is_object()
            {
                return false;
            }
            if (key.starts_with("inventory_")
                || key.starts_with("bag_")
                || key.contains("unknown_slot")
                || key.ends_with("_slot_metadata"))
                && !matches!(key.as_str(), "inventory_locks")
            {
                return false;
            }
            name.parse::<i32>().ok() != Some(slot)
                && (!(v.is_array() || v.is_object()) || !slot_referenced(v, slot))
        })
    })
}
fn physical_rows(state: &Value) -> Result<BTreeMap<i32, usize>, StoreError> {
    let rows = state["inventory"]
        .as_array()
        .ok_or(StoreError::InvalidRecord)?;
    let mut positions = BTreeMap::new();
    for (i, row) in rows.iter().enumerate() {
        let slot = row
            .as_array()
            .and_then(|r| r.first())
            .and_then(Value::as_i64)
            .and_then(|n| i32::try_from(n).ok())
            .ok_or(StoreError::InvalidRecord)?;
        if positions.insert(slot, i).is_some() {
            return Err(StoreError::InvalidRecord);
        }
    }
    Ok(positions)
}
fn plain_quantity(row: &Value, slot: i32, state: &Value, cap: u64) -> Option<u64> {
    let r = row.as_array().filter(|r| r.len() == 3)?;
    let amount = r[2].as_u64().filter(|n| (1..=cap).contains(n))?;
    (r[1].as_i64() == Some(MATERIAL) && clean_slot(state, slot)).then_some(amount)
}
fn available_material(state: &Value) -> Result<u64, StoreError> {
    let cap = material_cap()?;
    let positions = physical_rows(state)?;
    positions.into_iter().try_fold(0u64, |sum, (slot, i)| {
        sum.checked_add(plain_quantity(&state["inventory"][i], slot, state, cap).unwrap_or(0))
            .ok_or(StoreError::InvalidRecord)
    })
}
fn trade_view(
    row: &CharacterRecord,
    party: TradeParty,
    material: bool,
) -> Result<(Character, BTreeMap<ItemId, u64>), StoreError> {
    let ch = gold_view(row, party)?;
    let mut eligible = BTreeMap::new();
    if !material {
        return Ok((ch, eligible));
    }
    let quantity = available_material(&row.state()?)?;
    if quantity > 0 {
        eligible.insert(material_id()?, quantity);
    }
    let inv = Inventory::from_counts(
        &trade_rules(true)?,
        eligible.iter().map(|(id, q)| (*id, *q)),
    )
    .map_err(|_| StoreError::InvalidRecord)?;
    let ch = Character::restore_with_inventory(
        party.character,
        party.account,
        "local-trade".into(),
        1,
        ch.gold(),
        inv,
    )
    .map_err(|_| StoreError::InvalidRecord)?;
    Ok((ch, eligible))
}
fn exchange_material(
    state: &mut Value,
    mut outgoing: u64,
    mut incoming: u64,
) -> Result<(), StoreError> {
    let cap = material_cap()?;
    let positions = physical_rows(state)?;
    let mut remaining_slots = BTreeSet::new();
    // Reserve all currently occupied slots, including unknown or bound assets.
    remaining_slots.extend(positions.keys().copied());
    let mut rows = state["inventory"]
        .as_array()
        .cloned()
        .ok_or(StoreError::InvalidRecord)?;
    let mut removed = BTreeSet::new();
    for (&slot, &i) in &positions {
        if outgoing == 0 {
            break;
        }
        if let Some(q) = plain_quantity(&rows[i], slot, state, cap) {
            let deduct = q.min(outgoing);
            outgoing -= deduct;
            if q == deduct {
                removed.insert(i);
                remaining_slots.remove(&slot);
            } else {
                rows[i][2] = json!(q - deduct);
            }
        }
    }
    if outgoing != 0 {
        return Err(StoreError::InvalidRecord);
    }
    // Never use incoming values to satisfy the outgoing obligation. Only
    // after deduction succeeds may an incoming stack use clean cells.
    for (&slot, &i) in &positions {
        if incoming == 0 {
            break;
        }
        if !removed.contains(&i)
            && let Some(q) = plain_quantity(&rows[i], slot, state, cap)
        {
            let add = (cap - q).min(incoming);
            incoming -= add;
            rows[i][2] = json!(q + add);
        }
    }
    for slot in 121..=152 + crate::tutorial_flags::expansion(state) {
        if incoming == 0 {
            break;
        }
        if !remaining_slots.contains(&slot) && clean_slot(state, slot) {
            let add = cap.min(incoming);
            incoming -= add;
            rows.push(json!([slot, MATERIAL, add]));
        }
    }
    if incoming != 0 {
        return Err(StoreError::InvalidRecord);
    }
    state["inventory"] = json!(
        rows.into_iter()
            .enumerate()
            .filter_map(|(i, r)| (!removed.contains(&i)).then_some(r))
            .collect::<Vec<_>>()
    );
    Ok(())
}
fn prepare_exchange(
    before: [&CharacterRecord; 2],
    next: [&Character; 2],
    material: bool,
    amounts: [u64; 2],
) -> Result<[CharacterRecord; 2], StoreError> {
    let mut result = [before[0].clone(), before[1].clone()];
    for i in 0..2 {
        let mut state = before[i].state()?;
        let original = state.clone();
        if material && (amounts[0] != 0 || amounts[1] != 0) {
            exchange_material(&mut state, amounts[i], amounts[1 - i])?;
            if available_material(&state)? != next[i].inventory().quantity(material_id()?) {
                return Err(StoreError::InvalidRecord);
            }
        }
        if state["gold"].as_u64() != Some(next[i].gold()) {
            state["gold"] = json!(next[i].gold());
        }
        if state != original {
            result[i].state_json = state.to_string();
        }
    }
    Ok(result)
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
    after: [CharacterRecord; 2],
    material: bool,
    amounts: [u64; 2],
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
    for i in 0..2 {
        if after[i] != before[i].0 {
            tx.exec_drop("UPDATE cn100_characters SET snapshot_json=:row WHERE character_id=:id AND BINARY account_id=BINARY :owner AND BINARY snapshot_json=BINARY :old",params!{"row"=>serde_json::to_string(&after[i]).map_err(|_|StoreError::InvalidRecord)?,"id"=>after[i].id,"owner"=>&after[i].account_id,"old"=>&before[i].1}).map_err(|_|StoreError::Unavailable)?;
            if tx.affected_rows() != 1 {
                return Err(StoreError::RevisionConflict);
            }
        }
    }
    let mut payload = json!({"Kind":if material {"local-material-trade"} else {"local-gold-trade"},"Characters":[after[0].id,after[1].id],"Accounts":[&after[0].account_id,&after[1].account_id],"BeforeRevision":revision,"AfterRevision":next_revision});
    if material {
        payload["Material"] = json!(MATERIAL);
        payload["MaterialOutgoing"] = json!(amounts);
    }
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
