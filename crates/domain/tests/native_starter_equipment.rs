use dof100_domain::native_starter_equipment::{
    FreshStarterAttributes, StarterEquipmentError as E, StarterSkillEvidence,
    plan_native_starter_equipment, starter_equipment_metadata,
};
use std::collections::BTreeSet;

// Exact independent original rows, in actual internal slot order 11..16.
// Keep the waist/pants order explicit; do not derive it from template numbers.
const EXPECTED_KITS: [(u8, u8, [u32; 6]); 77] = [
    (0, 0, [101030782, 14400, 10400, 16400, 12400, 18400]),
    (
        0,
        1,
        [
            401040091, 400170168, 400070174, 400220168, 400120169, 400270172,
        ],
    ),
    (
        0,
        2,
        [
            101010912, 400150176, 400050187, 400200176, 400100179, 400250182,
        ],
    ),
    (
        0,
        3,
        [
            101030782, 400180181, 400080184, 400230179, 400130181, 400280186,
        ],
    ),
    (
        0,
        4,
        [
            401000102, 400190158, 400090160, 400240158, 400140158, 400290164,
        ],
    ),
    (0, 5, [101010912, 14400, 10400, 16400, 12400, 18400]),
    (1, 0, [102040571, 14400, 10400, 16400, 12400, 18400]),
    (
        1,
        1,
        [
            402000089, 400150176, 400050187, 400200176, 400100179, 400250182,
        ],
    ),
    (
        1,
        2,
        [
            402030087, 400170168, 400070174, 400220168, 400120169, 400270172,
        ],
    ),
    (
        1,
        3,
        [
            402020090, 400180181, 400080184, 400230179, 400130181, 400280186,
        ],
    ),
    (
        1,
        4,
        [
            402010090, 400170168, 400070174, 400220168, 400120169, 400270172,
        ],
    ),
    (2, 0, [104010559, 14400, 10400, 16400, 12400, 18400]),
    (2, 1, [404000089, 14400, 10400, 16400, 12400, 18400]),
    (
        2,
        2,
        [
            404030089, 400180181, 400080184, 400230179, 400130181, 400280186,
        ],
    ),
    (
        2,
        3,
        [
            104010559, 400150176, 400050187, 400200176, 400100179, 400250182,
        ],
    ),
    (2, 4, [404020085, 14400, 10400, 16400, 12400, 18400]),
    (
        2,
        5,
        [
            104010559, 400170168, 400070174, 400220168, 400120169, 400270172,
        ],
    ),
    (3, 0, [106020596, 14400, 10400, 16400, 12400, 18400]),
    (
        3,
        1,
        [
            406030091, 400150176, 400050187, 400200176, 400100179, 400250182,
        ],
    ),
    (
        3,
        2,
        [
            106020596, 400150176, 400050187, 400200176, 400100179, 400250182,
        ],
    ),
    (3, 3, [406000082, 14400, 10400, 16400, 12400, 18400]),
    (3, 4, [106040493, 14400, 10400, 16400, 12400, 18400]),
    (
        3,
        5,
        [
            106040493, 400190158, 400090160, 400240158, 400140158, 400290164,
        ],
    ),
    (4, 0, [108000525, 14400, 10400, 16400, 12400, 18400]),
    (
        4,
        1,
        [
            108000525, 400190158, 400090160, 400240158, 400140158, 400290164,
        ],
    ),
    (
        4,
        2,
        [
            408020081, 400170168, 400070174, 400220168, 400120169, 400270172,
        ],
    ),
    (
        4,
        3,
        [
            408040086, 400190158, 400090160, 400240158, 400140158, 400290164,
        ],
    ),
    (
        4,
        4,
        [
            408030085, 400180181, 400080184, 400230179, 400130181, 400280186,
        ],
    ),
    (5, 0, [104010559, 14400, 10400, 16400, 12400, 18400]),
    (5, 1, [404000089, 14400, 10400, 16400, 12400, 18400]),
    (
        5,
        2,
        [
            404030089, 400180181, 400080184, 400230179, 400130181, 400280186,
        ],
    ),
    (
        5,
        3,
        [
            104010559, 400150176, 400050187, 400200176, 400100179, 400250182,
        ],
    ),
    (5, 4, [404040087, 14400, 10400, 16400, 12400, 18400]),
    (6, 0, [109000493, 14400, 10400, 16400, 12400, 18400]),
    (6, 1, [109000493, 14400, 10400, 16400, 12400, 18400]),
    (
        6,
        2,
        [
            409030059, 400170168, 400070174, 400220168, 400120169, 400270172,
        ],
    ),
    (
        6,
        3,
        [
            409040102, 400150176, 400050187, 400200176, 400100179, 400250182,
        ],
    ),
    (6, 4, [109000493, 14400, 10400, 16400, 12400, 18400]),
    (7, 0, [102040571, 14400, 10400, 16400, 12400, 18400]),
    (
        7,
        1,
        [
            402000089, 400150176, 400050187, 400200176, 400100179, 400250182,
        ],
    ),
    (
        7,
        2,
        [
            402030087, 400170168, 400070174, 400220168, 400120169, 400270172,
        ],
    ),
    (
        7,
        3,
        [
            402020090, 400180181, 400080184, 400230179, 400130181, 400280186,
        ],
    ),
    (
        7,
        4,
        [
            402010090, 400170168, 400070174, 400220168, 400120169, 400270172,
        ],
    ),
    (8, 0, [106020596, 14400, 10400, 16400, 12400, 18400]),
    (
        8,
        1,
        [
            406030091, 400150176, 400050187, 400200176, 400100179, 400250182,
        ],
    ),
    (8, 2, [106020596, 14400, 10400, 16400, 12400, 18400]),
    (8, 3, [406000082, 14400, 10400, 16400, 12400, 18400]),
    (8, 4, [406010080, 14400, 10400, 16400, 12400, 18400]),
    (
        8,
        5,
        [
            106040493, 400150176, 400050187, 400200176, 400100179, 400250182,
        ],
    ),
    (
        9,
        0,
        [
            101010912, 400180181, 400080184, 400230179, 400130181, 400280186,
        ],
    ),
    (
        10,
        0,
        [
            106040493, 400190158, 400090160, 400240158, 400140158, 400290164,
        ],
    ),
    (11, 0, [101030782, 14400, 10400, 16400, 12400, 18400]),
    (
        11,
        1,
        [
            101030782, 400170168, 400070174, 400220168, 400120169, 400270172,
        ],
    ),
    (
        11,
        2,
        [
            401000102, 400190158, 400090160, 400240158, 400140158, 400290164,
        ],
    ),
    (
        11,
        3,
        [
            101030782, 400180181, 400080184, 400230179, 400130181, 400280186,
        ],
    ),
    (11, 4, [401040091, 14400, 10400, 16400, 12400, 18400]),
    (11, 5, [101010912, 14400, 10400, 16400, 12400, 18400]),
    (12, 0, [101030782, 14400, 10400, 16400, 12400, 18400]),
    (
        12,
        1,
        [
            101030782, 400190158, 400090160, 400240158, 400140158, 400290164,
        ],
    ),
    (
        12,
        2,
        [
            401000102, 400180181, 400080184, 400230179, 400130181, 400280186,
        ],
    ),
    (
        12,
        3,
        [
            401020093, 400190158, 400090160, 400240158, 400140158, 400290164,
        ],
    ),
    (
        12,
        4,
        [
            101010912, 400170168, 400070174, 400220168, 400120169, 400270172,
        ],
    ),
    (13, 0, [114000248, 14400, 10400, 16400, 12400, 18400]),
    (
        13,
        1,
        [
            414010090, 400180181, 400080184, 400230179, 400130181, 400280186,
        ],
    ),
    (
        13,
        2,
        [
            114000248, 400170168, 400070174, 400220168, 400120169, 400270172,
        ],
    ),
    (
        13,
        3,
        [
            414020074, 400180181, 400080184, 400230179, 400130181, 400280186,
        ],
    ),
    (13, 4, [414030064, 14400, 10400, 16400, 12400, 18400]),
    (14, 0, [108000525, 14400, 10400, 16400, 12400, 18400]),
    (
        14,
        1,
        [
            108000525, 400190158, 400090160, 400240158, 400140158, 400290164,
        ],
    ),
    (
        14,
        2,
        [
            408040086, 400180181, 400080184, 400230179, 400130181, 400280186,
        ],
    ),
    (
        14,
        3,
        [
            408010085, 400150176, 400050187, 400200176, 400100179, 400250182,
        ],
    ),
    (
        14,
        4,
        [
            408030085, 400180181, 400080184, 400230179, 400130181, 400280186,
        ],
    ),
    (15, 0, [116000011, 14400, 10400, 16400, 12400, 18400]),
    (
        15,
        1,
        [
            116000011, 400170168, 400070174, 400220168, 400120169, 400270172,
        ],
    ),
    (15, 2, [416010053, 14400, 10400, 16400, 12400, 18400]),
    (
        15,
        3,
        [
            416020053, 400180181, 400080184, 400230179, 400130181, 400280186,
        ],
    ),
    (
        15,
        4,
        [
            416030053, 400150176, 400050187, 400200176, 400100179, 400250182,
        ],
    ),
];

