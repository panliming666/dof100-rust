use dof100_domain::{
    AccountId, CharacterId,
    native_fresh_role::plan_native_fresh_role,
    native_level_progression::OriginalLevelXp,
    native_skill179::{
        NativeSkill179State, Skill179Direction as Direction, Skill179Error as E, Skill179Request,
        Skill179Scene as Scene, Skill179Scope,
    },
};

fn scope(revision: u64) -> Skill179Scope {
    Skill179Scope {
        owner: AccountId::new(1).unwrap(),
        character: CharacterId::new(2).unwrap(),
        revision,
    }
}
fn state(job: u8, branch: u8, revision: u64) -> NativeSkill179State {
    let p = plan_native_fresh_role(job, branch, 0).unwrap();
    NativeSkill179State::from_fresh(
        scope(revision),
        &p,
        OriginalLevelXp::restore(2, 1000).unwrap(),
    )
    .unwrap()
}
fn request(state: &NativeSkill179State, direction: Direction, count: u8) -> Skill179Request {
    let old = state.skills().iter().find(|r| r.id == 179);
    Skill179Request {
        scope: state.scope(),
        skill: 179,
        scene: Scene::Town,
        direction,
        count,
        expected_rank: old.map_or(0, |r| r.rank),
        expected_slot: old.map(|r| r.slot),
    }
}

#[test]
fn all_77_original_careers_spend_and_refund_exactly_30_sp_without_changing_other_grants() {
    let counts = [6, 5, 6, 6, 5, 5, 5, 5, 6, 1, 1, 6, 5, 5, 5, 5];
    let mut careers = 0;
    let mut free7 = 0;
    let mut free0 = 0;
    let mut original_rows = 0;
    for (job, count) in counts.into_iter().enumerate() {
        for branch in 0..count {
            let mut s = state(job as u8, branch, 0);
            careers += 1;
            let initial = s.skills().to_vec();
            original_rows += initial.len();
            let floor = s.floor();
            if matches!(job, 9 | 10) {
                assert_eq!(floor, 0);
                free0 += 1;
            } else {
                assert_eq!(floor, 7);
                free7 += 1;
            }
            let expected_slot = initial
                .iter()
                .find(|r| r.id == 179)
                .map(|r| r.slot)
                .unwrap_or_else(|| {
                    (102..=254)
                        .find(|slot| !initial.iter().any(|r| r.slot == *slot))
                        .unwrap()
                });
            for count in 1..=3 {
                let r = request(&s, Direction::Learn, 1);
                let receipt = s.apply(r).unwrap();
                assert_eq!(receipt.new_skill.unwrap().rank, floor + count);
                assert_eq!(receipt.new_skill.unwrap().slot, expected_slot);
                assert_eq!(s.paid_sp(), u16::from(count) * 10);
                assert_eq!(s.available_sp(), 30 - u16::from(count) * 10);
                assert_eq!(s.apply(r), Err(E::Stale));
            }
            let before = s.clone();
            let expected_error = if floor == 7 {
                E::InvalidRank
            } else {
                E::InsufficientSp
            };
            assert_eq!(
                s.apply(request(&s, Direction::Learn, 1)),
                Err(expected_error)
            );
            assert_eq!(s, before);
            let refund = s.apply(request(&s, Direction::Refund, 3)).unwrap();
            assert_eq!(refund.paid_sp_before, 30);
            assert_eq!(refund.paid_sp_after, 0);
            assert_eq!(refund.available_sp_after, 30);
            if floor == 0 {
                assert!(refund.new_skill.is_none());
            } else {
                assert_eq!(refund.new_skill.unwrap().rank, 7);
                assert_eq!(refund.new_skill.unwrap().slot, expected_slot);
            }
            assert_eq!(s.skills(), initial);
            assert_eq!(s.scope().revision, 4);
            assert_eq!(
                s.apply(request(&s, Direction::Refund, 1)),
                Err(E::InvalidRank)
            );
        }
    }
    assert_eq!((careers, free7, free0, original_rows), (77, 75, 2, 970));
}

#[test]
fn same_role_current_rank_and_passive_slot_are_required() {
    let mut s = state(10, 0, 8);
    let original = s.clone();
    let mut r = request(&s, Direction::Learn, 1);
    r.scope.owner = AccountId::new(3).unwrap();
    assert_eq!(s.apply(r), Err(E::WrongRole));
    r = request(&s, Direction::Learn, 1);
    r.scope.character = CharacterId::new(4).unwrap();
    assert_eq!(s.apply(r), Err(E::WrongRole));
    r = request(&s, Direction::Learn, 1);
    r.scene = Scene::Other;
    assert_eq!(s.apply(r), Err(E::WrongScene));
    r = request(&s, Direction::Learn, 1);
    r.skill = 174;
    assert_eq!(s.apply(r), Err(E::UnknownSkill));
    r = request(&s, Direction::Learn, 0);
    assert_eq!(s.apply(r), Err(E::ZeroCount));
    r = request(&s, Direction::Learn, 1);
    r.expected_rank = 1;
    assert_eq!(s.apply(r), Err(E::RankChanged));
    r = request(&s, Direction::Learn, 1);
    r.expected_slot = Some(102);
    assert_eq!(s.apply(r), Err(E::RankChanged));
    assert_eq!(s, original);
    let old = request(&s, Direction::Learn, 1);
    let first = s.apply(old).unwrap();
    assert_eq!(s.apply(old), Err(E::Stale));
    s.apply(request(&s, Direction::Refund, 1)).unwrap();
    let again = s.apply(request(&s, Direction::Learn, 1)).unwrap();
    assert_eq!(first.new_skill, again.new_skill);
}

#[test]
fn invalid_level_rank_and_revision_overflow_have_no_transition() {
    let p = plan_native_fresh_role(0, 0, 0).unwrap();
    for progression in [
        OriginalLevelXp::level_one(),
        OriginalLevelXp::restore(2, 1001).unwrap(),
        OriginalLevelXp::restore(3, 2035).unwrap(),
    ] {
        assert_eq!(
            NativeSkill179State::from_fresh(scope(0), &p, progression),
            Err(E::UnsupportedProgression)
        );
    }
    let mut s = state(0, 0, 0);
    let before = s.clone();
    assert_eq!(
        s.apply(request(&s, Direction::Learn, 255)),
        Err(E::InvalidRank)
    );
    assert_eq!(
        s.apply(request(&s, Direction::Refund, 255)),
        Err(E::InvalidRank)
    );
    assert_eq!(s, before);
    let mut s = state(0, 0, u64::MAX);
    let before = s.clone();
    assert_eq!(
        s.apply(request(&s, Direction::Learn, 1)),
        Err(E::RevisionOverflow)
    );
    assert_eq!(s, before);
}
