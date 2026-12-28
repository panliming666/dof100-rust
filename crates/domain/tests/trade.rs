use dof100_domain::{
    AccountId, Character, CharacterId, Inventory, InventoryError, InventoryRules, ItemId, Trade,
    TradeAssets, TradeError, TradeOffer, TradeParty, TradePhase,
};
use std::collections::BTreeMap;

fn item(n: u64) -> ItemId {
    ItemId::new(n).unwrap()
}
fn party(n: u64) -> TradeParty {
    TradeParty {
        account: AccountId::new(n).unwrap(),
        character: CharacterId::new(n).unwrap(),
        session_generation: 1,
    }
}
fn character(
    p: TradeParty,
    gold: u64,
    rules: &InventoryRules,
    items: &[(ItemId, u64)],
) -> Character {
    Character::restore_with_inventory(
        p.character,
        p.account,
        format!("Hero{}", p.character.get()),
        1,
        gold,
        Inventory::from_counts(rules, items.iter().copied()).unwrap(),
    )
    .unwrap()
}
fn assets<'a>(
    p: TradeParty,
    rev: u64,
    ch: &'a Character,
    transferable: &'a BTreeMap<ItemId, u64>,
    cap: u64,
) -> TradeAssets<'a> {
    TradeAssets {
        party: p,
        revision: rev,
        character: ch,
        transferable,
        wallet_cap: cap,
    }
}
fn opened(a: TradeParty, b: TradeParty) -> Trade {
    let mut trade = Trade::invite(a, b, 10).unwrap();
    trade.answer(b, true, 11).unwrap();
    trade
}

#[test]
fn trade_invitation_requires_exact_target_session_and_unexpired_invite() {
    let a = party(1);
    let b = party(2);
    assert!(matches!(
        Trade::invite(a, a, 0),
        Err(TradeError::InvalidParty)
    ));
    let mut t = Trade::invite(a, b, 10).unwrap();
    let stale = TradeParty {
        session_generation: 2,
        ..b
    };
    assert_eq!(t.answer(stale, true, 20), Err(TradeError::InvalidParty));
    assert_eq!(t.answer(a, true, 20), Err(TradeError::InvalidParty));
    assert_eq!(t.answer(b, true, 40), Err(TradeError::Expired));
    assert_eq!(t.phase(), TradePhase::Cancelled);
    assert_eq!(t.answer(b, true, 20), Err(TradeError::WrongPhase));
}

#[test]
fn trade_offer_requires_authoritative_transferability_and_invalidates_prior_locks() {
    let a = party(1);
    let b = party(2);
    let ore = item(3);
    let rules = InventoryRules::new(4, [(ore, 10)]).unwrap();
    let ac = character(a, 100, &rules, &[(ore, 4)]);
    let bc = character(b, 100, &rules, &[]);
    let allowed = BTreeMap::from([(ore, 2)]);
    let none = BTreeMap::new();
    let av = assets(a, 3, &ac, &allowed, 1000);
    let bv = assets(b, 4, &bc, &none, 1000);
    let mut t = opened(a, b);
    assert_eq!(
        TradeOffer::new(0, [(ore, 1), (ore, 1)]),
        Err(TradeError::InvalidOffer)
    );
    assert_eq!(
        t.replace_offer(&av, 0, TradeOffer::new(101, []).unwrap()),
        Err(TradeError::InvalidOffer)
    );
    assert_eq!(
        t.replace_offer(&av, 0, TradeOffer::new(1, [(ore, 3)]).unwrap()),
        Err(TradeError::InvalidOffer)
    );
    t.replace_offer(&av, 0, TradeOffer::new(1, [(ore, 2)]).unwrap())
        .unwrap();
    t.lock(&av, 1).unwrap();
    assert_eq!(t.confirm(a, 1), Err(TradeError::NotLocked));
    assert_eq!(
        t.replace_offer(&av, 1, TradeOffer::default()),
        Err(TradeError::Locked)
    );
    t.replace_offer(&bv, 1, TradeOffer::new(20, []).unwrap())
        .unwrap();
    assert_eq!(t.lock(&av, 1), Err(TradeError::StaleRevision));
    assert_eq!(t.confirm(a, 2), Err(TradeError::NotLocked));
    assert_eq!(ac.gold(), 100);
    assert_eq!(ac.inventory().quantity(ore), 4);
}

