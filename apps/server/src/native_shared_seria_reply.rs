//! Pure original ordinary shared-pool C21 data parts. Does not execute an
//! exchange, prove a durable commit, select a role, authenticate or send.
use crate::{
    NativeCreation5WalletFacts, PreparedSharedMaterialView, SharedMaterialProjectionError,
    native_closed_starter_bag::{
        ClosedStarterMainBagError, ClosedStarterMainBagRole, prepare_closed_starter_main_bag,
    },
};
use dof100_domain::native_shared_materials::{
    SeriaCubeExchangeCandidate, SharedMaterialActorScope, SharedMaterialBalances, SharedMaterialKind,
};
use dof100_wire::{
    GoldWallet14, InventoryNotification, InventoryRow153, Seria21Accepted, Seria21Reply,
    Seria21Request, WireError,
};

/// Independent actual observations are required from the future repository
/// under its role/account transaction. These values are descriptions only,
/// not a transaction receipt or proof of a current authenticated actor.
#[derive(Clone, Copy, Debug)]
pub struct SharedSeriaReplySnapshot<'a> {
    pub role: ClosedStarterMainBagRole<'a>,
    pub actor: SharedMaterialActorScope,
    pub observed_actor: Option<SharedMaterialActorScope>,
    pub materials: &'a SharedMaterialBalances,
    pub wallet: Option<NativeCreation5WalletFacts>,
    pub fixed_plain_rows_verified: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SharedSeriaReplyError {
    WrongRequest,
    WrongCurrentRole,
    WrongCurrentActor,
    WrongMaterialObservation,
    UnknownOrChangedWallet,
    ClosedBag(ClosedStarterMainBagError),
    SharedView(SharedMaterialProjectionError),
    Wire(WireError),
}

/// Known original ordered data parts, not a full response sequence or
/// publishable success receipt. A real repository must establish actual
/// COMMIT before any such body may be used for its response.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PreparedSharedSeriaReplyParts {
    actor: SharedMaterialActorScope,
    purchase: Seria21Reply,
    material_deltas: [InventoryNotification; 2],
    gold: GoldWallet14,
}

impl PreparedSharedSeriaReplyParts {
    pub fn actor(&self) -> SharedMaterialActorScope {
        self.actor
    }

    pub fn purchase(&self) -> &Seria21Reply {
        &self.purchase
    }

    /// Original ascending fixed slots: purchased target then clear source.
    pub fn material_deltas(&self) -> &[InventoryNotification; 2] {
        &self.material_deltas
    }

    pub fn gold(&self) -> GoldWallet14 {
        self.gold
    }
}

