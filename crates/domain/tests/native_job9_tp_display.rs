use dof100_domain::native_job9_tp_display::{
    Job9TpDisplayError as E, ObservedJob9TpFacts, ObservedJob9TpSkill,
    ObservedSoloDuelTpValue as Receipt, original_job9_tp_cost, project_job9_tp_display,
};

// Independently extracted exact job9 source metadata (0 means the source
// Tp array is empty, not a zero-cost TP row).
const SOURCE_SKILL_COSTS: [(u16, u8); 119] = [
    (2, 0),
    (4, 0),
    (5, 0),
    (8, 0),
    (9, 0),
    (12, 0),
    (13, 0),
    (14, 0),
    (15, 0),
    (20, 0),
    (24, 0),
    (31, 0),
    (33, 0),
    (44, 0),
    (46, 0),
    (50, 0),
    (57, 0),
    (58, 0),
    (60, 0),
    (64, 0),
    (65, 0),
    (68, 0),
    (72, 0),
    (73, 0),
    (74, 0),
    (77, 0),
    (79, 0),
    (81, 0),
    (82, 0),
    (103, 0),
    (107, 0),
    (108, 0),
    (111, 0),
    (112, 0),
    (115, 2),
    (117, 0),
    (118, 0),
    (119, 0),
    (120, 0),
    (121, 0),
    (122, 0),
    (123, 0),
    (139, 4),
    (140, 1),
    (141, 1),
    (142, 1),
    (152, 2),
    (154, 2),
    (155, 1),
    (157, 1),
    (158, 2),
    (159, 1),
    (161, 1),
    (165, 2),
    (166, 2),
    (167, 2),
    (168, 2),
    (169, 0),
    (170, 0),
    (171, 0),
    (172, 0),
    (173, 0),
    (174, 0),
    (175, 0),
    (176, 0),
    (178, 0),
    (179, 0),
    (180, 0),
    (181, 0),
    (182, 0),
    (183, 0),
    (184, 0),
    (185, 0),
    (186, 0),
    (187, 0),
    (190, 0),
    (191, 0),
    (192, 0),
    (193, 0),
    (194, 0),
    (195, 0),
    (196, 0),
    (197, 0),
    (200, 0),
    (201, 0),
    (211, 2),
    (214, 2),
    (215, 1),
    (217, 2),
    (219, 2),
    (225, 2),
    (226, 2),
    (228, 3),
    (229, 2),
    (250, 0),
    (251, 0),
    (252, 0),
    (253, 0),
    (255, 0),
    (256, 0),
    (257, 0),
    (258, 2),
    (262, 0),
    (263, 0),
    (264, 2),
    (265, 2),
    (266, 0),
    (267, 0),
    (268, 0),
    (269, 0),
    (270, 0),
    (271, 0),
    (501, 0),
    (502, 0),
    (503, 0),
    (504, 0),
    (505, 0),
    (506, 0),
    (511, 0),
];

// Actual source job9 initial list. Additional test rows below are synthetic
// numeric observations; they do not assert legitimate learned ranks.
const UNTRAINED: [ObservedJob9TpSkill; 22] = [
    ObservedJob9TpSkill {
        id: 118,
        learned_rank: 1,
    },
    ObservedJob9TpSkill {
        id: 119,
        learned_rank: 1,
    },
    ObservedJob9TpSkill {
        id: 120,
        learned_rank: 1,
    },
    ObservedJob9TpSkill {
        id: 121,
        learned_rank: 1,
    },
    ObservedJob9TpSkill {
        id: 122,
        learned_rank: 1,
    },
    ObservedJob9TpSkill {
        id: 123,
        learned_rank: 1,
    },
    ObservedJob9TpSkill {
        id: 169,
        learned_rank: 1,
    },
    ObservedJob9TpSkill {
        id: 46,
        learned_rank: 1,
    },
    ObservedJob9TpSkill {
        id: 5,
        learned_rank: 1,
    },
    ObservedJob9TpSkill {
        id: 8,
        learned_rank: 1,
    },
    ObservedJob9TpSkill {
        id: 108,
        learned_rank: 1,
    },
    ObservedJob9TpSkill {
        id: 172,
        learned_rank: 1,
    },
    ObservedJob9TpSkill {
        id: 173,
        learned_rank: 1,
    },
    ObservedJob9TpSkill {
        id: 187,
        learned_rank: 1,
    },
    ObservedJob9TpSkill {
        id: 196,
        learned_rank: 1,
    },
    ObservedJob9TpSkill {
        id: 170,
        learned_rank: 1,
    },
    ObservedJob9TpSkill {
        id: 33,
        learned_rank: 1,
    },
    ObservedJob9TpSkill {
        id: 174,
        learned_rank: 1,
    },
    ObservedJob9TpSkill {
        id: 197,
        learned_rank: 1,
    },
    ObservedJob9TpSkill {
        id: 511,
        learned_rank: 1,
    },
    ObservedJob9TpSkill {
        id: 501,
        learned_rank: 1,
    },
    ObservedJob9TpSkill {
        id: 190,
        learned_rank: 1,
    },
];

fn observed(level: u8) -> ObservedJob9TpFacts<'static> {
    ObservedJob9TpFacts {
        canonical_grow: 0,
        level,
        raw_bonus: Some(0),
        completed_2674: Some(false),
        solo_duel_tp: Some(Receipt::Absent),
        learned_skills: Some(&UNTRAINED),
    }
}

