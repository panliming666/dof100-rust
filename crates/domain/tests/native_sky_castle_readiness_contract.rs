use dof100_domain::native_sky_castle_readiness::{
    AREA_COMPLETION, GATE_AREA, GATE_TOWN, MAX_DIFFICULTY, MIN_LEVEL,
    NORMAL_PASS_COMPLETION, STORY_QUESTS, SkyCastleDenial, SkyCastleFacts, SkyCastleKind, kind,
    readiness,
};

// Fixed original GameServer.SkyCastle.cs. Inputs below are only pure rule
// observations for rejection; no session, eligibility source, entry or award.
fn at_gate() -> SkyCastleFacts<'static> {
    SkyCastleFacts {
        current_owner: true,
        town: 40,
        area: 7,
        level: 17,
        difficulty: 1,
        effective_completed: &[],
        effective_active: &[],
        requirements_met: &[],
    }
}

#[test]
fn fixed_original_distinguishes_the_two_routes_and_shared_bounds() {
    assert_eq!(
        (GATE_TOWN, GATE_AREA, MIN_LEVEL, MAX_DIFFICULTY),
        (40, 7, 17, 1)
    );
    assert_eq!(
        (AREA_COMPLETION, NORMAL_PASS_COMPLETION, STORY_QUESTS),
        (3161, 3167, [3163, 3164])
    );
    assert_eq!(kind(10), Some(SkyCastleKind::NormalPass));
    assert_eq!(kind(11), Some(SkyCastleKind::StoryQuest));
    for other in [0, 9, 12, u32::MAX] {
        assert_eq!(kind(other), None);
        assert_eq!(
            readiness(other, &at_gate()),
            Err(SkyCastleDenial::UnsupportedRoute)
        );
    }
}

#[test]
fn original_shared_denial_precedence_is_preserved() {
    for route in [10, 11] {
        let mut facts = SkyCastleFacts {
            current_owner: false,
            town: 39,
            area: 6,
            level: 16,
            difficulty: 2,
            ..at_gate()
        };
        assert_eq!(readiness(route, &facts), Err(SkyCastleDenial::Character));
        facts.current_owner = true;
        assert_eq!(readiness(route, &facts), Err(SkyCastleDenial::Gate));
        facts.town = 40;
        assert_eq!(readiness(route, &facts), Err(SkyCastleDenial::Gate));
        facts.area = 7;
        facts.town = 39;
        assert_eq!(readiness(route, &facts), Err(SkyCastleDenial::Gate));
        facts.town = 40;
        assert_eq!(readiness(route, &facts), Err(SkyCastleDenial::Level));
        facts.level = 17;
        assert_eq!(readiness(route, &facts), Err(SkyCastleDenial::Difficulty));
        facts.difficulty = 1;
        assert_eq!(readiness(route, &facts), Err(SkyCastleDenial::AreaQuest));

        // A currently active area quest or normal pass alone does not
        // substitute for the original effective area completion.
        facts.effective_completed = &[3167];
        facts.effective_active = &[3161];
        assert_eq!(readiness(route, &facts), Err(SkyCastleDenial::AreaQuest));
    }
}

#[test]
fn normal_route_does_not_accept_story_readiness_instead_of_its_pass() {
    let facts = SkyCastleFacts {
        effective_completed: &[3161],
        effective_active: &[3163, 3164, 3167],
        requirements_met: &[3163, 3164, 3167],
        ..at_gate()
    };
    assert_eq!(readiness(10, &facts), Err(SkyCastleDenial::Pass));
}

#[test]
fn story_route_requires_one_same_effective_active_and_requirements_pair() {
    for (active, requirements) in [
        (&[][..], &[3163, 3164][..]),
        (&[3163][..], &[][..]),
        (&[3164][..], &[][..]),
        (&[3163][..], &[3164][..]),
        (&[3164][..], &[3163][..]),
        (&[3162, 3167][..], &[3162, 3167][..]),
    ] {
        let facts = SkyCastleFacts {
            // A normal pass is not an active unfinished story.
            effective_completed: &[3161, 3167],
            effective_active: active,
            requirements_met: requirements,
            ..at_gate()
        };
        assert_eq!(readiness(11, &facts), Err(SkyCastleDenial::ActiveQuest));
    }
}