// Raw independently read numeric resource facts (template, internal slot,
// sale, repair price, durability, job mask, light skill required).
const EXPECTED_META: [(u32, u8, u16, u16, u16, u16, bool); 61] = [
    (10400, 13, 72, 400, 33, 0, false),
    (12400, 15, 57, 320, 27, 0, false),
    (14400, 12, 43, 240, 25, 0, false),
    (16400, 14, 28, 160, 20, 0, false),
    (18400, 16, 28, 160, 20, 0, false),
    (101010912, 11, 100, 560, 45, 6657, false),
    (101030782, 11, 115, 640, 45, 6657, false),
    (102040571, 11, 100, 560, 48, 130, false),
    (104010559, 11, 100, 560, 40, 36, false),
    (106020596, 11, 100, 560, 34, 1288, false),
    (106040493, 11, 129, 720, 45, 1288, false),
    (108000525, 11, 100, 560, 45, 16400, false),
    (109000493, 11, 100, 560, 45, 64, false),
    (114000248, 11, 100, 560, 45, 8192, false),
    (116000011, 11, 100, 560, 45, 32768, false),
    (400050187, 13, 57, 320, 28, 0, false),
    (400070174, 13, 86, 480, 38, 0, false),
    (400080184, 13, 100, 560, 40, 0, false),
    (400090160, 13, 115, 640, 60, 0, false),
    (400100179, 15, 43, 240, 24, 0, false),
    (400120169, 15, 72, 400, 32, 0, false),
    (400130181, 15, 86, 480, 34, 0, false),
    (400140158, 15, 100, 560, 50, 0, false),
    (400150176, 12, 28, 160, 21, 0, false),
    (400170168, 12, 57, 320, 30, 0, false),
    (400180181, 12, 72, 400, 32, 0, false),
    (400190158, 12, 86, 480, 48, 0, false),
    (400200176, 14, 21, 120, 18, 0, false),
    (400220168, 14, 43, 240, 25, 0, false),
    (400230179, 14, 57, 320, 26, 0, false),
    (400240158, 14, 72, 400, 40, 0, false),
    (400250182, 16, 21, 120, 18, 0, false),
    (400270172, 16, 43, 240, 25, 0, false),
    (400280186, 16, 57, 320, 26, 0, false),
    (400290164, 16, 72, 400, 40, 0, false),
    (401000102, 11, 100, 560, 45, 6657, false),
    (401020093, 11, 100, 560, 45, 6657, false),
    (401040091, 11, 129, 720, 48, 2561, true),
    (402000089, 11, 100, 560, 48, 130, false),
    (402010090, 11, 115, 640, 48, 130, false),
    (402020090, 11, 100, 560, 48, 130, false),
    (402030087, 11, 129, 720, 48, 130, false),
    (404000089, 11, 100, 560, 45, 36, false),
    (404020085, 11, 115, 640, 40, 36, false),
    (404030089, 11, 115, 640, 38, 36, false),
    (404040087, 11, 100, 560, 48, 36, false),
    (406000082, 11, 100, 560, 45, 1288, false),
    (406010080, 11, 100, 560, 45, 1288, false),
    (406030091, 11, 100, 560, 38, 1288, false),
    (408010085, 11, 100, 560, 45, 16400, false),
    (408020081, 11, 100, 560, 48, 16400, false),
    (408030085, 11, 129, 720, 45, 16400, false),
    (408040086, 11, 115, 640, 45, 16400, false),
    (409030059, 11, 100, 560, 38, 64, false),
    (409040102, 11, 100, 560, 45, 64, false),
    (414010090, 11, 115, 640, 40, 8192, false),
    (414020074, 11, 100, 560, 45, 8192, false),
    (414030064, 11, 100, 560, 45, 8192, false),
    (416010053, 11, 100, 560, 48, 32768, false),
    (416020053, 11, 115, 640, 45, 32768, false),
    (416030053, 11, 100, 560, 45, 32768, false),
];

