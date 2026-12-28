//! Local, synthetic trade lifecycle. This module performs no network or database
//! operations and does not define native item IDs, slot layouts, fees or a wire
//! protocol. A host must supply authoritative inventory eligibility, current
//! presence, and an atomic durable transaction before exposing this to players.

use crate::{
    AccountId, Character, CharacterId, DomainError, InventoryError, InventoryRules, ItemChange,
    ItemId,
};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct TradeParty {
    pub account: AccountId,
    pub character: CharacterId,
    /// Host-issued session generation; not a client-provided identity.
    pub session_generation: u64,
}

impl TradeParty {
    fn owns(self, character: &Character) -> bool {
        self.account == character.owner() && self.character == character.id()
    }
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct TradeOffer {
    gold: u64,
    items: BTreeMap<ItemId, u64>,
}

impl TradeOffer {
    pub fn new(
        gold: u64,
        items: impl IntoIterator<Item = (ItemId, u64)>,
    ) -> Result<Self, TradeError> {
        let mut offer = Self {
            gold,
            items: BTreeMap::new(),
        };
        for (item, amount) in items {
            if amount == 0 || offer.items.insert(item, amount).is_some() {
                return Err(TradeError::InvalidOffer);
            }
        }
        Ok(offer)
    }

    pub fn gold(&self) -> u64 {
        self.gold
    }
    pub fn items(&self) -> &BTreeMap<ItemId, u64> {
        &self.items
    }
}

/// The trusted caller constructs this from the current character and its
/// applicable binding/lock/expiry rules. Anything absent is not transferable.
pub struct TradeAssets<'a> {
    pub party: TradeParty,
    pub revision: u64,
    pub character: &'a Character,
    pub transferable: &'a BTreeMap<ItemId, u64>,
    pub wallet_cap: u64,
}

