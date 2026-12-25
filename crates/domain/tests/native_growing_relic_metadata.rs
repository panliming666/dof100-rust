use dof100_domain::native_growing_relic_metadata::{
    OriginalGrowingRelicChildRelation, OriginalGrowingRelicJobDeclaration,
    original_growing_relic_child_relations, original_growing_relic_equipment_templates,
    original_growing_relic_job_declarations, original_growing_relic_source,
    original_growing_relic_sources,
};

fn fingerprint(words: impl IntoIterator<Item = u32>) -> u64 {
    words
        .into_iter()
        .flat_map(u32::to_le_bytes)
        .fold(0xcbf29ce484222325u64, |h, b| {
            (h ^ u64::from(b)).wrapping_mul(0x100000001b3)
        })
}

#[test]
fn complete_original_source_and_equipment_numeric_tables() {
    let rows: Vec<_> = original_growing_relic_sources().collect();
    assert_eq!(rows.len(), 72);
    assert!(rows.windows(2).all(|p| p[0].source < p[1].source));
    assert_eq!(
        fingerprint(rows.iter().flat_map(|r| [r.source, r.forge_raw])),
        0x2823866de970c0d2
    );
    let mut counts = std::collections::BTreeMap::new();
    for row in rows {
        assert_eq!(original_growing_relic_source(row.source), Some(row));
        *counts.entry(row.forge_raw).or_insert(0) += 1;
    }
    assert_eq!(
        counts,
        std::collections::BTreeMap::from([(0, 36), (3, 13), (5, 23)])
    );
    let equipment = original_growing_relic_equipment_templates();
    assert_eq!(equipment.len(), 69);
    assert!(equipment.windows(2).all(|p| p[0] < p[1]));
    assert_eq!(fingerprint(equipment.iter().copied()), 0xe7923b65c443ccd5);
}

#[test]
fn nine_exact_source_child_relations_are_preserved_without_cross_inference() {
    let rows = original_growing_relic_child_relations();
    assert_eq!(rows.len(), 9);
    assert_eq!(
        fingerprint(rows.iter().flat_map(|r| [r.source, r.child])),
        0x2596e2dc5e21af75
    );
    assert!(rows.contains(&OriginalGrowingRelicChildRelation {
        source: 10314778,
        child: 10314743
    }));
    assert!(rows.contains(&OriginalGrowingRelicChildRelation {
        source: 490706914,
        child: 490706969
    }));
    assert!(!rows.contains(&OriginalGrowingRelicChildRelation {
        source: 10314744,
        child: 490706969
    }));
    for row in rows {
        assert!(original_growing_relic_source(row.source).is_some());
        assert!(original_growing_relic_source(row.child).is_some());
    }
}

#[test]
fn five_original_job_declarations_preserve_raw_source_without_eligibility() {
    let rows = original_growing_relic_job_declarations();
    assert_eq!(rows.len(), 5);
    assert_eq!(
        fingerprint(rows.iter().map(|r| r.source)),
        0xb097623c6a6d7cde
    );
    assert!(rows.contains(&OriginalGrowingRelicJobDeclaration {
        source: 490706914,
        job_code_raw: 1
    }));
    assert!(rows.iter().all(|r| r.job_code_raw == 1));
    assert!(!rows.iter().any(|r| r.source == 10314744));
}

#[test]
fn source_forge_zero_is_known_but_unknown_sources_do_not_default() {
    for (source, forge_raw) in [(10314744, 0), (10314743, 3), (490706914, 0), (490706966, 5)] {
        assert_eq!(
            original_growing_relic_source(source).map(|r| r.forge_raw),
            Some(forge_raw)
        );
    }
    for source in [0, 10314742, 490706913, 490706965, 490706970, u32::MAX] {
        assert_eq!(original_growing_relic_source(source), None);
    }
}
