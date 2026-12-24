use dof100_domain::{AccountId, Character, CharacterId};
use dof100_server::{AccountCargoContext, AccountCargoPhase, AccountCargoService, ErrorCode};
use dof100_storage::{
    AccountCargoOpenRequest, AccountCargoRepository, AccountCargoVersion, CharacterRepository,
    CharacterVersion, MemoryCharacterRepository,
};
use dof100_wire::{AccountCargo305Reply, AccountCargo305Request};

#[test]
fn only_committed_open_receipt_derives_c305_success_body() {
    let store = MemoryCharacterRepository::default();
    let owner = AccountId::new(1).unwrap();
    let id = CharacterId::new(1).unwrap();
    let role = store
        .create(Character::restore(id, owner, "合成".into(), 60, 120000).unwrap())
        .unwrap();
    let header = store.initialize_uncreated_account_cargo(owner).unwrap();
    let selected = CharacterVersion {
        owner,
        id,
        revision: role.revision,
    };
    let context = AccountCargoContext {
        selected: Some(selected),
        phase: AccountCargoPhase::Town,
    };
    let req = AccountCargoOpenRequest {
        character: selected,
        cargo: AccountCargoVersion {
            owner,
            revision: header.revision,
        },
    };
    let service = AccountCargoService::new(&store);
    assert_eq!(
        AccountCargo305Request::decode(&[]),
        Ok(AccountCargo305Request)
    );
    // 只读 header 不是成功凭据，也不会扣费。
    assert_eq!(
        service
            .read_header_trusted(owner, context)
            .unwrap()
            .header
            .capacity,
        0
    );
    assert_eq!(store.load(owner, id).unwrap(), role);
    let committed = service.open_trusted(owner, context, req).unwrap();
    let body = committed.plan_open305_reply();
    assert_eq!(body, AccountCargo305Reply::Accepted);
    assert_eq!(body.encode(), [1]);
    assert_eq!(AccountCargo305Reply::decode(body.encode()), Ok(body));
    assert_eq!(
        store.load(owner, id).unwrap(),
        committed.receipt().character
    );
    assert_eq!(
        store.load_account_cargo(owner).unwrap(),
        committed.receipt().cargo
    );
    assert_eq!(committed.receipt().character.state.gold(), 20000);
    assert_eq!(committed.header_projection().capacity, 1);
    // 原版本重复不再获得成功回执；这里不把业务错误普遍映射成拒绝体。
    assert_eq!(
        service.open_trusted(owner, context, req),
        Err(ErrorCode::Conflict)
    );
}