fn skill(job: u8, branch: u8) -> Option<StarterSkillEvidence> {
    let skill_id = match (job, branch) {
        (0, 1) => 33,
        (11, 4) => 95,
        _ => return None,
    };
    Some(StarterSkillEvidence {
        job,
        branch,
        skill_id,
        skill_level: 1,
    })
}

#[test]
fn all_77_exact_canonical_kits_and_six_internal_actor_slot_mappings() {
    let mut templates = BTreeSet::new();
    for (job, branch, expected) in EXPECTED_KITS {
        let plan = plan_native_starter_equipment(job, branch, 1, skill(job, branch)).unwrap();
        assert_eq!((plan.job(), plan.branch()), (job, branch));
        let rows = plan.rows();
        assert_eq!(rows.map(|row| row.metadata.template), expected);
        assert_eq!(
            rows.map(|row| row.metadata.slot.internal_slot()),
            [11, 12, 13, 14, 15, 16]
        );
        assert_eq!(
            rows.map(|row| row.metadata.slot.actor_slot()),
            [12, 15, 14, 18, 16, 17]
        );
        for row in rows {
            assert_eq!(row.current_durability, row.metadata.max_durability);
            assert_eq!(row.attributes, FreshStarterAttributes::NoExplicitRecords);
            templates.insert(row.metadata.template);
        }
    }
    assert_eq!(
        templates,
        EXPECTED_META.into_iter().map(|row| row.0).collect()
    );
}

