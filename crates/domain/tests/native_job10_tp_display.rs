use dof100_domain::native_job10_tp_display::{
    Job10TpDisplayError as E, ObservedJob10TpFacts, ObservedJob10TpSkill,
    ObservedSoloDuelTpValue as Receipt, original_job10_tp_cost, project_job10_tp_display,
};

// Independently extracted exact job10 source metadata (0 means the source
// Tp array is empty, not a zero-cost TP row).
const SOURCE_SKILL_COSTS: [(u16, u8); 86] = [
    (34, 1),
    (70, 1),
    (71, 1),
    (72, 1),
    (91, 0),
    (94, 2),
    (131, 0),
    (132, 0),
    (133, 0),
    (134, 0),
    (135, 0),
    (136, 0),
    (137, 0),
    (138, 0),
    (139, 2),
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
    (248, 0),
    (249, 0),
    (250, 0),
    (251, 0),
    (252, 0),
    (253, 0),
    (255, 0),
    (256, 2),
    (257, 0),
    (258, 0),
    (259, 0),
    (260, 0),
    (261, 0),
    (262, 0),
    (265, 0),
    (266, 0),
    (267, 0),
    (268, 0),
    (269, 2),
    (272, 0),
    (273, 0),
    (274, 0),
    (275, 0),
    (276, 0),
    (277, 0),
    (278, 2),
    (279, 2),
    (280, 2),
    (281, 0),
    (282, 0),
    (283, 0),
    (407, 0),
    (408, 0),
    (409, 0),
    (410, 0),
    (411, 0),
    (501, 0),
    (502, 0),
    (503, 0),
    (504, 0),
    (505, 0),
    (506, 0),
    (511, 0),
];

// Actual source job10 initial list. Additional test rows below are synthetic
// numeric observations; they do not assert legitimate learned ranks.
const UNTRAINED: [ObservedJob10TpSkill; 10] = [
    ObservedJob10TpSkill {
        id: 169,
        learned_rank: 1,
    },
    ObservedJob10TpSkill {
        id: 174,
        learned_rank: 1,
    },
    ObservedJob10TpSkill {
        id: 501,
        learned_rank: 1,
    },
    ObservedJob10TpSkill {
        id: 196,
        learned_rank: 1,
    },
    ObservedJob10TpSkill {
        id: 511,
        learned_rank: 1,
    },
    ObservedJob10TpSkill {
        id: 250,
        learned_rank: 1,
    },
    ObservedJob10TpSkill {
        id: 131,
        learned_rank: 1,
    },
    ObservedJob10TpSkill {
        id: 133,
        learned_rank: 1,
    },
    ObservedJob10TpSkill {
        id: 91,
        learned_rank: 1,
    },
    ObservedJob10TpSkill {
        id: 190,
        learned_rank: 1,
    },
];

fn observed(level: u8) -> ObservedJob10TpFacts<'static> {
    ObservedJob10TpFacts {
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
        11
    );
    for skill in 0..=u16::MAX {
        let observed = original_job10_tp_cost(skill);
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
                let display = project_job10_tp_display(facts).unwrap();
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
    // Same numeric ID has different original TP metadata by career.
    assert_eq!(original_job10_tp_cost(139), Ok(Some(2)));
    assert_eq!(
        dof100_domain::native_job9_tp_display::original_job9_tp_cost(139),
        Ok(Some(4))
    );
    let mut rows = UNTRAINED.to_vec();
    for (id, rank) in [(34, 3), (139, 2), (256, 2), (94, 1)] {
        rows.push(ObservedJob10TpSkill {
            id,
            learned_rank: rank,
        });
    }
    let facts = ObservedJob10TpFacts {
        canonical_grow: 0x30,
        learned_skills: Some(&rows),
        ..observed(100)
    };
    let display = project_job10_tp_display(facts).unwrap();
    assert_eq!(display.observed_learned_tp_cost, 13); // 3 + 4 + 4 + 2
    assert_eq!(display.available_tp, 38);
    rows.push(ObservedJob10TpSkill {
        id: 280,
        learned_rank: 255,
    });
    let result = project_job10_tp_display(ObservedJob10TpFacts {
        learned_skills: Some(&rows),
        ..observed(100)
    })
    .unwrap();
    assert_eq!(result.observed_learned_tp_cost, 523);
    assert_eq!(result.available_tp, 0);
}

#[test]
fn unknown_facts_and_invalid_closed_scope_never_become_default_rows() {
    let facts = observed(100);
    assert_eq!(
        project_job10_tp_display(ObservedJob10TpFacts {
            raw_bonus: None,
            ..facts
        }),
        Err(E::UnknownBonus)
    );
    assert_eq!(
        project_job10_tp_display(ObservedJob10TpFacts {
            completed_2674: None,
            ..facts
        }),
        Err(E::UnknownQuestCompletion)
    );
    assert_eq!(
        project_job10_tp_display(ObservedJob10TpFacts {
            solo_duel_tp: None,
            ..facts
        }),
        Err(E::UnknownReceiptValue)
    );
    assert_eq!(
        project_job10_tp_display(ObservedJob10TpFacts {
            learned_skills: None,
            ..facts
        }),
        Err(E::UnknownLearnedSkills)
    );
    assert_eq!(
        project_job10_tp_display(ObservedJob10TpFacts {
            learned_skills: Some(&[]),
            ..facts
        }),
        Err(E::InvalidLearnedList)
    );
    for bonus in [-1, 201, i32::MAX] {
        assert_eq!(
            project_job10_tp_display(ObservedJob10TpFacts {
                raw_bonus: Some(bonus),
                ..facts
            }),
            Err(E::UnsupportedBonus)
        );
    }
    let mut rows = UNTRAINED.to_vec();
    rows.push(UNTRAINED[0]);
    assert_eq!(
        project_job10_tp_display(ObservedJob10TpFacts {
            learned_skills: Some(&rows),
            ..facts
        }),
        Err(E::DuplicateSkill)
    );
    rows.pop();
    rows.push(ObservedJob10TpSkill {
        id: 0,
        learned_rank: 0,
    });
    assert_eq!(
        project_job10_tp_display(ObservedJob10TpFacts {
            learned_skills: Some(&rows),
            ..facts
        }),
        Err(E::UnknownSkill)
    );
    for level in [0, 101, 255] {
        assert_eq!(
            project_job10_tp_display(observed(level)),
            Err(E::InvalidLevel)
        );
    }
    for raw in 1..=255 {
        for level in [1, 49, 50, 74, 75, 99, 100] {
            let result = project_job10_tp_display(ObservedJob10TpFacts {
                canonical_grow: raw,
                ..observed(level)
            });
            let accepted = matches!(
                (raw, level),
                (0x10, 50..=100) | (0x20, 75..=100) | (0x30, 100)
            );
            if accepted {
                assert_eq!(result, project_job10_tp_display(observed(level)));
            } else {
                assert_eq!(result, Err(E::UnsupportedCanonicalGrow));
            }
        }
    }
}
