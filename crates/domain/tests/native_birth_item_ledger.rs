use dof100_domain::{
    native_birth_item_ledger::{
        BirthEquipmentPosition, BirthItemLedgerError, NativeBirthItemLedger,
    },
    native_initial_career::initial_career,
    native_starter_equipment::{
        FreshStarterAttributes, StarterSkillEvidence, plan_native_starter_equipment,
    },
};
use std::collections::BTreeSet;

#[test]
fn all_77_actual_merged_career_and_starter_plans_allocate_exact_local_six_instances() {
    let mut careers = 0;
    for job in 0..16 {
        for branch in 0..=5 {
            let Ok(career) = initial_career(job, branch) else {
                continue;
            };
            if career.branch() != branch {
                // Original 9/10 alias is not a separate canonical kit.
                continue;
            }
            let evidence = match (job, branch) {
                (0, 1) | (11, 4) => {
                    let required = if job == 0 { 33 } else { 95 };
                    let grant = career
                        .skills()
                        .iter()
                        .find(|skill| skill.id == required)
                        .unwrap();
                    Some(StarterSkillEvidence {
                        job: career.job(),
                        branch: career.branch(),
                        skill_id: grant.id,
                        skill_level: grant.rank,
                    })
                }
                _ => None,
            };
            let plan = plan_native_starter_equipment(
                career.job(),
                career.branch(),
                career.level(),
                evidence,
            )
            .unwrap();
            let ledger = NativeBirthItemLedger::from_starter(&plan).unwrap();
            careers += 1;
            assert_eq!((ledger.job(), ledger.branch()), (job, branch));
            assert_eq!(ledger.next_instance().get(), 7);
            assert_eq!(
                ledger
                    .instances()
                    .iter()
                    .map(|row| row.local_id.get())
                    .collect::<Vec<_>>(),
                [1, 2, 3, 4, 5, 6]
            );
            assert_eq!(
                ledger
                    .instances()
                    .iter()
                    .map(|row| row.local_id)
                    .collect::<BTreeSet<_>>()
                    .len(),
                6
            );
            for (row, original) in ledger.instances().iter().zip(plan.rows()) {
                assert_eq!(
                    row.position,
                    BirthEquipmentPosition::Worn(original.metadata.slot)
                );
                assert_eq!(row.item.get(), u64::from(original.metadata.template));
                assert_eq!(row.quantity, 1);
                assert_eq!(row.current_durability, original.metadata.max_durability);
                assert_eq!(row.attributes, FreshStarterAttributes::NoExplicitRecords);
                assert!(!row.locked);
                assert!(row.local_id < ledger.next_instance());
            }
            assert_eq!(ledger.carried_equipment().count(), 0);
            assert!(ledger.material_counts().is_empty());
            assert!(ledger.title().is_none());
            assert!(ledger.empty_position_locks().is_empty());
            assert_eq!(ledger.validate_fresh_against(&plan), Ok(()));
        }
    }
    assert_eq!(careers, 77);
}

#[test]
fn role_local_identity_convention_is_not_a_global_character_id_or_career_fallback() {
    let first = plan_native_starter_equipment(0, 0, 1, None).unwrap();
    let another = plan_native_starter_equipment(11, 0, 1, None).unwrap();
    // The two fresh fallback kits happen to have the same equipment templates;
    // that is not authorization to reuse one role's ledger as another career.
    assert_eq!(
        first.rows().map(|r| r.metadata.template),
        another.rows().map(|r| r.metadata.template)
    );
    let a = NativeBirthItemLedger::from_starter(&first).unwrap();
    let b = NativeBirthItemLedger::from_starter(&another).unwrap();
    assert_eq!(a.instances(), b.instances());
    assert_ne!((a.job(), a.branch()), (b.job(), b.branch()));
    assert_eq!(
        a.validate_fresh_against(&another),
        Err(BirthItemLedgerError::CareerMismatch)
    );
    assert_eq!(
        b.validate_fresh_against(&first),
        Err(BirthItemLedgerError::CareerMismatch)
    );
    assert_eq!(
        a.instances()
            .iter()
            .map(|instance| instance.local_id)
            .collect::<Vec<_>>(),
        b.instances()
            .iter()
            .map(|instance| instance.local_id)
            .collect::<Vec<_>>()
    );
}
