use dof100_domain::{
    AccountId, CharacterId,
    native_birth_item_ledger::{BirthEquipmentPosition as Position, NativeBirthItemLedger},
    native_fresh_role::plan_native_fresh_role,
    native_starter_move::{
        NativeStarterMoveState, StarterMoveError as E, StarterMoveRequest, StarterMoveScope,
        StarterMoveTarget as Target,
    },
};

fn state(job: u8, branch: u8) -> NativeStarterMoveState {
    let profile = plan_native_fresh_role(job, branch, 0).unwrap();
    let ledger = NativeBirthItemLedger::from_starter(profile.starter_equipment()).unwrap();
    NativeStarterMoveState::from_birth(
        StarterMoveScope {
            owner: AccountId::new(5).unwrap(),
            character: CharacterId::new(7).unwrap(),
            revision: 0,
        },
        &profile,
        &ledger,
    )
    .unwrap()
}

fn request(s: &NativeStarterMoveState, index: usize, target: Target) -> StarterMoveRequest {
    let row = s.instances()[index];
    StarterMoveRequest {
        scope: s.scope(),
        local_id: row.local_id,
        item: row.item,
        source: row.position,
        target,
    }
}

#[test]
fn every_original_career_roundtrips_all_six_instances_without_recreating() {
    let mut tested = 0;
    for job in 0..16 {
        for branch in 0..=5 {
            let Ok(profile) = plan_native_fresh_role(job, branch, 0) else {
                continue;
            };
            if profile.career().branch() != branch {
                continue;
            }
            tested += 1;
            let mut s = state(job, branch);
            let initial = *s.instances();
            for index in 0..6 {
                let r = request(&s, index, Target::AutoBag);
                let receipt = s.apply(r).unwrap();
                assert_eq!(receipt.to, Position::Bag(9 + index as u16));
                assert_eq!(receipt.before.revision + 1, receipt.after.revision);
                assert_eq!(s.apply(r), Err(E::Stale));
            }
            for (index, expected) in initial.iter().enumerate() {
                let Position::Worn(slot) = expected.position else {
                    panic!("missing original worn slot");
                };
                let target = if index % 2 == 0 {
                    Target::AutoWear
                } else {
                    Target::EmptyActor(slot.actor_slot())
                };
                let receipt = s.apply(request(&s, index, target)).unwrap();
                assert_eq!(receipt.to, expected.position);
            }
            assert_eq!(*s.instances(), initial);
            assert_eq!(s.scope().revision, 12);
            assert_eq!(s.next_instance().get(), 7);
        }
    }
    assert_eq!(tested, 77);
}

#[test]
fn original_explicit_quick_slot_and_actor_semantics_are_fail_closed() {
    let mut s = state(11, 4);
    assert_eq!(
        s.apply(request(&s, 0, Target::EmptyBag(2))),
        Err(E::IllegalBagSlot)
    );
    assert_eq!(
        s.apply(request(&s, 0, Target::EmptyBag(41))),
        Err(E::IllegalBagSlot)
    );
    s.apply(request(&s, 0, Target::EmptyBag(3))).unwrap();
    let old = s.clone();
    assert_eq!(
        s.apply(request(&s, 1, Target::EmptyBag(3))),
        Err(E::OccupiedDestination)
    );
    assert_eq!(
        s.apply(request(&s, 0, Target::EmptyActor(15))),
        Err(E::WrongActorSlot)
    );
    assert_eq!(s, old);
    let receipt = s.apply(request(&s, 0, Target::EmptyActor(12))).unwrap();
    assert_eq!(
        receipt.to,
        Position::Worn(dof100_domain::native_starter_equipment::StarterWearSlot::Weapon)
    );
}

#[test]
fn role_revision_and_actual_instance_identity_are_required() {
    let mut s = state(0, 0);
    let original = s.clone();
    let mut r = request(&s, 0, Target::AutoBag);
    r.scope.owner = AccountId::new(99).unwrap();
    assert_eq!(s.apply(r), Err(E::WrongRole));
    r = request(&s, 0, Target::AutoBag);
    r.scope.character = CharacterId::new(99).unwrap();
    assert_eq!(s.apply(r), Err(E::WrongRole));
    r = request(&s, 0, Target::AutoBag);
    r.local_id = s.instances()[1].local_id;
    assert_eq!(s.apply(r), Err(E::IdentityChanged));
    r = request(&s, 0, Target::AutoBag);
    r.source = Position::Bag(9);
    assert_eq!(s.apply(r), Err(E::IdentityChanged));
    assert_eq!(s, original);
}