#[test]
fn original_classification_is_exact_for_every_known_and_unknown_skill_id() {
    assert_eq!(
        SOURCE_SKILL_COSTS.iter().filter(|(_, c)| *c > 0).count(),
        28
    );
    for skill in 0..=u16::MAX {
        let observed = original_job9_tp_cost(skill);
        let expected = SOURCE_SKILL_COSTS
            .binary_search_by_key(&skill, |(id, _)| *id)
            .ok()
            .map(|index| SOURCE_SKILL_COSTS[index].1);
        assert_eq!(
            observed,
            match expected {
                Some(0) => Ok(None),
                Some(cost) => Ok(Some(cost)),
                None => Err(E::UnknownSkill),
            }
        );
    }
}

#[test]
fn original_natural_tp_and_dual_quest_evidence_are_independent() {
    for level in 1..=100 {
        let mut facts = observed(level);
        facts.raw_bonus = Some(200);
        for completed in [false, true] {
            facts.completed_2674 = Some(completed);
            for receipt in [Receipt::Absent, Receipt::Recorded(1), Receipt::Recorded(2)] {
                facts.solo_duel_tp = Some(receipt);
                let display = project_job9_tp_display(facts).unwrap();
                let natural = level.saturating_sub(49);
                assert_eq!(display.natural_tp, natural);
                assert_eq!(display.observed_learned_tp_cost, 0);
                let quest = u8::from(completed && receipt == Receipt::Recorded(2)) * 2;
                if level < 50 {
                    assert_eq!(
                        (
                            display.available_tp,
                            display.counted_panel_bonus,
                            display.counted_quest_bonus
                        ),
                        (0, 0, 0)
                    );
                } else {
                    assert_eq!(display.counted_panel_bonus, 200);
                    assert_eq!(display.counted_quest_bonus, quest);
                    assert_eq!(
                        display.available_tp,
                        u16::from(natural) + 200 + u16::from(quest)
                    );
                }
            }
        }
    }
}

#[test]
fn source_per_rank_costs_repeat_and_can_only_reduce_the_displayed_value() {
    let mut rows = UNTRAINED.to_vec();
    for (id, rank) in [(140, 3), (115, 2), (228, 2), (139, 1)] {
        rows.push(ObservedJob9TpSkill {
            id,
            learned_rank: rank,
        });
    }
    let facts = ObservedJob9TpFacts {
        canonical_grow: 0x30,
        learned_skills: Some(&rows),
        ..observed(100)
    };
    let display = project_job9_tp_display(facts).unwrap();
    assert_eq!(display.observed_learned_tp_cost, 17); // 3 + 4 + 6 + 4
    assert_eq!(display.available_tp, 34);
    rows.push(ObservedJob9TpSkill {
        id: 265,
        learned_rank: 255,
    });
    let result = project_job9_tp_display(ObservedJob9TpFacts {
        learned_skills: Some(&rows),
        ..observed(100)
    })
    .unwrap();
    assert_eq!(result.observed_learned_tp_cost, 527);
    assert_eq!(result.available_tp, 0);
}

#[test]
fn unknown_facts_and_invalid_closed_scope_never_become_default_rows() {
    let facts = observed(100);
    assert_eq!(
        project_job9_tp_display(ObservedJob9TpFacts {
            raw_bonus: None,
            ..facts
        }),
        Err(E::UnknownBonus)
    );
    assert_eq!(
        project_job9_tp_display(ObservedJob9TpFacts {
            completed_2674: None,
            ..facts
        }),
        Err(E::UnknownQuestCompletion)
    );
    assert_eq!(
        project_job9_tp_display(ObservedJob9TpFacts {
            solo_duel_tp: None,
            ..facts
        }),
        Err(E::UnknownReceiptValue)
    );
    assert_eq!(
        project_job9_tp_display(ObservedJob9TpFacts {
            learned_skills: None,
            ..facts
        }),
        Err(E::UnknownLearnedSkills)
    );
    assert_eq!(
        project_job9_tp_display(ObservedJob9TpFacts {
            learned_skills: Some(&[]),
            ..facts
        }),
        Err(E::InvalidLearnedList)
    );
    for bonus in [-1, 201, i32::MAX] {
        assert_eq!(
            project_job9_tp_display(ObservedJob9TpFacts {
                raw_bonus: Some(bonus),
                ..facts
            }),
            Err(E::UnsupportedBonus)
        );
    }
    let mut rows = UNTRAINED.to_vec();
    rows.push(UNTRAINED[0]);
    assert_eq!(
        project_job9_tp_display(ObservedJob9TpFacts {
            learned_skills: Some(&rows),
            ..facts
        }),
        Err(E::DuplicateSkill)
    );
    rows.pop();
    rows.push(ObservedJob9TpSkill {
        id: 0,
        learned_rank: 0,
    });
    assert_eq!(
        project_job9_tp_display(ObservedJob9TpFacts {
            learned_skills: Some(&rows),
            ..facts
        }),
        Err(E::UnknownSkill)
    );
    for level in [0, 101, 255] {
        assert_eq!(
            project_job9_tp_display(observed(level)),
            Err(E::InvalidLevel)
        );
    }
    for raw in 1..=255 {
        for level in [1, 49, 50, 74, 75, 99, 100] {
            let result = project_job9_tp_display(ObservedJob9TpFacts {
                canonical_grow: raw,
                ..observed(level)
            });
            let accepted = matches!(
                (raw, level),
                (0x10, 50..=100) | (0x20, 75..=100) | (0x30, 100)
            );
            if accepted {
                assert_eq!(result, project_job9_tp_display(observed(level)));
            } else {
                assert_eq!(result, Err(E::UnsupportedCanonicalGrow));
            }
        }
    }
}
