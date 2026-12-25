use dof100_domain::native_title_history_metadata::{
    TitleHistorySourceDeclaration, TitleHistorySourceMetadata, title_history_source_declaration,
    title_history_source_rows,
};
use std::collections::BTreeMap;

fn fold(hash: &mut u64, bytes: [u8; 4]) {
    for byte in bytes {
        *hash = (*hash ^ u64::from(byte)).wrapping_mul(0x100000001b3);
    }
}

#[test]
fn complete_68_source_rows_match_prior_quest_and_raw_minimum_fingerprint() {
    let rows = title_history_source_rows();
    assert_eq!(rows.len(), 68);
    assert!(
        rows.windows(2)
            .all(|pair| pair[0].title_quest < pair[1].title_quest)
    );
    let mut counts = BTreeMap::new();
    let mut hash = 0xcbf29ce484222325;
    for row in rows {
        assert_eq!(
            title_history_source_declaration(row.title_quest),
            Some(TitleHistorySourceDeclaration::Prior(*row))
        );
        *counts.entry(row.source_minimum_level).or_insert(0) += 1;
        for field in [
            row.title_quest,
            row.prior_quest,
            u32::from(row.source_minimum_level),
        ] {
            fold(&mut hash, field.to_le_bytes());
        }
    }
    assert_eq!(
        counts,
        BTreeMap::from([(10, 56), (85, 6), (86, 2), (87, 3), (88, 1)])
    );
    assert_eq!(hash, 0xb2ca9a04f1001f29);
}

fn prior(id: u32) -> TitleHistorySourceMetadata {
    let Some(TitleHistorySourceDeclaration::Prior(row)) = title_history_source_declaration(id)
    else {
        panic!("missing original title history row");
    };
    row
}

#[test]
fn prior_identity_is_not_inferred_from_title_id_or_level() {
    assert_eq!(prior(6501).prior_quest, 4303);
    assert_eq!(prior(6502).prior_quest, 3);
    assert_eq!(prior(6735).prior_quest, 3058);
    assert_eq!(prior(6735).source_minimum_level, 85);
    assert_eq!(prior(6771).source_minimum_level, 86);
    assert_eq!(prior(6773).source_minimum_level, 87);
    let last = prior(6776);
    assert_eq!((last.prior_quest, last.source_minimum_level), (2887, 88));
}

#[test]
fn explicit_removed_slots_distinguished_from_unknown_source_rows() {
    for removed in [6511, 6514, 6538] {
        assert_eq!(
            title_history_source_declaration(removed),
            Some(TitleHistorySourceDeclaration::RemovedSlot)
        );
    }
    for unknown in [0, 6500, 6531, 6777, u32::MAX] {
        assert_eq!(title_history_source_declaration(unknown), None);
    }
}
