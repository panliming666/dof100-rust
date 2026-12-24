//! 已知账号金库头与角色状态的双实体事务合同及内存参考实现。
//! 不建立账号注册、仓库物品或文件持久化。
use crate::{
    CharacterRepository, CharacterVersion, MemoryCharacterRepository, StoreError,
    VersionedCharacter,
};
use dof100_domain::{AccountCargoError, AccountCargoHeader, AccountId, plan_account_cargo_open};
use std::{error::Error, fmt};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct VersionedAccountCargo {
    pub state: AccountCargoHeader,
    pub revision: u64,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct AccountCargoVersion {
    pub owner: AccountId,
    pub revision: u64,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct AccountCargoOpenRequest {
    pub character: CharacterVersion,
    pub cargo: AccountCargoVersion,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AccountCargoReceipt {
    pub character: VersionedCharacter,
    pub cargo: VersionedAccountCargo,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AccountCargoTransactionError {
    Domain(AccountCargoError),
    Store(StoreError),
}
impl fmt::Display for AccountCargoTransactionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Domain(error) => error.fmt(f),
            Self::Store(error) => error.fmt(f),
        }
    }
}
impl Error for AccountCargoTransactionError {}
impl From<StoreError> for AccountCargoTransactionError {
    fn from(error: StoreError) -> Self {
        Self::Store(error)
    }
}
impl From<AccountCargoError> for AccountCargoTransactionError {
    fn from(error: AccountCargoError) -> Self {
        Self::Domain(error)
    }
}

impl AccountCargoOpenRequest {
    /// 先于 I/O 拒绝跨账号请求，不授权调用者。
    pub fn validate_scope(self) -> Result<(), AccountCargoTransactionError> {
        if self.character.owner != self.cargo.owner {
            return Err(StoreError::NotFound.into());
        }
        Ok(())
    }

    /// 对已被仓储正确保护的两份记录计算候选，不执行 I/O。
    /// 逻辑错误仍按角色、账号、版本、领域规则、版本加一顺序。
    /// 调用方须持有两实体保护，直到同一次原子提交。
    pub fn prepare_locked(
        self,
        character: Option<&VersionedCharacter>,
        cargo: Option<&VersionedAccountCargo>,
    ) -> Result<AccountCargoReceipt, AccountCargoTransactionError> {
        self.validate_scope()?;
        let current_character = character
            .filter(|row| {
                row.state.id() == self.character.id && row.state.owner() == self.character.owner
            })
            .ok_or(StoreError::NotFound)?;
        let current_cargo = cargo
            .filter(|row| row.state.owner() == self.cargo.owner)
            .ok_or(StoreError::NotFound)?;
        if current_character.revision != self.character.revision
            || current_cargo.revision != self.cargo.revision
        {
            return Err(StoreError::RevisionConflict.into());
        }
        let plan = plan_account_cargo_open(&current_character.state, current_cargo.state)?;
        let next_character =
            current_character.checked_replacement(self.character.revision, plan.character)?;
        let revision = current_cargo
            .revision
            .checked_add(1)
            .ok_or(StoreError::RevisionOverflow)?;
        let next_cargo = VersionedAccountCargo {
            state: plan.cargo,
            revision,
        };
        Ok(AccountCargoReceipt {
            character: next_character,
            cargo: next_cargo,
        })
    }
}

/// 调用层须先验证当前真实角色和账号权限。此 trait 不注册账号或隐式
/// 建立金库记录。成功同时提交角色与账号的版本，失败不产生部分入账；
/// 持久化实现未来须原样传播 CommitOutcomeUnknown，调用层不得自动重放。
pub trait AccountCargoRepository: CharacterRepository {
    fn load_account_cargo(&self, owner: AccountId) -> Result<VersionedAccountCargo, StoreError>;

    fn open_account_cargo(
        &self,
        request: AccountCargoOpenRequest,
    ) -> Result<AccountCargoReceipt, AccountCargoTransactionError>;
}

impl MemoryCharacterRepository {
    /// 仅供可信合成 fixture 明确建立已知未开通账号状态。
    /// 不是账号注册，角色 create/load 不会调用它，已存在记录不可重置。
    pub fn initialize_uncreated_account_cargo(
        &self,
        owner: AccountId,
    ) -> Result<VersionedAccountCargo, StoreError> {
        let mut cargo = self
            .account_cargo
            .write()
            .map_err(|_| StoreError::Unavailable)?;
        if cargo.contains_key(&owner) {
            return Err(StoreError::AlreadyExists);
        }
        let row = VersionedAccountCargo {
            state: AccountCargoHeader::known_uncreated(owner),
            revision: 0,
        };
        cargo.insert(owner, row);
        Ok(row)
    }
}

impl AccountCargoRepository for MemoryCharacterRepository {
    fn load_account_cargo(&self, owner: AccountId) -> Result<VersionedAccountCargo, StoreError> {
        let cargo = self
            .account_cargo
            .read()
            .map_err(|_| StoreError::Unavailable)?;
        cargo
            .get(&owner)
            .filter(|row| row.state.owner() == owner)
            .copied()
            .ok_or(StoreError::NotFound)
    }

    fn open_account_cargo(
        &self,
        request: AccountCargoOpenRequest,
    ) -> Result<AccountCargoReceipt, AccountCargoTransactionError> {
        request.validate_scope()?;

        // 唯一的双锁顺序：角色表 -> 账号仓库表。普通角色事务只锁角色表，
        // 账号头读取/合成初始化只锁账号表，没有相反顺序的入口。
        // 双锁保护持续到双方候选全部验证并替换，之后才有任何观察者继续读取。
        let mut rows = self.rows.write().map_err(|_| StoreError::Unavailable)?;
        let mut cargo = self
            .account_cargo
            .write()
            .map_err(|_| StoreError::Unavailable)?;
        let receipt = request.prepare_locked(
            rows.get(&request.character.id),
            cargo.get(&request.cargo.owner),
        )?;
        // 两份候选、角色原生状态、版本和扣费均已验证，持锁一起替换。
        rows.insert(request.character.id, receipt.character.clone());
        cargo.insert(request.cargo.owner, receipt.cargo);
        Ok(receipt)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{CharacterGoldTransferRepository, GoldTransfer};
    use dof100_domain::{Character, CharacterId, NativeBagState, NativeWearState};
    use std::sync::{Arc, Barrier};

    fn owner(n: u64) -> AccountId {
        AccountId::new(n).unwrap()
    }
    fn id(n: u64) -> CharacterId {
        CharacterId::new(n).unwrap()
    }
    fn role(n: u64, who: u64, level: u8, gold: u64) -> Character {
        Character::restore(id(n), owner(who), format!("合成{n}"), level, gold).unwrap()
    }
    fn key(row: &VersionedCharacter) -> CharacterVersion {
        CharacterVersion {
            owner: row.state.owner(),
            id: row.state.id(),
            revision: row.revision,
        }
    }
    fn cargo_key(row: VersionedAccountCargo) -> AccountCargoVersion {
        AccountCargoVersion {
            owner: row.state.owner(),
            revision: row.revision,
        }
    }
    fn request(row: &VersionedCharacter, cargo: VersionedAccountCargo) -> AccountCargoOpenRequest {
        AccountCargoOpenRequest {
            character: key(row),
            cargo: cargo_key(cargo),
        }
    }
    fn read(store: &MemoryCharacterRepository, row: &VersionedCharacter) -> VersionedCharacter {
        store.load(row.state.owner(), row.state.id()).unwrap()
    }

    #[test]
    fn known_uncreated_is_explicit_and_cannot_reset_or_leak_other_account() {
        let store = MemoryCharacterRepository::default();
        let role = store.create(role(1, 1, 60, 100000)).unwrap();
        let unknown = AccountCargoOpenRequest {
            character: key(&role),
            cargo: AccountCargoVersion {
                owner: owner(1),
                revision: 0,
            },
        };
        assert_eq!(
            store.load_account_cargo(owner(1)),
            Err(StoreError::NotFound)
        );
        assert_eq!(
            store.open_account_cargo(unknown),
            Err(StoreError::NotFound.into())
        );
        let initialized = store.initialize_uncreated_account_cargo(owner(1)).unwrap();
        let outsider = store.initialize_uncreated_account_cargo(owner(2)).unwrap();
        assert_eq!(
            store.open_account_cargo(request(&role, outsider)),
            Err(StoreError::NotFound.into())
        );
        let mut forged = request(&role, outsider);
        forged.character.owner = owner(2);
        assert_eq!(
            store.open_account_cargo(forged),
            Err(StoreError::NotFound.into())
        );
        assert_eq!(read(&store, &role), role);
        assert_eq!(store.load_account_cargo(owner(1)).unwrap(), initialized);
        let opened = store
            .open_account_cargo(request(&role, initialized))
            .unwrap();
        assert_eq!(
            (opened.character.state.gold(), opened.character.revision),
            (0, 1)
        );
        assert_eq!(
            (opened.cargo.state.capacity(), opened.cargo.revision),
            (1, 1)
        );
        assert_eq!(
            store.open_account_cargo(request(&role, initialized)),
            Err(StoreError::RevisionConflict.into())
        );
        assert_eq!(
            store.open_account_cargo(request(&opened.character, opened.cargo)),
            Err(AccountCargoError::AlreadyOpened.into())
        );
        assert_eq!(
            store.initialize_uncreated_account_cargo(owner(1)),
            Err(StoreError::AlreadyExists)
        );
        assert_eq!(store.load_account_cargo(owner(1)).unwrap(), opened.cargo);
        assert_eq!(store.load_account_cargo(owner(2)).unwrap(), outsider);
    }

    #[test]
    fn domain_and_stale_failures_keep_both_revisions_and_gold() {
        let store = MemoryCharacterRepository::default();
        let account = store.initialize_uncreated_account_cargo(owner(1)).unwrap();
        for (n, level, gold, expected) in [
            (1, 59, 100000, AccountCargoError::LevelTooLow),
            (2, 60, 99999, AccountCargoError::InsufficientGold),
            (
                3,
                60,
                i32::MAX as u64 + 1,
                AccountCargoError::GoldOutsideOriginalRange,
            ),
        ] {
            let row = store.create(role(n, 1, level, gold)).unwrap();
            assert_eq!(
                store.open_account_cargo(request(&row, account)),
                Err(expected.into())
            );
            assert_eq!(read(&store, &row), row);
            assert_eq!(store.load_account_cargo(owner(1)).unwrap(), account);
        }
        let row = store.create(role(4, 1, 60, 200000)).unwrap();
        let mut stale = request(&row, account);
        stale.cargo.revision = 1;
        assert_eq!(
            store.open_account_cargo(stale),
            Err(StoreError::RevisionConflict.into())
        );
        let mut changed = row.state.clone();
        changed.credit_gold(4).unwrap();
        let saved = store.save(row.revision, changed).unwrap();
        assert_eq!(
            store.open_account_cargo(request(&row, account)),
            Err(StoreError::RevisionConflict.into())
        );
        assert_eq!(read(&store, &saved), saved);
        assert_eq!(store.load_account_cargo(owner(1)).unwrap(), account);
    }

    #[test]
    fn either_revision_overflow_rejects_both_without_mutating() {
        let store = MemoryCharacterRepository::default();
        let cargo = store.initialize_uncreated_account_cargo(owner(1)).unwrap();
        let mut max_role = store.create(role(1, 1, 60, 100000)).unwrap();
        max_role.revision = u64::MAX;
        store
            .rows
            .write()
            .unwrap()
            .insert(max_role.state.id(), max_role.clone());
        assert_eq!(
            store.open_account_cargo(request(&max_role, cargo)),
            Err(StoreError::RevisionOverflow.into())
        );
        assert_eq!(read(&store, &max_role), max_role);
        assert_eq!(store.load_account_cargo(owner(1)).unwrap(), cargo);
        let other = store.create(role(2, 1, 60, 100000)).unwrap();
        let cargo = VersionedAccountCargo {
            revision: u64::MAX,
            ..cargo
        };
        store.account_cargo.write().unwrap().insert(owner(1), cargo);
        assert_eq!(
            store.open_account_cargo(request(&other, cargo)),
            Err(StoreError::RevisionOverflow.into())
        );
        assert_eq!(read(&store, &other), other);
        assert_eq!(store.load_account_cargo(owner(1)).unwrap(), cargo);
    }

    #[test]
    fn simultaneous_same_account_open_debits_only_winner_and_preserves_other_role() {
        let store = Arc::new(MemoryCharacterRepository::default());
        let account = store.initialize_uncreated_account_cargo(owner(1)).unwrap();
        let mut first = role(1, 1, 60, 120000);
        first
            .initialize_native_bag(NativeBagState::empty())
            .unwrap();
        first
            .initialize_native_wear(NativeWearState::empty())
            .unwrap();
        let first = store.create(first).unwrap();
        let second = store.create(role(2, 1, 60, 120000)).unwrap();
        let barrier = Barrier::new(2);
        let outcomes = std::thread::scope(|scope| {
            let a = scope.spawn(|| {
                barrier.wait();
                store.open_account_cargo(request(&first, account))
            });
            let b = scope.spawn(|| {
                barrier.wait();
                store.open_account_cargo(request(&second, account))
            });
            [a.join().unwrap(), b.join().unwrap()]
        });
        assert_eq!(outcomes.iter().filter(|result| result.is_ok()).count(), 1);
        assert_eq!(
            outcomes
                .iter()
                .filter(|result| **result == Err(StoreError::RevisionConflict.into()))
                .count(),
            1
        );
        let winner = outcomes.into_iter().find_map(Result::ok).unwrap();
        assert_eq!(
            (winner.cargo.state.capacity(), winner.cargo.revision),
            (1, 1)
        );
        let a = read(&store, &first);
        let b = read(&store, &second);
        assert_eq!(a.state.gold() + b.state.gold(), 140000);
        assert_eq!(a.revision + b.revision, 1);
        let (won, original, loser, original_loser) = if a.state.id() == winner.character.state.id()
        {
            (&a, &first, &b, &second)
        } else {
            (&b, &second, &a, &first)
        };
        let mut expected = original.state.clone();
        expected.spend_gold(100000).unwrap();
        assert_eq!(&won.state, &expected);
        assert_eq!(loser, original_loser);
        assert_eq!(
            store.open_account_cargo(request(loser, winner.cargo)),
            Err(AccountCargoError::AlreadyOpened.into())
        );
        assert_eq!(read(&store, loser), *loser);
    }

    #[test]
    fn concurrent_ordinary_role_save_and_cargo_open_cannot_overwrite_either_commit() {
        let store = MemoryCharacterRepository::default();
        let cargo = store.initialize_uncreated_account_cargo(owner(1)).unwrap();
        let row = store.create(role(1, 1, 60, 120000)).unwrap();
        let mut ordinary = row.state.clone();
        ordinary.credit_gold(5).unwrap();
        let barrier = Barrier::new(2);
        let (open, save) = std::thread::scope(|scope| {
            let a = scope.spawn(|| {
                barrier.wait();
                store.open_account_cargo(request(&row, cargo))
            });
            let b = scope.spawn(|| {
                barrier.wait();
                store.save(row.revision, ordinary)
            });
            (a.join().unwrap(), b.join().unwrap())
        });
        let observed = read(&store, &row);
        let header = store.load_account_cargo(owner(1)).unwrap();
        match (open, save) {
            (Ok(receipt), Err(StoreError::RevisionConflict)) => {
                assert_eq!((observed.state.gold(), observed.revision), (20000, 1));
                assert_eq!(observed, receipt.character);
                assert_eq!(header, receipt.cargo);
            }
            (Err(AccountCargoTransactionError::Store(StoreError::RevisionConflict)), Ok(saved)) => {
                assert_eq!((observed.state.gold(), observed.revision), (120005, 1));
                assert_eq!(observed, saved);
                assert_eq!(header, cargo);
            }
            unexpected => panic!("unexpected concurrent outcome: {unexpected:?}"),
        }
    }

    #[test]
    fn independent_accounts_and_existing_role_gold_transfer_are_isolated() {
        let store = MemoryCharacterRepository::default();
        let cargo_a = store.initialize_uncreated_account_cargo(owner(1)).unwrap();
        let cargo_b = store.initialize_uncreated_account_cargo(owner(2)).unwrap();
        let a = store.create(role(1, 1, 60, 120000)).unwrap();
        let b = store.create(role(2, 2, 60, 130000)).unwrap();
        let open_a = store.open_account_cargo(request(&a, cargo_a)).unwrap();
        assert_eq!(store.load_account_cargo(owner(2)).unwrap(), cargo_b);
        assert_eq!(read(&store, &b), b);
        let open_b = store.open_account_cargo(request(&b, cargo_b)).unwrap();
        let transfer = store
            .transfer_gold(GoldTransfer {
                source: key(&open_a.character),
                target: key(&open_b.character),
                amount: 1000,
            })
            .unwrap();
        assert_eq!(
            (transfer.source.state.gold(), transfer.target.state.gold()),
            (19000, 31000)
        );
        assert_eq!(store.load_account_cargo(owner(1)).unwrap(), open_a.cargo);
        assert_eq!(store.load_account_cargo(owner(2)).unwrap(), open_b.cargo);
    }

    #[test]
    fn error_type_preserves_unknown_outcome_without_treating_it_as_success() {
        // Memory 事务无持久化 COMMIT，因此本测试仅覆盖类型映射，不伪造故障。
        let error = AccountCargoTransactionError::from(StoreError::CommitOutcomeUnknown);
        assert_eq!(
            error,
            AccountCargoTransactionError::Store(StoreError::CommitOutcomeUnknown)
        );
    }
}
