//! 同一次真实C19已提交快照的限定离线同步规划。
//! 用户/客户端不能提供投影，不能构造假的提交凭据；不实现 N2 或完整穿戴N13。
use crate::CommittedC19;
use dof100_domain::{ExpectedNativeSlot, NativeTitleInstance, TITLE_ACTOR_SLOT};
use dof100_storage::{CharacterVersion, VersionedCharacter};
use dof100_wire::{InventoryNotification, InventoryRow153, MainBag13, WireError};
use std::collections::BTreeMap;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ProjectedBagAttributes {
    pub position: ExpectedNativeSlot,
    pub opaque: [u8; 143],
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ProjectedWornAttributes {
    pub item: NativeTitleInstance,
    pub opaque: [u8; 143],
}
/// 可信上游必须为同账号、角色和已提交版本提供完全匹配的投影。
/// Rust尚未实现原版钱包1/装备属性的真实读取来源，缺失不能默认零。
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TrustedInventoryProjection {
    pub version: CharacterVersion,
    pub wallet1: u32,
    pub wallet0_attributes: [u8; 143],
    pub wallet1_attributes: [u8; 143],
    pub bag: Vec<ProjectedBagAttributes>,
    pub worn_title: Option<ProjectedWornAttributes>,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum InventorySyncError {
    VersionMismatch,
    MissingState,
    QuantityOverflow,
    IncompleteProjection,
    IdentityMismatch,
    DuplicatePosition,
    Wire(WireError),
}

/// 这是同步内容计划，不是完整消息序列：真实N2人物刷新尚未实现。
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct InventorySyncPlan {
    pub main: InventoryNotification,
    pub emptied_bag: Option<InventoryNotification>,
    pub worn_title: Option<InventoryNotification>,
    /// 原版称号变化的 N14 worn 之前须先作人物刷新，此切片明确缺少N2。
    pub requires_actor_refresh: bool,
}
/// 内部共享主背包规划。只供已获可信提交回执的应用入口，不公开任意快照出口。
/// 调用方独立处理 worn_title 投影和后续消息，避免把主背包当完整穿戴快照。
pub(crate) fn plan_main_bag(
    character: &VersionedCharacter,
    projection: &TrustedInventoryProjection,
) -> Result<InventoryNotification, InventorySyncError> {
    use InventorySyncError as E;
    if projection.version
        != (CharacterVersion {
            owner: character.state.owner(),
            id: character.state.id(),
            revision: character.revision,
        })
    {
        return Err(E::VersionMismatch);
    }
    let state = &character.state;
    let bag = state.native_bag().ok_or(E::MissingState)?;
    let gold = u32::try_from(state.gold()).map_err(|_| E::QuantityOverflow)?;
    let mut rows = vec![
        InventoryRow153 {
            slot: 0,
            template: 0,
            quantity: gold,
            attributes: projection.wallet0_attributes,
        },
        InventoryRow153 {
            slot: 1,
            template: 1,
            quantity: projection.wallet1,
            attributes: projection.wallet1_attributes,
        },
    ];
    let mut projected = BTreeMap::new();
    for row in &projection.bag {
        if projected.insert(row.position.slot, row).is_some() {
            return Err(E::DuplicatePosition);
        }
    }
    if projected.len() != bag.stacks().len() {
        return Err(E::IncompleteProjection);
    }
    for stack in bag.stacks() {
        let p = projected
            .remove(&stack.slot)
            .ok_or(E::IncompleteProjection)?;
        let actual = bag.slot_identity(stack.slot).ok_or(E::IdentityMismatch)?;
        if p.position.identity != Some(actual) {
            return Err(E::IdentityMismatch);
        }
        rows.push(InventoryRow153 {
            slot: stack.slot,
            template: u32::try_from(stack.item.get()).map_err(|_| E::QuantityOverflow)?,
            quantity: u32::try_from(stack.quantity).map_err(|_| E::QuantityOverflow)?,
            attributes: p.opaque,
        });
    }
    rows.sort_by_key(|r| r.slot);
    Ok(InventoryNotification::MainBag(
        MainBag13::new(bag.extra_slots(), rows).map_err(E::Wire)?,
    ))
}

impl CommittedC19 {
    pub fn plan_inventory_sync(
        &self,
        projection: &TrustedInventoryProjection,
    ) -> Result<InventorySyncPlan, InventorySyncError> {
        use InventorySyncError as E;
        let main = plan_main_bag(&self.character, projection)?;
        let state = &self.character.state;
        let bag = state.native_bag().ok_or(E::MissingState)?;
        let (emptied_bag, worn_title) = if let Some(slot) = self.title_bag_slot {
            let wear = state.native_wear().ok_or(E::MissingState)?;
            let emptied = if bag.slot_identity(slot).is_none() {
                Some(InventoryNotification::BagDelta(InventoryRow153::cleared(
                    slot,
                )))
            } else {
                None
            };
            let worn = match (wear.title(), &projection.worn_title) {
                (None, None) => InventoryRow153::cleared(TITLE_ACTOR_SLOT),
                (Some(actual), Some(p)) if actual == p.item => InventoryRow153 {
                    slot: TITLE_ACTOR_SLOT,
                    template: u32::try_from(actual.item.get()).map_err(|_| E::QuantityOverflow)?,
                    quantity: 1,
                    attributes: p.opaque,
                },
                (Some(_), None) => return Err(E::IncompleteProjection),
                _ => return Err(E::IdentityMismatch),
            };
            (emptied, Some(InventoryNotification::WornTitleDelta(worn)))
        } else {
            // 普通背包移动没有穿戴通知；不接受未使用的额外投影。
            if projection.worn_title.is_some() {
                return Err(E::IdentityMismatch);
            }
            (None, None)
        };
        Ok(InventorySyncPlan {
            main,
            emptied_bag,
            worn_title,
            requires_actor_refresh: self.title_bag_slot.is_some(),
        })
    }
}
