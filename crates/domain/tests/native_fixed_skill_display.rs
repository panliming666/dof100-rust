use dof100_domain::native_fixed_skill_display::{
    BASIC_ATTACK, DisplaySkillRow, FixedDisplayError, ObservedLearnedSkillRow,
    display_observed_skill, first_awakening_skill,
};

#[test]
fn full_original_fixed_first_skill_table_and_career_boundaries() {
    let expected = [
        &[0, 86, 87, 85, 88, 297][..],
        &[0, 67, 71, 64, 63],
        &[0, 64, 54, 67, 70, 374],
        &[0, 74, 82, 305, 109, 343],
        &[0, 84, 90, 93, 119],
        &[0, 233, 97, 96, 98],
        &[0, 57, 59, 97, 114],
        &[0, 67, 41, 105, 63],
        &[0, 49, 48, 127, 82, 108],
        &[0],
        &[0],
        &[0, 54, 74, 19, 73, 291],
        &[0, 51, 76, 121, 144],
        &[0, 52, 24, 86, 103],
        &[0, 33, 51, 64, 77],
        &[0, 72, 12, 34, 94],
    ];
    for (job, branches) in expected.iter().enumerate() {
        let job = job as u8;
        for raw in 0..=255 {
            let stage = raw >> 4;
            let branch = raw & 15;
            let canonical = if matches!(job, 9 | 10) && branch == 1 {
                0
            } else {
                branch
            };
            let want = if stage > 3 || usize::from(canonical) >= branches.len() {
                Err(FixedDisplayError::UnsupportedCareer)
            } else if stage == 0 {
                Ok(None)
            } else {
                let id = branches[usize::from(canonical)];
                Ok((id != 0).then_some(id))
            };
            assert_eq!(first_awakening_skill(job, raw), want);
        }
    }
    assert_eq!(
        first_awakening_skill(16, 0),
        Err(FixedDisplayError::UnsupportedCareer)
    );
}

fn row(skill: u16, learned_rank: u8) -> ObservedLearnedSkillRow {
    ObservedLearnedSkillRow {
        skill,
        learned_rank,
        slot: 13,
    }
}

fn expect(skill: u16, learned: u8, grow: u8, level: u8, contract: Option<bool>, display_rank: u8) {
    let input = row(skill, learned);
    assert_eq!(
        display_observed_skill(0, grow, level, contract, input),
        Ok(DisplaySkillRow {
            skill,
            display_rank,
            slot: 13
        })
    );
    assert_eq!(input.learned_rank, learned);
}

#[test]
fn source_display_formula_keeps_observed_row_and_does_not_grant() {
    expect(BASIC_ATTACK, 1, 0, 6, None, 6);
    expect(BASIC_ATTACK, 1, 0x11, 100, Some(true), 100);
    expect(BASIC_ATTACK, 0, 0, 100, None, 0);
    expect(86, 1, 1, 100, None, 1); // stage 0: no fixed first skill
    expect(86, 3, 0x11, 49, None, 3);
    expect(86, 0, 0x11, 100, None, 0);
    for (level, without, with) in [
        (50, 1, 2),
        (54, 1, 2),
        (55, 2, 3),
        (99, 10, 11),
        (100, 11, 12),
    ] {
        for grow in [0x11, 0x21, 0x31] {
            expect(86, 1, grow, level, Some(false), without);
            expect(86, 1, grow, level, Some(true), with);
        }
    }
    expect(85, 4, 0x11, 100, None, 4); // other branch's skill
    expect(179, 7, 0x11, 100, None, 7);
    assert_eq!(
        display_observed_skill(0, 0x11, 50, None, row(86, 1)),
        Err(FixedDisplayError::UnknownContract)
    );
    assert_eq!(
        display_observed_skill(0, 0, 0, None, row(174, 1)),
        Err(FixedDisplayError::InvalidLevel)
    );
    assert_eq!(
        display_observed_skill(0, 0, 101, None, row(174, 1)),
        Err(FixedDisplayError::InvalidLevel)
    );
    assert_eq!(
        display_observed_skill(0, 0, 1, None, row(0, 1)),
        Err(FixedDisplayError::InvalidRow)
    );
    assert_eq!(
        display_observed_skill(
            0,
            0,
            1,
            None,
            ObservedLearnedSkillRow {
                slot: 255,
                ..row(174, 1)
            }
        ),
        Err(FixedDisplayError::InvalidRow)
    );
}
