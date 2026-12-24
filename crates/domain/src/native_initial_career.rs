//! Original level-one career and initial skills. No training, SP or character creation.
type Grant = (u16, u8, bool);

// Only rows eligible at level 1, in their original order. The flag is the
// original skill definition's Active value; rank zero cancels a common grant.
const GRANTS: [&[&[Grant]]; 16] = [
    &[
        &[
            (179, 7, false),
            (174, 1, false),
            (169, 1, true),
            (46, 1, true),
            (190, 1, true),
            (5, 1, true),
            (511, 1, false),
        ],
        &[
            (94, 1, false),
            (197, 1, false),
            (501, 1, false),
            (37, 1, false),
            (33, 1, false),
            (27, 1, false),
            (67, 1, true),
            (12, 1, false),
            (13, 1, false),
            (15, 1, false),
            (14, 1, false),
            (4, 1, false),
        ],
        &[
            (35, 1, false),
            (29, 1, false),
            (25, 1, true),
            (65, 1, true),
            (93, 1, false),
            (197, 1, false),
            (501, 1, false),
            (18, 1, true),
            (77, 1, true),
        ],
        &[
            (56, 1, false),
            (65, 1, true),
            (76, 1, true),
            (197, 1, false),
            (501, 1, false),
            (63, 1, false),
        ],
        &[
            (169, 1, true),
            (174, 1, false),
            (501, 1, false),
            (197, 1, false),
            (61, 1, false),
            (511, 1, false),
            (5, 1, true),
            (46, 1, true),
            (47, 1, true),
            (55, 1, false),
        ],
        &[
            (501, 1, false),
            (197, 1, false),
            (305, 1, false),
            (281, 1, false),
        ],
    ],
    &[
        &[
            (179, 7, false),
            (174, 1, false),
            (169, 1, true),
            (5, 1, true),
            (190, 1, true),
            (46, 1, true),
            (511, 1, false),
        ],
        &[
            (35, 1, false),
            (29, 1, false),
            (97, 1, false),
            (12, 1, true),
            (197, 1, false),
            (501, 1, false),
            (109, 1, true),
        ],
        &[
            (34, 1, false),
            (56, 1, false),
            (197, 1, false),
            (501, 1, false),
            (37, 1, true),
        ],
        &[
            (73, 1, false),
            (32, 1, false),
            (13, 1, true),
            (17, 1, true),
            (9, 1, true),
            (197, 1, false),
            (501, 1, false),
            (33, 1, false),
            (38, 1, true),
        ],
        &[
            (22, 1, false),
            (55, 1, false),
            (57, 1, false),
            (17, 1, true),
            (9, 1, true),
            (197, 1, false),
            (501, 1, false),
        ],
    ],
    &[
        &[
            (179, 7, false),
            (174, 1, false),
            (169, 1, true),
            (47, 1, true),
            (4, 1, true),
            (190, 1, true),
            (511, 1, false),
        ],
        &[
            (18, 1, false),
            (55, 1, false),
            (197, 1, false),
            (501, 1, false),
            (5, 1, true),
        ],
        &[
            (44, 1, false),
            (12, 1, true),
            (27, 1, true),
            (92, 1, false),
            (197, 1, false),
            (501, 1, false),
        ],
        &[
            (46, 1, true),
            (27, 1, true),
            (91, 1, false),
            (197, 1, false),
            (501, 1, false),
            (50, 1, true),
        ],
        &[
            (61, 1, false),
            (112, 1, false),
            (197, 1, false),
            (501, 1, false),
            (259, 1, false),
            (261, 1, true),
            (2, 1, true),
        ],
        &[
            (501, 1, false),
            (197, 1, false),
            (357, 1, false),
            (356, 1, false),
            (342, 1, true),
        ],
    ],
    &[
        &[
            (179, 7, false),
            (174, 1, false),
            (169, 1, true),
            (12, 1, true),
            (190, 1, true),
            (11, 1, true),
            (511, 1, false),
        ],
        &[
            (19, 1, false),
            (18, 1, true),
            (25, 1, true),
            (37, 1, true),
            (107, 1, false),
            (197, 1, false),
            (501, 1, false),
            (15, 1, true),
        ],
        &[
            (48, 1, false),
            (25, 1, true),
            (108, 1, false),
            (197, 1, false),
            (501, 1, false),
        ],
        &[
            (501, 1, false),
            (197, 1, false),
            (67, 1, false),
            (130, 1, false),
            (37, 1, true),
            (60, 1, false),
            (65, 1, true),
            (1, 1, false),
            (320, 1, false),
            (39, 1, true),
        ],
        &[
            (91, 1, false),
            (102, 1, false),
            (18, 1, true),
            (25, 1, true),
            (37, 1, true),
            (43, 1, true),
            (93, 1, false),
            (197, 1, false),
            (501, 1, false),
        ],
        &[
            (364, 1, false),
            (368, 1, false),
            (369, 1, false),
            (197, 1, false),
            (501, 1, false),
            (370, 1, true),
        ],
    ],
    &[
        &[
            (179, 7, false),
            (174, 1, false),
            (169, 1, true),
            (1, 1, true),
            (190, 1, true),
            (8, 1, true),
            (511, 1, false),
        ],
        &[
            (169, 1, true),
            (174, 1, false),
            (501, 1, false),
            (197, 1, false),
            (34, 1, false),
            (511, 1, false),
            (8, 1, true),
            (1, 1, true),
            (54, 1, false),
            (43, 1, true),
        ],
        &[
            (13, 1, true),
            (91, 1, false),
            (197, 1, false),
            (501, 1, false),
            (2, 1, true),
            (3, 1, true),
        ],
        &[
            (68, 1, false),
            (92, 1, false),
            (96, 1, false),
            (67, 1, false),
            (61, 1, true),
            (11, 1, true),
            (64, 1, true),
            (197, 1, false),
            (501, 1, false),
            (38, 1, true),
            (66, 1, false),
        ],
        &[
            (126, 1, false),
            (123, 1, false),
            (114, 1, false),
            (197, 1, false),
            (252, 1, true),
            (501, 1, false),
            (10, 1, true),
        ],
    ],
    &[
        &[
            (179, 7, false),
            (174, 1, false),
            (169, 1, true),
            (4, 1, true),
            (190, 1, true),
            (47, 1, true),
            (511, 1, false),
        ],
        &[
            (18, 1, false),
            (55, 1, false),
            (197, 1, false),
            (100, 1, false),
            (501, 1, false),
        ],
        &[
            (44, 1, false),
            (12, 1, true),
            (27, 1, true),
            (92, 1, false),
            (197, 1, false),
            (501, 1, false),
        ],
        &[
            (46, 1, true),
            (27, 1, true),
            (91, 1, false),
            (197, 1, false),
            (501, 1, false),
            (50, 1, true),
        ],
        &[
            (61, 1, false),
            (31, 1, false),
            (197, 1, false),
            (16, 1, false),
            (33, 1, true),
            (501, 1, false),
            (261, 1, true),
            (2, 1, true),
        ],
    ],
    &[
        &[
            (179, 7, false),
            (174, 1, false),
            (169, 1, true),
            (1, 1, true),
            (190, 1, true),
            (24, 1, true),
            (511, 1, false),
        ],
        &[
            (61, 1, false),
            (79, 1, false),
            (9, 1, true),
            (197, 1, false),
            (501, 1, false),
        ],
        &[
            (62, 1, false),
            (51, 1, true),
            (3, 1, true),
            (23, 1, true),
            (5, 1, true),
            (26, 1, true),
            (197, 1, false),
            (501, 1, false),
            (261, 1, false),
        ],
        &[
            (63, 1, false),
            (5, 1, true),
            (83, 1, false),
            (197, 1, false),
            (501, 1, false),
        ],
        &[
            (64, 1, false),
            (103, 1, false),
            (197, 1, false),
            (501, 1, false),
        ],
    ],
    &[
        &[
            (179, 7, false),
            (174, 1, false),
            (169, 1, true),
            (5, 1, true),
            (190, 1, true),
            (46, 1, true),
            (511, 1, false),
        ],
        &[
            (35, 1, false),
            (29, 1, false),
            (97, 1, false),
            (12, 1, true),
            (197, 1, false),
            (501, 1, false),
            (11, 1, true),
        ],
        &[
            (34, 1, false),
            (56, 1, false),
            (17, 1, true),
            (6, 1, true),
            (9, 1, true),
            (197, 1, false),
            (501, 1, false),
            (37, 1, true),
        ],
        &[
            (73, 1, false),
            (32, 1, false),
            (13, 1, true),
            (17, 1, true),
            (9, 1, true),
            (197, 1, false),
            (501, 1, false),
            (33, 1, false),
            (38, 1, true),
        ],
        &[
            (22, 1, false),
            (55, 1, false),
            (57, 1, false),
            (17, 1, true),
            (9, 1, true),
            (197, 1, false),
            (501, 1, false),
            (64, 1, false),
        ],
    ],
    &[
        &[
            (179, 7, false),
            (33, 1, false),
            (174, 1, false),
            (65, 1, false),
            (169, 1, true),
            (1, 1, true),
            (190, 1, true),
            (26, 1, true),
            (511, 1, false),
        ],
        &[
            (5, 1, true),
            (34, 1, false),
            (17, 1, true),
            (26, 1, true),
            (36, 1, false),
            (197, 1, false),
            (501, 1, false),
        ],
        &[
            (35, 1, true),
            (17, 1, true),
            (26, 1, true),
            (37, 1, false),
            (197, 1, false),
            (501, 1, false),
            (8, 1, true),
        ],
        &[
            (112, 1, false),
            (113, 1, false),
            (114, 1, false),
            (197, 1, false),
            (111, 1, true),
            (501, 1, false),
            (115, 1, true),
        ],
        &[
            (71, 1, false),
            (72, 1, true),
            (131, 1, false),
            (197, 1, false),
            (501, 1, false),
        ],
        &[
            (88, 1, false),
            (90, 1, false),
            (17, 1, true),
            (26, 1, true),
            (91, 1, false),
            (89, 1, true),
            (132, 1, false),
            (197, 1, false),
            (501, 1, false),
            (86, 1, true),
        ],
    ],
    &[&[
        (118, 1, true),
        (119, 1, true),
        (120, 1, true),
        (121, 1, true),
        (122, 1, true),
        (123, 1, true),
        (169, 1, true),
        (46, 1, true),
        (5, 1, true),
        (8, 1, true),
        (108, 1, true),
        (172, 1, false),
        (173, 1, false),
        (187, 1, false),
        (196, 1, false),
        (170, 1, false),
        (33, 1, false),
        (174, 1, false),
        (197, 1, false),
        (511, 1, false),
        (501, 1, false),
        (190, 1, true),
    ]],
    &[&[
        (169, 1, true),
        (174, 1, false),
        (501, 1, false),
        (196, 1, false),
        (511, 1, false),
        (250, 1, true),
        (131, 1, false),
        (133, 1, false),
        (91, 1, false),
        (190, 1, true),
    ]],
    &[
        &[
            (179, 7, false),
            (96, 1, false),
            (174, 1, false),
            (169, 1, true),
            (8, 1, true),
            (190, 1, true),
            (1, 1, true),
            (511, 1, false),
        ],
        &[
            (16, 1, false),
            (21, 1, true),
            (22, 1, false),
            (197, 1, false),
            (501, 1, false),
            (99, 1, true),
        ],
        &[
            (62, 1, false),
            (1, 1, true),
            (24, 1, false),
            (197, 1, false),
            (501, 1, false),
        ],
        &[
            (169, 1, true),
            (174, 1, false),
            (501, 1, false),
            (197, 1, false),
            (23, 1, false),
            (511, 1, false),
            (8, 1, true),
            (1, 1, true),
            (96, 1, false),
            (31, 1, false),
        ],
        &[
            (95, 1, false),
            (251, 1, false),
            (80, 1, true),
            (81, 1, true),
            (83, 1, true),
            (116, 1, false),
            (25, 1, false),
            (197, 1, false),
            (501, 1, false),
        ],
        &[
            (1, 0, true),
            (197, 1, false),
            (501, 1, false),
            (273, 1, false),
            (272, 1, false),
            (274, 1, true),
        ],
    ],
    &[
        &[
            (179, 7, false),
            (174, 1, false),
            (169, 1, true),
            (1, 1, true),
            (190, 1, true),
            (2, 1, true),
            (511, 1, false),
        ],
        &[
            (22, 1, false),
            (197, 1, false),
            (13, 1, true),
            (39, 1, false),
            (501, 1, false),
            (37, 1, true),
        ],
        &[
            (13, 1, true),
            (77, 1, false),
            (61, 1, true),
            (82, 1, false),
            (197, 1, false),
            (89, 1, false),
            (62, 1, true),
            (501, 1, false),
            (63, 1, true),
            (68, 1, true),
        ],
        &[
            (147, 1, false),
            (107, 1, false),
            (108, 1, false),
            (109, 1, true),
            (197, 1, false),
            (501, 1, false),
        ],
        &[
            (125, 1, false),
            (126, 1, false),
            (7, 1, true),
            (128, 1, true),
            (197, 1, false),
            (501, 1, false),
            (127, 1, true),
        ],
    ],
    &[
        &[
            (179, 7, false),
            (174, 1, false),
            (169, 1, true),
            (3, 1, true),
            (190, 1, true),
            (2, 1, true),
            (511, 1, false),
        ],
        &[
            (40, 1, false),
            (46, 1, true),
            (5, 1, true),
            (197, 1, false),
            (58, 1, false),
            (501, 1, false),
            (48, 1, true),
        ],
        &[
            (197, 1, false),
            (21, 1, false),
            (9, 1, true),
            (501, 1, false),
            (13, 1, true),
        ],
        &[
            (197, 1, false),
            (67, 1, true),
            (69, 1, false),
            (70, 1, false),
            (501, 1, false),
            (73, 1, true),
        ],
        &[
            (197, 1, false),
            (87, 1, false),
            (89, 1, false),
            (88, 1, false),
            (5, 1, true),
            (501, 1, false),
        ],
    ],
    &[
        &[
            (179, 7, false),
            (174, 1, false),
            (169, 1, true),
            (7, 1, true),
            (190, 1, true),
            (1, 1, true),
            (511, 1, false),
        ],
        &[
            (501, 1, false),
            (197, 1, false),
            (18, 1, false),
            (13, 1, false),
            (16, 1, true),
            (19, 1, false),
        ],
        &[
            (2, 1, true),
            (5, 1, true),
            (37, 1, false),
            (86, 1, false),
            (197, 1, false),
            (501, 1, false),
            (39, 1, true),
        ],
        &[
            (54, 1, true),
            (11, 1, true),
            (84, 1, false),
            (197, 1, false),
            (501, 1, false),
        ],
        &[
            (80, 1, false),
            (85, 1, false),
            (197, 1, false),
            (501, 1, false),
        ],
    ],
    &[
        &[
            (179, 7, false),
            (174, 1, false),
            (169, 1, true),
            (1, 1, true),
            (190, 1, true),
            (50, 1, true),
            (511, 1, false),
        ],
        &[
            (55, 1, false),
            (56, 1, false),
            (501, 1, false),
            (197, 1, false),
        ],
        &[
            (47, 1, false),
            (501, 1, false),
            (3, 1, true),
            (41, 1, false),
            (197, 1, false),
        ],
        &[
            (18, 1, true),
            (20, 1, false),
            (19, 1, false),
            (197, 1, false),
            (501, 1, false),
            (48, 1, true),
        ],
        &[
            (197, 1, false),
            (501, 1, false),
            (79, 1, false),
            (80, 1, false),
            (54, 1, true),
        ],
    ],
];