impl TradeAssets<'_> {
    fn permits(&self, offer: &TradeOffer) -> bool {
        self.party.owns(self.character)
            && offer.gold <= self.character.gold()
            && self.character.gold() <= self.wallet_cap
            && offer.items.iter().all(|(&item, &amount)| {
                amount <= self.character.inventory().quantity(item)
                    && self.transferable.get(&item).is_some_and(|&n| amount <= n)
            })
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TradePhase {
    Invited,
    Open,
    Committed,
    Cancelled,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TradeError {
    InvalidParty,
    InvalidInvite,
    Expired,
    WrongPhase,
    InvalidOffer,
    Locked,
    NotLocked,
    NotConfirmed,
    StaleRevision,
    RevisionOverflow,
    Wallet(DomainError),
    Inventory(InventoryError),
    WalletCap,
}

/// This is deliberately not Clone; the host owns one live instance per trade.
/// A distinct trade id is checked by the host when routing any event to it.
pub struct Trade {
    parties: [TradeParty; 2],
    expires_at: u64,
    generation: u64,
    phase: TradePhase,
    offers: [TradeOffer; 2],
    locked_asset_revisions: [Option<u64>; 2],
    confirmed: [bool; 2],
}

impl Trade {
    /// Presence and existing-trade exclusivity are host preconditions. The
    /// synthetic domain verifies only the participants and invitation lifetime.
    pub fn invite(from: TradeParty, to: TradeParty, now: u64) -> Result<Self, TradeError> {
        if from.character == to.character
            || from.session_generation == 0
            || to.session_generation == 0
        {
            return Err(TradeError::InvalidParty);
        }
        Ok(Self {
            parties: [from, to],
            expires_at: now.checked_add(30).ok_or(TradeError::InvalidInvite)?,
            generation: 0,
            phase: TradePhase::Invited,
            offers: Default::default(),
            locked_asset_revisions: [None; 2],
            confirmed: [false; 2],
        })
    }

    pub fn phase(&self) -> TradePhase {
        self.phase
    }
    pub fn generation(&self) -> u64 {
        self.generation
    }
    pub fn offers(&self) -> &[TradeOffer; 2] {
        &self.offers
    }

    fn party_index(&self, party: TradeParty) -> Result<usize, TradeError> {
        self.parties
            .iter()
            .position(|&p| p == party)
            .ok_or(TradeError::InvalidParty)
    }

    pub fn answer(&mut self, actor: TradeParty, accept: bool, now: u64) -> Result<(), TradeError> {
        if self.phase != TradePhase::Invited {
            return Err(TradeError::WrongPhase);
        }
        if self.party_index(actor)? != 1 {
            return Err(TradeError::InvalidParty);
        }
        if now >= self.expires_at {
            self.phase = TradePhase::Cancelled;
            return Err(TradeError::Expired);
        }
        self.phase = if accept {
            TradePhase::Open
        } else {
            TradePhase::Cancelled
        };
        Ok(())
    }

    fn check_open(&self, generation: u64) -> Result<(), TradeError> {
        if self.phase != TradePhase::Open {
            return Err(TradeError::WrongPhase);
        }
        if generation != self.generation {
            return Err(TradeError::StaleRevision);
        }
        Ok(())
    }

    /// Replaces the complete offer in one update, thereby also supporting
    /// reductions/removals. No character asset is touched by this operation.
    pub fn replace_offer(
        &mut self,
        assets: &TradeAssets<'_>,
        generation: u64,
        offer: TradeOffer,
    ) -> Result<(), TradeError> {
        self.check_open(generation)?;
        let side = self.party_index(assets.party)?;
        if self.locked_asset_revisions[side].is_some() {
            return Err(TradeError::Locked);
        }
        if !assets.permits(&offer) {
            return Err(TradeError::InvalidOffer);
        }
        let next = self
            .generation
            .checked_add(1)
            .ok_or(TradeError::RevisionOverflow)?;
        self.offers[side] = offer;
        self.generation = next;
        // Every offer change invalidates any earlier lock or confirmation.
        self.locked_asset_revisions = [None; 2];
        self.confirmed = [false; 2];
        Ok(())
    }

    pub fn lock(&mut self, assets: &TradeAssets<'_>, generation: u64) -> Result<(), TradeError> {
        self.check_open(generation)?;
        let side = self.party_index(assets.party)?;
        if !assets.permits(&self.offers[side]) {
            return Err(TradeError::InvalidOffer);
        }
        if let Some(revision) = self.locked_asset_revisions[side] {
            return if revision == assets.revision {
                Ok(())
            } else {
                Err(TradeError::StaleRevision)
            };
        }
        self.locked_asset_revisions[side] = Some(assets.revision);
        Ok(())
    }

    pub fn confirm(&mut self, party: TradeParty, generation: u64) -> Result<(), TradeError> {
        self.check_open(generation)?;
        let side = self.party_index(party)?;
        if self.locked_asset_revisions.contains(&None) {
            return Err(TradeError::NotLocked);
        }
        self.confirmed[side] = true;
        Ok(())
    }

    /// Prepare both next states before committing either. `commit` is a host
    /// adapter which MUST perform a single durable compare-and-swap of both
    /// characters against their authoritative revisions plus the durable trade
    /// identity. A false return leaves the trade and supplied state unchanged.
    /// This local model never returns native instance or slot allocations.
    pub fn commit<F>(
        &mut self,
        generation: u64,
        a: TradeAssets<'_>,
        b: TradeAssets<'_>,
        rules: [&InventoryRules; 2],
        commit: F,
    ) -> Result<(), TradeError>
    where
        F: FnOnce([u64; 2], [&Character; 2]) -> bool,
    {
        self.check_open(generation)?;
        if self.parties != [a.party, b.party] {
            return Err(TradeError::InvalidParty);
        }
        if self.confirmed != [true; 2] {
            return Err(TradeError::NotConfirmed);
        }
        if self.locked_asset_revisions != [Some(a.revision), Some(b.revision)] {
            return Err(TradeError::StaleRevision);
        }
        if !a.permits(&self.offers[0]) || !b.permits(&self.offers[1]) {
            return Err(TradeError::InvalidOffer);
        }
        // Never satisfy an outgoing obligation with an incoming grant.
        let mut next = [a.character.clone(), b.character.clone()];
        for i in 0..2 {
            let outgoing = &self.offers[i];
            let incoming = &self.offers[1 - i];
            next[i]
                .spend_gold(outgoing.gold)
                .map_err(TradeError::Wallet)?;
            next[i]
                .credit_gold(incoming.gold)
                .map_err(TradeError::Wallet)?;
            if next[i].gold() > [a.wallet_cap, b.wallet_cap][i] {
                return Err(TradeError::WalletCap);
            }
            let mut changes = Vec::new();
            changes.extend(
                outgoing
                    .items
                    .iter()
                    .map(|(&item, &quantity)| ItemChange::Deduct { item, quantity }),
            );
            changes.extend(
                incoming
                    .items
                    .iter()
                    .map(|(&item, &quantity)| ItemChange::Grant { item, quantity }),
            );
            if !changes.is_empty() {
                next[i]
                    .apply_inventory_batch(rules[i], &changes)
                    .map_err(TradeError::Inventory)?;
            }
        }
        if !commit([a.revision, b.revision], [&next[0], &next[1]]) {
            return Err(TradeError::StaleRevision);
        }
        self.phase = TradePhase::Committed;
        Ok(())
    }

    pub fn cancel(&mut self, actor: TradeParty) -> Result<(), TradeError> {
        self.party_index(actor)?;
        if !matches!(self.phase, TradePhase::Invited | TradePhase::Open) {
            return Err(TradeError::WrongPhase);
        }
        self.phase = TradePhase::Cancelled;
        self.locked_asset_revisions = [None; 2];
        self.confirmed = [false; 2];
        Ok(())
    }
}
