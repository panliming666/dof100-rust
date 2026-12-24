//! 已证普通战令账号进度的合成双版本事务，不创建真实账号或持久数据库。
use crate::{
    CharacterRepository, CharacterVersion, MemoryCharacterRepository, StoreError,
    VersionedCharacter,
};
use dof100_domain::{
    AccountId,
    battle_pass::{
        BattlePass, BattlePassContext, BattlePassError, MissionCategory, MissionXpClaim,
    },
};

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct VersionedBattlePass {
    pub state: BattlePass,
    pub revision: u64,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct BattlePassVersion {
    pub owner: AccountId,
    pub revision: u64,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum BattlePassOperation {
    Refresh,
    ShopVisit {
        mission_id: u16,
        visit_count: i32,
        reserved: i32,
    },
    ClaimXp {
        category: MissionCategory,
        mission_id: u16,
        index: usize,
    },
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct BattlePassRequest {
    pub character: CharacterVersion,
    pub pass: BattlePassVersion,
    pub context: BattlePassContext,
    pub operation: BattlePassOperation,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BattlePassReceipt {
    pub character: VersionedCharacter,
    pub pass: VersionedBattlePass,
    pub changed: bool,
    pub claim: Option<MissionXpClaim>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum BattlePassTransactionError {
    Domain(BattlePassError),
    Store(StoreError),
}
impl From<StoreError> for BattlePassTransactionError {
    fn from(error: StoreError) -> Self {
        Self::Store(error)
    }
}
impl From<BattlePassError> for BattlePassTransactionError {
    fn from(error: BattlePassError) -> Self {
        Self::Domain(error)
    }
}

impl BattlePassRequest {
    pub fn validate_scope(&self) -> Result<(), StoreError> {
        if self.character.owner != self.pass.owner || self.character.owner != self.context.owner {
            return Err(StoreError::NotFound);
        }
        Ok(())
    }

    /// 仅可信仓储在锁定实际两条记录后调用；纯计划，不写入或授权任何玩法。
    pub fn prepare_locked(
        &self,
        character: Option<&VersionedCharacter>,
        account: Option<&VersionedBattlePass>,
    ) -> Result<BattlePassReceipt, BattlePassTransactionError> {
        self.validate_scope()?;
        let expected = self.character;
        let current = character
            .filter(|r| r.state.owner() == expected.owner && r.state.id() == expected.id)
            .ok_or(StoreError::NotFound)?;
        if current.revision != expected.revision {
            return Err(StoreError::RevisionConflict.into());
        }
        let pass = account
            .filter(|p| p.state.owner() == self.pass.owner)
            .ok_or(StoreError::NotFound)?;
        if pass.revision != self.pass.revision {
            return Err(StoreError::RevisionConflict.into());
        }

        let mut candidate = pass.state.clone();
        let claim = match self.operation {
            BattlePassOperation::Refresh => {
                candidate.refresh(self.context)?;
                None
            }
            BattlePassOperation::ShopVisit {
                mission_id,
                visit_count,
                reserved,
            } => {
                candidate.record_shop_visit(self.context, mission_id, visit_count, reserved)?;
                None
            }
            BattlePassOperation::ClaimXp {
                category,
                mission_id,
                index,
            } => Some(candidate.claim_mission(self.context, category, mission_id, index)?),
        };
        let changed = candidate != pass.state;
        if !changed {
            return Ok(BattlePassReceipt {
                character: current.clone(),
                pass: pass.clone(),
                changed,
                claim,
            });
        }
        let next_character =
            current.checked_replacement(expected.revision, current.state.clone())?;
        let next_pass = VersionedBattlePass {
            state: candidate,
            revision: pass
                .revision
                .checked_add(1)
                .ok_or(StoreError::RevisionOverflow)?,
        };
        Ok(BattlePassReceipt {
            character: next_character,
            pass: next_pass,
            changed,
            claim,
        })
    }
}

/// 此边界不实施身份认证、活动/时钟校验来源或真实到访检测。
/// 必须由可信宿主调用；没有File/MySQL实现，不能自动切换至内存。
pub trait AccountBattlePassRepository: CharacterRepository {
    fn load_battle_pass(&self, owner: AccountId) -> Result<VersionedBattlePass, StoreError>;

    fn apply_battle_pass(
        &self,
        request: BattlePassRequest,
    ) -> Result<BattlePassReceipt, BattlePassTransactionError>;
}

impl MemoryCharacterRepository {
    /// 显式合成记录初始化，只允许现有同属角色及准确版本。
    /// 不通过业务读/写自动创建账号记录，也不读取任何外部存档。
    pub fn provision_empty_battle_pass(
        &self,
        expected: CharacterVersion,
    ) -> Result<VersionedBattlePass, StoreError> {
        let rows = self.rows.read().map_err(|_| StoreError::Unavailable)?;
        let row = rows
            .get(&expected.id)
            .filter(|r| r.state.owner() == expected.owner)
            .ok_or(StoreError::NotFound)?;
        if row.revision != expected.revision {
            return Err(StoreError::RevisionConflict);
        }
        let mut passes = self
            .battle_pass
            .write()
            .map_err(|_| StoreError::Unavailable)?;
        if passes.contains_key(&expected.owner) {
            return Err(StoreError::AlreadyExists);
        }
        let pass = VersionedBattlePass {
            state: BattlePass::new(expected.owner),
            revision: 0,
        };
        passes.insert(expected.owner, pass.clone());
        Ok(pass)
    }
}

impl AccountBattlePassRepository for MemoryCharacterRepository {
    fn load_battle_pass(&self, owner: AccountId) -> Result<VersionedBattlePass, StoreError> {
        let passes = self
            .battle_pass
            .read()
            .map_err(|_| StoreError::Unavailable)?;
        passes.get(&owner).cloned().ok_or(StoreError::NotFound)
    }

    fn apply_battle_pass(
        &self,
        request: BattlePassRequest,
    ) -> Result<BattlePassReceipt, BattlePassTransactionError> {
        let expected = request.character;
        request.validate_scope()?;
        // 所有多记录操作统一先锁角色，后锁独立账号记录；不反向取锁。
        let mut rows = self.rows.write().map_err(|_| StoreError::Unavailable)?;
        let current = rows
            .get_mut(&expected.id)
            .filter(|r| r.state.owner() == expected.owner)
            .ok_or(StoreError::NotFound)?;
        if current.revision != expected.revision {
            return Err(StoreError::RevisionConflict.into());
        }
        let mut passes = self
            .battle_pass
            .write()
            .map_err(|_| StoreError::Unavailable)?;
        let pass = passes
            .get_mut(&request.pass.owner)
            .filter(|p| p.state.owner() == request.pass.owner)
            .ok_or(StoreError::NotFound)?;
        if pass.revision != request.pass.revision {
            return Err(StoreError::RevisionConflict.into());
        }

        let receipt = request.prepare_locked(Some(current), Some(pass))?;
        if receipt.changed {
            // 两个候选和所有版本均验证完，才在双锁内同时发布。
            *current = receipt.character.clone();
            *pass = receipt.pass.clone();
        }
        Ok(receipt)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use dof100_domain::{Character, CharacterId};

    fn role(store: &MemoryCharacterRepository, id: u64) -> CharacterVersion {
        let owner = AccountId::new(1).unwrap();
        let id = CharacterId::new(id).unwrap();
        let state = Character::new(id, owner, format!("role{}", id.get())).unwrap();
        store.create(state).unwrap();
        CharacterVersion {
            owner,
            id,
            revision: 0,
        }
    }

    fn refresh(role: CharacterVersion, revision: u64) -> BattlePassRequest {
        BattlePassRequest {
            character: role,
            pass: BattlePassVersion {
                owner: role.owner,
                revision,
            },
            context: BattlePassContext {
                owner: role.owner,
                unix_seconds: 7000 * 86400 - 7200,
                activity_open: true,
            },
            operation: BattlePassOperation::Refresh,
        }
    }

    #[test]
    fn both_revision_overflows_preserve_both_records() {
        for account_overflow in [false, true] {
            let store = MemoryCharacterRepository::default();
            let mut version = role(&store, 1);
            store.provision_empty_battle_pass(version).unwrap();
            let mut pass_rev = 0;
            if account_overflow {
                store
                    .battle_pass
                    .write()
                    .unwrap()
                    .get_mut(&version.owner)
                    .unwrap()
                    .revision = u64::MAX;
                pass_rev = u64::MAX;
            } else {
                store
                    .rows
                    .write()
                    .unwrap()
                    .get_mut(&version.id)
                    .unwrap()
                    .revision = u64::MAX;
                version.revision = u64::MAX;
            }
            let before_role = store.load(version.owner, version.id).unwrap();
            let before_pass = store.load_battle_pass(version.owner).unwrap();
            assert_eq!(
                store.apply_battle_pass(refresh(version, pass_rev)),
                Err(StoreError::RevisionOverflow.into())
            );
            assert_eq!(store.load(version.owner, version.id).unwrap(), before_role);
            assert_eq!(store.load_battle_pass(version.owner).unwrap(), before_pass);
        }
    }

    #[test]
    fn provision_requires_existing_current_role_and_never_replaces_account() {
        let store = MemoryCharacterRepository::default();
        let a = role(&store, 1);
        let b = role(&store, 2);
        assert_eq!(
            store.apply_battle_pass(refresh(a, 0)),
            Err(StoreError::NotFound.into())
        );
        assert_eq!(
            store.provision_empty_battle_pass(CharacterVersion { revision: 1, ..a }),
            Err(StoreError::RevisionConflict)
        );
        let new = store.provision_empty_battle_pass(a).unwrap();
        assert_eq!(new.revision, 0);
        assert_eq!(new.state.day(), None);
        assert_eq!(
            store.provision_empty_battle_pass(b),
            Err(StoreError::AlreadyExists)
        );
        assert_eq!(store.load_battle_pass(a.owner).unwrap(), new);
    }
}
