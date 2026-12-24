//! 从实际已提交 C25 回执规划离线成功 body。没有网络输出能力。
use crate::CommittedRogerProduction;
use dof100_domain::ExpectedNativeSlot;
use dof100_storage::CharacterVersion;
use dof100_wire::{
    InventoryRow153, Production25Accepted, Production25Debit, Production25Reply, WireError,
};

/// 可信同版本产出槽投影，不从客户端输入或物品模板合成。
/// position 的数量/实例必须对应提交后的完整实际栈，opaque 为可信来源的143字节。
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TrustedProduction25Projection {
    pub version: CharacterVersion,
    pub position: ExpectedNativeSlot,
    pub opaque: [u8; 143],
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Production25ProjectionError {
    MissingProjection,
    VersionMismatch,
    IdentityMismatch,
    ValueOverflow,
    Wire(WireError),
}

impl CommittedRogerProduction {
    /// 未知提交结果无法产生此类型，因此无法使用此成功 body 规划。
    /// 只有已确认可信的完整同版本投影才可提供原版153字节奖励行。
    pub fn plan_production25_reply(
        &self,
        projection: Option<&TrustedProduction25Projection>,
    ) -> Result<Production25Reply, Production25ProjectionError> {
        use Production25ProjectionError as E;
        let projection = projection.ok_or(E::MissingProjection)?;
        let saved = self.character();
        let version = CharacterVersion {
            owner: saved.state.owner(),
            id: saved.state.id(),
            revision: saved.revision,
        };
        if projection.version != version {
            return Err(E::VersionMismatch);
        }
        let gained = self.gained();
        let result = self.resulting_stack();
        let bag = saved.state.native_bag().ok_or(E::IdentityMismatch)?;
        let actual = bag.slot_identity(result.slot).ok_or(E::IdentityMismatch)?;
        if projection.position.slot != result.slot
            || projection.position.identity != Some(actual)
            || !bag.stacks().contains(&result)
            || result.slot != gained.slot
            || result.item != gained.item
            || result.quantity < gained.quantity
        {
            return Err(E::IdentityMismatch);
        }
        let mut debits = self
            .debits()
            .iter()
            .map(|d| {
                Ok(Production25Debit {
                    slot: d.slot,
                    quantity: u32::try_from(d.quantity).map_err(|_| E::ValueOverflow)?,
                })
            })
            .collect::<Result<Vec<_>, E>>()?;
        debits.push(Production25Debit {
            slot: 0,
            quantity: self.gold_cost(),
        });
        let reward = InventoryRow153 {
            slot: gained.slot,
            template: u32::try_from(gained.item.get()).map_err(|_| E::ValueOverflow)?,
            quantity: u32::try_from(gained.quantity).map_err(|_| E::ValueOverflow)?,
            attributes: projection.opaque,
        };
        Ok(Production25Reply::Accepted(
            Production25Accepted::new(debits, reward).map_err(E::Wire)?,
        ))
    }
}
