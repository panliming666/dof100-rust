//! 已提交普通 C21 的限定原生背包 N14 差异规划；不发送、不推断属性。
use crate::{
    CommittedSeria21, Seria21KnownReplyParts, Seria21ProjectionError, TrustedSeria21Projection,
};
use dof100_domain::ExpectedNativeSlot;
use dof100_storage::CharacterVersion;
use dof100_wire::{InventoryNotification, InventoryRow153, WireError};
use std::collections::BTreeMap;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Seria21DeltaAttributes {
    pub position: ExpectedNativeSlot,
    pub opaque: [u8; 143],
}

/// 可信原版外层提供同次前/后版本的完整属性差异核对与实际点券。
/// 当前没有真实属性源；complete_changes_verified 只能由可信宿主确认
/// 没有未建模的仅属性变化（craft/unsealed/durability 等），不能来自客户端。
/// 每个真实变更槽恰好一行，包含实际后状态身份；删除行也必须明确核实零属性。
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TrustedSeria21BagDeltaProjection {
    pub before: CharacterVersion,
    pub after: CharacterVersion,
    pub complete_changes_verified: bool,
    pub cera: u32,
    pub rows: Vec<Seria21DeltaAttributes>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Seria21BagDeltaError {
    MissingProjection,
    VersionMismatch,
    IncompleteChanges,
    IdentityMismatch,
    AttributeMismatch,
    ValueOverflow,
    Wire(WireError),
    Purchase(Seria21ProjectionError),
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Seria21KnownDeltaParts {
    purchase_and_gold: Seria21KnownReplyParts,
    bag_deltas: Vec<InventoryNotification>,
}

impl Seria21KnownDeltaParts {
    pub fn purchase_and_gold(&self) -> &Seria21KnownReplyParts {
        &self.purchase_and_gold
    }
    pub fn bag_deltas(&self) -> &[InventoryNotification] {
        &self.bag_deltas
    }
}

impl CommittedSeria21 {
    /// 根据封闭实际购买回执、前后两版本及完整可信属性规划已证 body。
    /// 返回的不是完整原版响应序列；任务等未建模通知绝不补造。
    pub fn plan_reply_bag_deltas_and_gold(
        &self,
        projection: Option<&TrustedSeria21BagDeltaProjection>,
    ) -> Result<Seria21KnownDeltaParts, Seria21BagDeltaError> {
        use Seria21BagDeltaError as E;
        let p = projection.ok_or(E::MissingProjection)?;
        let saved = self.character();
        let after = CharacterVersion {
            owner: saved.state.owner(),
            id: saved.state.id(),
            revision: saved.revision,
        };
        if p.before != self.before_version() || p.after != after {
            return Err(E::VersionMismatch);
        }
        if !p.complete_changes_verified || p.rows.len() != self.bag_changes().len() {
            return Err(E::IncompleteChanges);
        }
        let bag = saved.state.native_bag().ok_or(E::IdentityMismatch)?;
        let mut evidence = BTreeMap::new();
        for row in &p.rows {
            if evidence.insert(row.position.slot, row).is_some() {
                return Err(E::IncompleteChanges);
            }
        }
        let mut bag_deltas = Vec::with_capacity(self.bag_changes().len());
        let mut purchase_projection = None;
        for change in self.bag_changes() {
            let slot = change.after.slot;
            let row = evidence.remove(&slot).ok_or(E::IncompleteChanges)?;
            if row.position != change.after || row.position.identity != bag.slot_identity(slot) {
                return Err(E::IdentityMismatch);
            }
            let core = match row.position.identity {
                Some(identity) => InventoryRow153 {
                    slot,
                    template: u32::try_from(identity.item.get()).map_err(|_| E::ValueOverflow)?,
                    quantity: u32::try_from(identity.quantity).map_err(|_| E::ValueOverflow)?,
                    attributes: row.opaque,
                },
                None => {
                    if row.opaque != [0; 143] {
                        return Err(E::AttributeMismatch);
                    }
                    InventoryRow153::cleared(slot)
                }
            };
            if slot == self.plan().gained.slot {
                purchase_projection = Some(TrustedSeria21Projection {
                    version: after,
                    position: row.position,
                    cera: p.cera,
                    opaque: row.opaque,
                });
            }
            let delta = InventoryNotification::BagDelta(core);
            // Validate exact original ordinary N14 shape before returning any part.
            delta.encode().map_err(E::Wire)?;
            bag_deltas.push(delta);
        }
        if !evidence.is_empty() || purchase_projection.is_none() {
            return Err(E::IncompleteChanges);
        }
        let purchase_and_gold = self
            .plan_reply_and_gold_wallet(purchase_projection.as_ref())
            .map_err(E::Purchase)?;
        Ok(Seria21KnownDeltaParts {
            purchase_and_gold,
            bag_deltas,
        })
    }
}