const SWORDMAN_SEEDS: [InitialSkill; 7] = [
    InitialSkill {
        id: 5,
        rank: 1,
        slot: 0,
    },
    InitialSkill {
        id: 46,
        rank: 1,
        slot: 1,
    },
    InitialSkill {
        id: 169,
        rank: 1,
        slot: 2,
    },
    InitialSkill {
        id: 190,
        rank: 1,
        slot: 6,
    },
    InitialSkill {
        id: 174,
        rank: 1,
        slot: 102,
    },
    InitialSkill {
        id: 179,
        rank: 7,
        slot: 103,
    },
    InitialSkill {
        id: 511,
        rank: 1,
        slot: 104,
    },
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InitialSkill {
    pub id: u16,
    pub rank: u8,
    pub slot: u8,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InitialCareer {
    job: u8,
    branch: u8,
    skills: Vec<InitialSkill>,
}

impl InitialCareer {
    pub fn job(&self) -> u8 {
        self.job
    }

    pub fn branch(&self) -> u8 {
        self.branch
    }

    pub fn level(&self) -> u8 {
        1
    }

    pub fn awakening_stage(&self) -> u8 {
        0
    }

    pub fn skills(&self) -> &[InitialSkill] {
        &self.skills
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InitialCareerError {
    UnsupportedCareer,
    NoSkillSlot,
}

fn allocate_slot(skills: &[InitialSkill], active: bool) -> Result<u8, InitialCareerError> {
    let free = |slot| !skills.iter().any(|skill| skill.slot == slot);
    if let Some(slot) = (0..14).find(|&slot| active && free(slot)) {
        return Ok(slot);
    }
    (102..=254)
        .find(|&slot| free(slot))
        .ok_or(InitialCareerError::NoSkillSlot)
}

fn grant(
    skills: &mut Vec<InitialSkill>,
    (id, rank, active): Grant,
) -> Result<(), InitialCareerError> {
    if rank == 0 {
        return Ok(());
    }
    if let Some(old) = skills.iter_mut().find(|skill| skill.id == id) {
        if old.rank < rank {
            old.rank = rank;
        }
    } else {
        let slot = allocate_slot(skills, active)?;
        skills.push(InitialSkill { id, rank, slot });
    }
    Ok(())
}

/// Prepare the exact original level-one skill list for a creation branch.
/// This is a pure provisioning prerequisite; it does not create a character.
/// Jobs 9 and 10 accept the original alias branch 1, normalized to 0.
pub fn initial_career(job: u8, requested_branch: u8) -> Result<InitialCareer, InitialCareerError> {
    let branch = if matches!(job, 9 | 10) && requested_branch == 1 {
        0
    } else {
        requested_branch
    };
    let grants = GRANTS
        .get(usize::from(job))
        .ok_or(InitialCareerError::UnsupportedCareer)?;
    let selected = grants
        .get(usize::from(branch))
        .ok_or(InitialCareerError::UnsupportedCareer)?;
    let extra: &[Grant] = if branch == 0 { &[] } else { selected };
    let mut skills = if job == 0 {
        SWORDMAN_SEEDS.to_vec()
    } else {
        Vec::new()
    };
    for &row in grants[0] {
        if row.1 > 0 && !extra.iter().any(|extra| extra.0 == row.0 && extra.1 == 0) {
            grant(&mut skills, row)?;
        }
    }
    for &row in extra {
        grant(&mut skills, row)?;
    }
    Ok(InitialCareer {
        job,
        branch,
        skills,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn existing_rank_and_slot_are_preserved_or_raised_in_place() {
        let mut rows = vec![InitialSkill {
            id: 5,
            rank: 7,
            slot: 6,
        }];
        grant(&mut rows, (5, 1, false)).unwrap();
        assert_eq!(
            rows[0],
            InitialSkill {
                id: 5,
                rank: 7,
                slot: 6
            }
        );
        grant(&mut rows, (5, 8, false)).unwrap();
        assert_eq!(
            rows,
            vec![InitialSkill {
                id: 5,
                rank: 8,
                slot: 6
            }]
        );
    }

    #[test]
    fn allocation_skips_reserved_slots_and_reports_exhaustion() {
        let mut rows: Vec<_> = (0..14)
            .map(|slot| InitialSkill {
                id: u16::from(slot),
                rank: 1,
                slot,
            })
            .collect();
        assert_eq!(allocate_slot(&rows, true), Ok(102));
        rows.push(InitialSkill {
            id: 200,
            rank: 1,
            slot: 102,
        });
        assert_eq!(allocate_slot(&rows, false), Ok(103));
        rows.extend((103..=254).map(|slot| InitialSkill {
            id: u16::from(slot) + 256,
            rank: 1,
            slot,
        }));
        assert_eq!(
            allocate_slot(&rows, true),
            Err(InitialCareerError::NoSkillSlot)
        );
        assert_eq!(
            allocate_slot(&rows, false),
            Err(InitialCareerError::NoSkillSlot)
        );
        assert_eq!(
            grant(&mut rows, (1000, 1, true)),
            Err(InitialCareerError::NoSkillSlot)
        );
        assert_eq!(rows.len(), 14 + 153);
    }
}
