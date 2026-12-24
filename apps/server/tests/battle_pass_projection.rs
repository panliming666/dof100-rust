use dof100_domain::{
    AccountId, Character, CharacterId,
    battle_pass::{BattlePass, MissionCategory},
};
use dof100_server::{
    BattlePassProjectionError as P, BattlePassService, CommittedBattlePass,
    TrustedBattlePassContext,
};
use dof100_storage::{
    AccountBattlePassRepository, BattlePassOperation as Op, BattlePassReceipt, BattlePassRequest,
    BattlePassTransactionError, BattlePassVersion, CharacterRepository, CharacterVersion,
    MemoryCharacterRepository, StoreError, VersionedBattlePass, VersionedCharacter,
};
use dof100_wire::{OrdinaryBattlePass1850, OrdinaryBattlePass1851};

fn role(owner: u64, id: u64) -> Character {
    Character::new(
        CharacterId::new(id).unwrap(),
        AccountId::new(owner).unwrap(),
        format!("role{id}"),
    )
    .unwrap()
}
fn key(row: &VersionedCharacter) -> CharacterVersion {
    CharacterVersion {
        owner: row.state.owner(),
        id: row.state.id(),
        revision: row.revision,
    }
}
fn context(row: &VersionedCharacter, revision: u64, day: i64) -> TrustedBattlePassContext {
    TrustedBattlePassContext {
        selected: Some(key(row)),
        pass: BattlePassVersion {
            owner: row.state.owner(),
            revision,
        },
        current_player: true,
        town: true,
        activity_2520_open: true,
        unix_seconds: day * 86400 - 7200,
    }
}
fn account(committed: &CommittedBattlePass) -> BattlePassVersion {
    BattlePassVersion {
        owner: committed.receipt().pass.state.owner(),
        revision: committed.receipt().pass.revision,
    }
}
const VISIT: Op = Op::ShopVisit {
    mission_id: 2,
    visit_count: 1,
    reserved: 0,
};
const CLAIM: Op = Op::ClaimXp {
    category: MissionCategory::Daily,
    mission_id: 2,
    index: 1,
};

#[test]
fn actual_ordinary_commit_preserves_real_rows_and_absolute_experience() {
    let store = MemoryCharacterRepository::default();
    let a = store.create(role(1, 1)).unwrap();
    let b = store.create(role(1, 2)).unwrap();
    let who = a.state.owner();
    store.provision_empty_battle_pass(key(&a)).unwrap();
    let service = BattlePassService::new(&store);
    let first = service
        .apply_trusted(who, context(&a, 0, 7000), VISIT)
        .unwrap();
    let result = service
        .apply_trusted(who, context(&b, 1, 7000), CLAIM)
        .unwrap();
    let selected = key(&result.receipt().character);
    let pass = account(&result);
    let projection = result
        .plan_ordinary_projection(who, selected, pass)
        .unwrap();
    let status = projection.status().encode();
    assert_eq!(
        status,
        [
            0, 0, 0, 0, 1, 0, 0, 0, 200, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0
        ]
    );
    let body = projection.missions().encode();
    assert_eq!(&body[12..24], &[2, 0, 0, 0, 1, 0, 0, 0, 1, 1, 0, 0]);
    assert_eq!(body[528], 0);
    let expected = [
        MissionCategory::Daily,
        MissionCategory::Weekly,
        MissionCategory::Seasonal,
    ]
    .into_iter()
    .flat_map(|category| result.receipt().pass.state.missions(category))
    .collect::<Vec<_>>();
    assert_eq!(expected.len(), 44);
    for (actual, expected) in projection.missions().rows().iter().zip(expected) {
        assert_eq!(
            (actual.id, actual.count, actual.ready, actual.claimed),
            (
                expected.id,
                expected.count,
                expected.ready,
                expected.claimed
            )
        );
    }
    assert_eq!(
        OrdinaryBattlePass1850::decode(&status).unwrap(),
        projection.status()
    );
    assert_eq!(
        OrdinaryBattlePass1851::decode(&body).unwrap(),
        *projection.missions()
    );
    assert_eq!(store.load_battle_pass(who).unwrap(), result.receipt().pass);
    assert_eq!(
        store.load(who, b.state.id()).unwrap(),
        result.receipt().character
    );
    // The old visit receipt cannot be used with a later authoritative account revision.
    assert_eq!(
        first.plan_ordinary_projection(who, key(&first.receipt().character), pass),
        Err(P::StaleVersion)
    );
}

