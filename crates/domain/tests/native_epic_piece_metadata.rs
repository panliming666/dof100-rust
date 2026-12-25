use dof100_domain::native_epic_piece_metadata::{
    OriginalEpicPieceMetadata, original_epic_piece_by_equipment, original_epic_piece_by_material,
    original_epic_piece_catalog, original_epic_piece_catalog_by_material,
};

fn fingerprint(rows: &[OriginalEpicPieceMetadata]) -> u64 {
    rows.iter()
        .flat_map(|r| [r.equipment, r.piece, r.legendary_raw, r.epic_raw])
        .flat_map(u32::to_le_bytes)
        .fold(0xcbf29ce484222325u64, |hash, byte| {
            (hash ^ u64::from(byte)).wrapping_mul(0x100000001b3)
        })
}

#[test]
fn both_original_id_indexes_cover_the_same_1370_records() {
    let equipment: Vec<_> = original_epic_piece_catalog().collect();
    let mut pieces: Vec<_> = original_epic_piece_catalog_by_material().collect();
    assert_eq!(equipment.len(), 1370);
    assert_eq!(pieces.len(), 1370);
    assert!(
        equipment
            .windows(2)
            .all(|p| p[0].equipment < p[1].equipment)
    );
    assert!(pieces.windows(2).all(|p| p[0].piece < p[1].piece));
    assert_eq!(fingerprint(&equipment), 0x8d66633cd5efc9fb);
    assert_eq!(fingerprint(&pieces), 0xe5ebeee9878fce57);
    for &row in &equipment {
        assert_eq!(original_epic_piece_by_equipment(row.equipment), Some(row));
        assert_eq!(original_epic_piece_by_material(row.piece), Some(row));
    }
    pieces.sort_unstable_by_key(|r| r.equipment);
    assert_eq!(equipment, pieces);
}

#[test]
fn original_two_material_fields_are_independent() {
    let mut counts = std::collections::BTreeMap::new();
    for row in original_epic_piece_catalog() {
        *counts.entry((row.legendary_raw, row.epic_raw)).or_insert(0) += 1;
    }
    assert_eq!(
        counts,
        std::collections::BTreeMap::from([
            ((12, 12), 273),
            ((13, 13), 199),
            ((14, 14), 262),
            ((15, 15), 138),
            ((16, 16), 110),
            ((17, 17), 154),
            ((18, 18), 198),
            ((36, 17), 36)
        ])
    );
    for (equipment, piece, legendary_raw, epic_raw) in [
        (450004, 10300000, 12, 12),
        (450013, 10300001, 12, 12),
        (100050817, 490012803, 36, 17),
        (100060676, 490012808, 36, 17),
        (100070630, 490012813, 36, 17),
        (100080654, 490012818, 36, 17),
        (400340232, 490013739, 36, 17),
        (400350151, 490013740, 36, 17),
        (400390019, 490013741, 36, 17),
    ] {
        let row = OriginalEpicPieceMetadata {
            equipment,
            piece,
            legendary_raw,
            epic_raw,
        };
        assert_eq!(original_epic_piece_by_equipment(equipment), Some(row));
        assert_eq!(original_epic_piece_by_material(piece), Some(row));
    }
}

#[test]
fn unknown_and_crossed_identifier_types_do_not_default() {
    for equipment in [0, 450003, 450005, 10300000, 490013739, u32::MAX] {
        assert_eq!(original_epic_piece_by_equipment(equipment), None);
    }
    for piece in [0, 450004, 400390019, 10299999, u32::MAX] {
        assert_eq!(original_epic_piece_by_material(piece), None);
    }
}