#[test]
fn all_61_exact_metadata_and_36_weapon_masks() {
    let mut weapon_count = 0;
    let mut flagged_count = 0;
    for (template, slot, sale, repair, max, mask, light) in EXPECTED_META {
        let row = starter_equipment_metadata(template).unwrap();
        assert_eq!(row.template, template);
        assert_eq!(row.slot.internal_slot(), slot);
        assert_eq!((row.rarity, row.minimum_level, row.repair_grade), (0, 1, 1));
        assert_eq!(
            (row.sell_price, row.repair_price, row.max_durability),
            (sale, repair, max)
        );
        if slot == 11 {
            weapon_count += 1;
            let actual = row.weapon_rule.unwrap();
            assert_eq!(
                (actual.job_mask, actual.light_skill_required),
                (mask, light)
            );
            for job in 0..=16 {
                assert_eq!(
                    actual.allows_job(job),
                    job < 16 && mask & (1_u16 << job) != 0
                );
            }
            if light {
                flagged_count += 1;
                assert_eq!(template, 401040091);
            }
        } else {
            assert!(row.weapon_rule.is_none());
        }
    }
    assert_eq!((weapon_count, flagged_count), (36, 1));
    assert_eq!(starter_equipment_metadata(400330062), None);
    assert_eq!(starter_equipment_metadata(0), None);
    assert_eq!(starter_equipment_metadata(u32::MAX), None);
}

#[test]
fn unsupported_jobs_branches_and_non_lv1_never_use_fallback() {
    for job in 0..=17 {
        for branch in 0..=6 {
            let valid = EXPECTED_KITS
                .iter()
                .any(|row| (row.0, row.1) == (job, branch));
            let result = plan_native_starter_equipment(job, branch, 1, skill(job, branch));
            if valid {
                assert!(result.is_ok());
            } else {
                assert_eq!(result, Err(E::UnsupportedCareer));
            }
        }
    }
    // Canonical 9/10 have explicit branch0, not generic fallback or raw aliases.
    assert_eq!(
        plan_native_starter_equipment(9, 1, 1, None),
        Err(E::UnsupportedCareer)
    );
    assert_eq!(
        plan_native_starter_equipment(10, 1, 1, None),
        Err(E::UnsupportedCareer)
    );
    for level in [0, 2, 100, 255] {
        assert_eq!(
            plan_native_starter_equipment(0, 0, level, None),
            Err(E::UnsupportedLevel)
        );
    }
    assert_eq!(
        plan_native_starter_equipment(0, 0x11, 1, None),
        Err(E::UnsupportedCareer)
    );
}

#[test]
fn light_weapon_requires_independent_exact_initial_rank_and_other_jobs_do_not_infer_it() {
    for (job, branch, skill_id) in [(0, 1, 33), (11, 4, 95)] {
        let evidence = skill(job, branch).unwrap();
        assert_eq!(evidence.skill_id, skill_id);
        assert_eq!(
            plan_native_starter_equipment(job, branch, 1, None),
            Err(E::SkillEvidenceRequired)
        );
        for bad in [
            StarterSkillEvidence {
                job: job ^ 1,
                ..evidence
            },
            StarterSkillEvidence {
                branch: 0,
                ..evidence
            },
            StarterSkillEvidence {
                skill_id: skill_id + 1,
                ..evidence
            },
            StarterSkillEvidence {
                skill_level: 0,
                ..evidence
            },
            StarterSkillEvidence {
                skill_level: 2,
                ..evidence
            },
        ] {
            assert_eq!(
                plan_native_starter_equipment(job, branch, 1, Some(bad)),
                Err(E::SkillEvidenceMismatch)
            );
        }
        let plan = plan_native_starter_equipment(job, branch, 1, Some(evidence)).unwrap();
        assert_eq!(plan.rows()[0].metadata.template, 401040091);
        assert_eq!(plan.rows()[0].current_durability, 48);
        assert_eq!(
            plan_native_starter_equipment(job, 0, 1, Some(evidence)),
            Err(E::SkillEvidenceMismatch)
        );
    }
}