#[test]
fn no_op_receipt_is_projectable_only_with_matching_current_owner_and_versions() {
    let store = MemoryCharacterRepository::default();
    let row = store.create(role(1, 1)).unwrap();
    let who = row.state.owner();
    store.provision_empty_battle_pass(key(&row)).unwrap();
    let service = BattlePassService::new(&store);
    let first = service
        .apply_trusted(who, context(&row, 0, 7000), VISIT)
        .unwrap();
    let actual = &first.receipt().character;
    let replay = service
        .apply_trusted(who, context(actual, 1, 7000), VISIT)
        .unwrap();
    assert!(!replay.receipt().changed);
    let selected = key(actual);
    let pass = account(&replay);
    let p = replay
        .plan_ordinary_projection(who, selected, pass)
        .unwrap();
    assert_eq!(
        p,
        first.plan_ordinary_projection(who, selected, pass).unwrap()
    );
    assert_eq!(
        replay.plan_ordinary_projection(AccountId::new(2).unwrap(), selected, pass),
        Err(P::WrongOwnerOrCharacter)
    );
    assert_eq!(
        replay.plan_ordinary_projection(
            who,
            CharacterVersion {
                id: CharacterId::new(9).unwrap(),
                ..selected
            },
            pass
        ),
        Err(P::WrongOwnerOrCharacter)
    );
    assert_eq!(
        replay.plan_ordinary_projection(who, key(&row), pass),
        Err(P::StaleVersion)
    );
    assert_eq!(
        replay.plan_ordinary_projection(
            who,
            selected,
            BattlePassVersion {
                revision: 2,
                ..pass
            }
        ),
        Err(P::StaleVersion)
    );
}

struct EmptyReceipt(VersionedCharacter);
impl CharacterRepository for EmptyReceipt {
    fn create(&self, _: Character) -> Result<VersionedCharacter, StoreError> {
        panic!("not called")
    }
    fn load(&self, _: AccountId, _: CharacterId) -> Result<VersionedCharacter, StoreError> {
        panic!("not called")
    }
    fn save(&self, _: u64, _: Character) -> Result<VersionedCharacter, StoreError> {
        panic!("not called")
    }
}
impl AccountBattlePassRepository for EmptyReceipt {
    fn load_battle_pass(&self, _: AccountId) -> Result<VersionedBattlePass, StoreError> {
        panic!("not called")
    }
    fn apply_battle_pass(
        &self,
        _: BattlePassRequest,
    ) -> Result<BattlePassReceipt, BattlePassTransactionError> {
        Ok(BattlePassReceipt {
            character: self.0.clone(),
            pass: VersionedBattlePass {
                state: BattlePass::new(self.0.state.owner()),
                revision: 0,
            },
            changed: false,
            claim: None,
        })
    }
}

#[test]
fn defensive_projection_rejects_uninitialized_rows_even_with_matching_receipt_versions() {
    // Deliberate invalid synthetic repository response. A genuine Memory/v4 refresh initializes.
    let repo = EmptyReceipt(VersionedCharacter {
        state: role(1, 1),
        revision: 0,
    });
    let who = repo.0.state.owner();
    let alleged = BattlePassService::new(&repo)
        .apply_trusted(who, context(&repo.0, 0, 7000), Op::Refresh)
        .unwrap();
    assert_eq!(
        alleged.plan_ordinary_projection(who, key(&repo.0), account(&alleged)),
        Err(P::UnavailableState)
    );
}
