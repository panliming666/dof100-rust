use dof100_domain::{
    AccountId, Character, CharacterId,
    battle_pass::{BattlePassError, MissionCategory},
};
use dof100_server::{
    BattlePass1767Error as E, BattlePass1767Service, TrustedBattlePassContext, TrustedShopVisit1767,
};
use dof100_storage::{
    AccountBattlePassRepository, BattlePassReceipt, BattlePassRequest, BattlePassTransactionError,
    BattlePassVersion, CharacterRepository, CharacterVersion, MemoryCharacterRepository,
    StoreError, VersionedBattlePass, VersionedCharacter,
};
use dof100_wire::{BattlePass1767Reply, BattlePass1767Request, WireError};
use std::sync::atomic::{AtomicUsize, Ordering};

fn owner(n: u64) -> AccountId {
    AccountId::new(n).unwrap()
}
fn role(store: &MemoryCharacterRepository, n: u64) -> CharacterVersion {
    let id = CharacterId::new(n).unwrap();
    let owner = owner(1);
    store
        .create(Character::new(id, owner, format!("合成{n}")).unwrap())
        .unwrap();
    CharacterVersion {
        owner,
        id,
        revision: 0,
    }
}
fn context(role: CharacterVersion, revision: u64) -> TrustedBattlePassContext {
    TrustedBattlePassContext {
        selected: Some(role),
        current_player: true,
        town: true,
        activity_2520_open: true,
        unix_seconds: 7000 * 86400 - 7200,
        pass: BattlePassVersion {
            owner: role.owner,
            revision,
        },
    }
}
fn proof(context: TrustedBattlePassContext) -> Option<TrustedShopVisit1767> {
    Some(TrustedShopVisit1767 {
        character: context.selected.unwrap(),
        pass: context.pass,
    })
}
fn body(mode: u8, a: i32, b: i32) -> [u8; 29] {
    let mut raw = [0; 29];
    raw[..13].fill(0xa5);
    raw[13] = mode;
    raw[14..16].copy_from_slice(&2_u16.to_le_bytes());
    raw[16..20].copy_from_slice(&a.to_le_bytes());
    raw[20..24].copy_from_slice(&b.to_le_bytes());
    raw
}
fn expected_reply(body: &[u8]) -> BattlePass1767Reply {
    BattlePass1767Reply::Accepted(BattlePass1767Request::decode(body).unwrap().payload())
}

#[test]
fn actual_visit_replay_and_claim_echo_only_same_committed_payload() {
    let store = MemoryCharacterRepository::default();
    let a = role(&store, 1);
    let b = role(&store, 2);
    store.provision_empty_battle_pass(a).unwrap();
    let service = BattlePass1767Service::new(&store);
    let visit = body(0, i32::MAX, 0);
    let ctx = context(a, 0);
    let first = service
        .apply_trusted(a.owner, ctx, proof(ctx), &visit)
        .unwrap();
    assert_eq!(first.reply(), expected_reply(&visit));
    let saved = first.committed().receipt();
    assert!(saved.changed);
    assert_eq!(saved.pass.revision, 1);
    assert_eq!(saved.character.revision, 1);
    let mission = saved
        .pass
        .state
        .missions(MissionCategory::Daily)
        .iter()
        .find(|row| row.id == 2)
        .unwrap();
    assert_eq!(mission.count, 1);
    assert!(mission.ready);
    let replay = body(0, 1, 0);
    let ctx_b = context(b, 1);
    let again = service
        .apply_trusted(b.owner, ctx_b, proof(ctx_b), &replay)
        .unwrap();
    assert_eq!(again.reply(), expected_reply(&replay));
    assert!(!again.committed().receipt().changed);
    assert_eq!(again.committed().receipt().pass, saved.pass);
    // Original index is only range checked. The actual mission is selected by ID.
    let claim = body(1, 0, 5);
    let awarded = service.apply_trusted(b.owner, ctx_b, None, &claim).unwrap();
    assert_eq!(awarded.reply(), expected_reply(&claim));
    let receipt = awarded.committed().receipt();
    assert_eq!(receipt.claim.unwrap().gained, 200);
    assert_eq!(receipt.character.revision, 1);
    assert_eq!(receipt.pass.revision, 2);
    assert_eq!(store.load_battle_pass(a.owner).unwrap(), receipt.pass);
    assert_eq!(
        service.apply_trusted(
            a.owner,
            context(CharacterVersion { revision: 1, ..a }, 2),
            None,
            &claim
        ),
        Err(E::Transaction(BattlePassError::AlreadyClaimed.into()))
    );
}

#[test]
fn raw_visit_without_independent_proof_or_wrong_scope_cannot_change_state() {
    let store = MemoryCharacterRepository::default();
    let a = role(&store, 1);
    let b = role(&store, 2);
    let before = store.load(a.owner, a.id).unwrap();
    let initial = store.provision_empty_battle_pass(a).unwrap();
    let service = BattlePass1767Service::new(&store);
    let raw = body(0, 1, 0);
    let ctx = context(a, 0);
    assert_eq!(
        service.apply_trusted(a.owner, ctx, None, &raw),
        Err(E::VisitEvidenceRequired)
    );
    assert_eq!(
        service.apply_trusted(a.owner, ctx, proof(context(b, 0)), &raw),
        Err(E::VisitEvidenceMismatch)
    );
    assert_eq!(
        service.apply_trusted(a.owner, ctx, proof(context(a, 1)), &raw),
        Err(E::VisitEvidenceMismatch)
    );
    assert_eq!(
        service.apply_trusted(owner(2), ctx, proof(ctx), &raw),
        Err(E::Transaction(StoreError::NotFound.into()))
    );
    assert_eq!(
        service.apply_trusted(a.owner, ctx, proof(ctx), &raw[..28]),
        Err(E::Wire(WireError::InvalidBodyLength))
    );
    assert_eq!(
        service.apply_trusted(a.owner, ctx, None, &body(1, 0, 1)),
        Err(E::Transaction(BattlePassError::Incomplete.into()))
    );
    assert_eq!(store.load(a.owner, a.id).unwrap(), before);
    assert_eq!(store.load_battle_pass(a.owner).unwrap(), initial);
}

struct Unknown {
    calls: AtomicUsize,
}
impl CharacterRepository for Unknown {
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
impl AccountBattlePassRepository for Unknown {
    fn load_battle_pass(&self, _: AccountId) -> Result<VersionedBattlePass, StoreError> {
        panic!("not called")
    }
    fn apply_battle_pass(
        &self,
        _: BattlePassRequest,
    ) -> Result<BattlePassReceipt, BattlePassTransactionError> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        Err(StoreError::CommitOutcomeUnknown.into())
    }
}
#[test]
fn unknown_commit_not_retried_and_no_ack() {
    let store = Unknown {
        calls: AtomicUsize::new(0),
    };
    let role = CharacterVersion {
        owner: owner(1),
        id: CharacterId::new(1).unwrap(),
        revision: 0,
    };
    let ctx = context(role, 0);
    let service = BattlePass1767Service::new(&store);
    assert_eq!(
        service.apply_trusted(role.owner, ctx, proof(ctx), &body(0, 1, 0)),
        Err(E::Transaction(StoreError::CommitOutcomeUnknown.into()))
    );
    assert_eq!(store.calls.load(Ordering::SeqCst), 1);
}