pub fn prepare_shared_seria_reply_parts(
    proposal: &SeriaCubeExchangeCandidate,
    request_body: &[u8],
    before: SharedSeriaReplySnapshot<'_>,
    after: SharedSeriaReplySnapshot<'_>,
) -> Result<PreparedSharedSeriaReplyParts, SharedSeriaReplyError> {
    use SharedSeriaReplyError as E;
    let request = Seria21Request::decode(request_body).map_err(E::Wire)?;
    let target = proposal.target();
    if !matches!(
        target,
        SharedMaterialKind::Cube3033
            | SharedMaterialKind::Cube3034
            | SharedMaterialKind::Cube3035
            | SharedMaterialKind::Cube3036
    ) || request.item != target.item()
        || request.quantity != 1
        || proposal.quantity() != 1
        || proposal.colorless_spent() != 5
    {
        return Err(E::WrongRequest);
    }
    // For this closed exchange the canonical current role itself is
    // unchanged. Equality of current decoded validated values, not an
    // invented role revision increment or a historical bag snapshot.
    let identity = match (before.role, after.role) {
        (ClosedStarterMainBagRole::Tutorial(a), ClosedStarterMainBagRole::Tutorial(b))
            if a == b && a.revision() == 24 && a.tutorial_finished() =>
        {
            a.identity()
        }
        (ClosedStarterMainBagRole::Consumed(a), ClosedStarterMainBagRole::Consumed(b))
            if a == b && a.revision() == 26 =>
        {
            a.identity()
        }
        _ => return Err(E::WrongCurrentRole),
    };
    let prior = before.actor;
    let current = after.actor;
    if proposal.actor() != prior
        || prior.role != current.role
        || prior.role_revision != current.role_revision
        || prior.selection_generation != current.selection_generation
        || prior.account.realm != current.account.realm
        || prior.account.owner != current.account.owner
        || prior.account.revision.checked_add(1) != Some(current.account.revision)
        || before.observed_actor != Some(prior)
        || after.observed_actor != Some(current)
        || identity.realm != current.account.realm
        || identity.owner != current.account.owner
        || identity.id != current.role
    {
        return Err(E::WrongCurrentActor);
    }
    if proposal.before() != before.materials
        || proposal.after() != after.materials
        || before.materials.scope() != prior.account
        || after.materials.scope() != current.account
    {
        return Err(E::WrongMaterialObservation);
    }

    // Original Cera is the actual independently versioned account wallet,
    // not main bag item1, not gold, and not a new payment in this operation.
    let wallet = before.wallet.ok_or(E::UnknownOrChangedWallet)?;
    if after.wallet != Some(wallet)
        || wallet.realm != current.account.realm
        || wallet.owner != current.account.owner
        || wallet.profile != identity.name.profile()
        || wallet.amount < 0
    {
        return Err(E::UnknownOrChangedWallet);
    }
    let cera = u32::try_from(wallet.amount).map_err(|_| E::UnknownOrChangedWallet)?;

    let before_bag = prepare_closed_starter_main_bag(
        before.role,
        before.materials,
        prior,
        before.observed_actor,
        before.fixed_plain_rows_verified,
    )
    .map_err(E::ClosedBag)?;
    let after_bag = prepare_closed_starter_main_bag(
        after.role,
        after.materials,
        current,
        after.observed_actor,
        after.fixed_plain_rows_verified,
    )
    .map_err(E::ClosedBag)?;
    let (InventoryNotification::MainBag(before_bag), InventoryNotification::MainBag(after_bag)) =
        (before_bag, after_bag)
    else {
        return Err(E::WrongCurrentRole);
    };
    // This closed ordinary exchange changes only account material rows.
    // Preserve real role gold from the validated current ordinary projection.
    let gold = after_bag.rows()[0].quantity;
    if before_bag.rows()[..2] != after_bag.rows()[..2]
        || before_bag.extra_slots() != after_bag.extra_slots()
    {
        return Err(E::WrongCurrentRole);
    }
    let target_row = after_bag
        .rows()
        .iter()
        .find(|row| row.slot == target.slot() && row.template == target.item())
        .ok_or(E::WrongMaterialObservation)?;
    let source = SharedMaterialKind::ColorlessCube;
    let source_row = after_bag
        .rows()
        .iter()
        .find(|row| row.slot == source.slot())
        .cloned()
        .unwrap_or_else(|| InventoryRow153::cleared(source.slot()));

    let before_view = PreparedSharedMaterialView::new(
        before.materials,
        prior,
        before.observed_actor,
        before.fixed_plain_rows_verified,
    )
    .map_err(E::SharedView)?;
    let after_view = PreparedSharedMaterialView::new(
        after.materials,
        current,
        after.observed_actor,
        after.fixed_plain_rows_verified,
    )
    .map_err(E::SharedView)?;
    let deltas = after_view
        .changed_deltas(&before_view, after.observed_actor)
        .map_err(E::SharedView)?;
    let expected = [
        InventoryNotification::BagDelta(target_row.clone()),
        InventoryNotification::BagDelta(source_row),
    ];
    if deltas.as_slice() != expected
        || target_row.quantity != after.materials.quantity(target)
    {
        return Err(E::WrongMaterialObservation);
    }
    // Source-derived C# original order and absolute quantities, all values
    // from the complete observed unchanged current role and new pool.
    let purchase = Seria21Reply::Accepted(
        Seria21Accepted::new(gold, cera, target_row.clone()).map_err(E::Wire)?,
    );
    let gold = GoldWallet14::new(gold).map_err(E::Wire)?;
    for delta in &expected {
        delta.encode().map_err(E::Wire)?;
    }
    Ok(PreparedSharedSeriaReplyParts {
        actor: current,
        purchase,
        material_deltas: expected,
        gold,
    })
}