#[test]
fn trade_commit_checks_both_revisions_and_preserves_assets_on_adapter_rejection() {
    let a = party(1);
    let b = party(2);
    let ore = item(1);
    let gem = item(2);
    let rules = InventoryRules::new(8, [(ore, 10), (gem, 10)]).unwrap();
    let ac = character(a, 100, &rules, &[(ore, 4)]);
    let bc = character(b, 20, &rules, &[(gem, 2)]);
    let aa = BTreeMap::from([(ore, 4)]);
    let ba = BTreeMap::from([(gem, 2)]);
    let av = || assets(a, 3, &ac, &aa, 1000);
    let bv = || assets(b, 5, &bc, &ba, 1000);
    let mut t = opened(a, b);
    t.replace_offer(&av(), 0, TradeOffer::new(30, [(ore, 3)]).unwrap())
        .unwrap();
    t.replace_offer(&bv(), 1, TradeOffer::new(10, [(gem, 1)]).unwrap())
        .unwrap();
    t.lock(&av(), 2).unwrap();
    t.lock(&bv(), 2).unwrap();
    t.confirm(a, 2).unwrap();
    assert_eq!(
        t.commit(2, av(), bv(), [&rules, &rules], |_, _| panic!(
            "unconfirmed"
        )),
        Err(TradeError::NotConfirmed)
    );
    t.confirm(b, 2).unwrap();
    let stale = assets(b, 6, &bc, &ba, 1000);
    assert_eq!(
        t.commit(2, av(), stale, [&rules, &rules], |_, _| panic!("stale")),
        Err(TradeError::StaleRevision)
    );
    assert_eq!(
        t.commit(2, av(), bv(), [&rules, &rules], |_, _| false),
        Err(TradeError::StaleRevision)
    );
    assert_eq!(t.phase(), TradePhase::Open);
    assert_eq!(ac.gold(), 100);
    assert_eq!(bc.gold(), 20);
    t.commit(2, av(), bv(), [&rules, &rules], |revisions, next| {
        assert_eq!(revisions, [3, 5]);
        assert_eq!((next[0].gold(), next[1].gold()), (80, 40));
        assert_eq!(
            (
                next[0].inventory().quantity(ore),
                next[1].inventory().quantity(ore)
            ),
            (1, 3)
        );
        assert_eq!(
            (
                next[0].inventory().quantity(gem),
                next[1].inventory().quantity(gem)
            ),
            (1, 1)
        );
        true
    })
    .unwrap();
    assert_eq!(t.phase(), TradePhase::Committed);
    assert_eq!(
        t.commit(2, av(), bv(), [&rules, &rules], |_, _| panic!("replay")),
        Err(TradeError::WrongPhase)
    );
}

#[test]
fn trade_capacity_failure_cannot_call_commit_and_cancel_does_not_change_assets() {
    let a = party(1);
    let b = party(2);
    let ore = item(1);
    let gem = item(2);
    let rules = InventoryRules::new(1, [(ore, 1), (gem, 1)]).unwrap();
    let ac = character(a, 10, &rules, &[(ore, 1)]);
    let bc = character(b, 5, &rules, &[(gem, 1)]);
    let aa = BTreeMap::from([(ore, 1)]);
    let ba = BTreeMap::new();
    let av = || assets(a, 1, &ac, &aa, 1000);
    let bv = || assets(b, 1, &bc, &ba, 1000);
    let mut t = opened(a, b);
    t.replace_offer(&av(), 0, TradeOffer::new(0, [(ore, 1)]).unwrap())
        .unwrap();
    t.lock(&av(), 1).unwrap();
    t.lock(&bv(), 1).unwrap();
    t.confirm(a, 1).unwrap();
    t.confirm(b, 1).unwrap();
    assert_eq!(
        t.commit(1, av(), bv(), [&rules, &rules], |_, _| panic!(
            "full inventory"
        )),
        Err(TradeError::Inventory(InventoryError::CapacityExceeded {
            capacity: 1
        }))
    );
    assert_eq!(ac.inventory().quantity(ore), 1);
    assert_eq!(bc.inventory().quantity(gem), 1);
    t.cancel(a).unwrap();
    assert_eq!(t.phase(), TradePhase::Cancelled);
    assert_eq!(t.confirm(b, 1), Err(TradeError::WrongPhase));
}

#[test]
fn trade_wallet_cap_and_owner_mismatch_fail_closed() {
    let a = party(1);
    let b = party(2);
    let rules = InventoryRules::new(1, []).unwrap();
    let ac = character(a, 100, &rules, &[]);
    let bc = character(b, 10, &rules, &[]);
    let none = BTreeMap::new();
    let av = || assets(a, 1, &ac, &none, 100);
    let bv = || assets(b, 1, &bc, &none, 10);
    let mut t = opened(a, b);
    let wrong_owner = assets(a, 1, &bc, &none, 100);
    assert_eq!(
        t.replace_offer(&wrong_owner, 0, TradeOffer::default()),
        Err(TradeError::InvalidOffer)
    );
    t.replace_offer(&av(), 0, TradeOffer::new(1, []).unwrap())
        .unwrap();
    t.lock(&av(), 1).unwrap();
    t.lock(&bv(), 1).unwrap();
    t.confirm(a, 1).unwrap();
    t.confirm(b, 1).unwrap();
    assert_eq!(
        t.commit(1, av(), bv(), [&rules, &rules], |_, _| panic!("wallet cap")),
        Err(TradeError::WalletCap)
    );
    assert_eq!(ac.gold(), 100);
    assert_eq!(bc.gold(), 10);
}
