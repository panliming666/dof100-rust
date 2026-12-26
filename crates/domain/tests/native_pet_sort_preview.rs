use dof100_domain::native_pet_sort_preview::{
    preview_pet_positions, PreviewError as E, PreviewEvidence, PreviewRow, RowEvidence,
};

const COMPLETE: PreviewEvidence = PreviewEvidence::CompleteWithoutExternalReferences;

fn row(slot: u16, template: u32, serial_label: u32, evidence: RowEvidence) -> PreviewRow {
    PreviewRow {
        slot,
        template,
        serial_label,
        evidence,
    }
}

fn fixture() -> [PreviewRow; 8] {
    use RowEvidence::{Anchored, Plain};
    [
        row(30, 63000, 102, Plain),
        row(160, 63500, 701, Plain),
        row(9, 63000, 101, Plain),
        row(1, 63008, 104, Anchored),
        row(50, 63006, 103, Plain),
        row(216, 25, 20, Plain),
        row(1000, 63003, 100, Plain),
        row(1027, 63501, 702, Plain),
    ]
}

#[test]
fn source_slot_order_and_anchors_with_synthetic_independent_rows() {
    // Same static labels as the C# fixture, but without its role or references.
    let input = fixture();
    let before = input;
    let preview = preview_pet_positions(COMPLETE, &input).unwrap();
    let expected = [2, 160, 0, 1, 3, 216, 1000, 1027];
    assert_eq!(preview.len(), input.len());
    for (index, output) in preview.iter().enumerate() {
        assert_eq!(output.row_ordinal, index);
        assert_eq!(output.original_slot, input[index].slot);
        assert_eq!(output.preview_slot, expected[index]);
    }
    assert_eq!(input, before);
    assert_eq!(input[0].template, input[2].template);
    assert_ne!(input[0].serial_label, input[2].serial_label);
    assert_ne!(preview[0].preview_slot, preview[2].preview_slot);
}

#[test]
fn empty_and_already_compacted_synthetic_projection() {
    assert!(preview_pet_positions(COMPLETE, &[]).unwrap().is_empty());
    let input = [
        row(2, 63000, 3, RowEvidence::Plain),
        row(0, 63000, 1, RowEvidence::Plain),
        row(1, 63008, 2, RowEvidence::Anchored),
    ];
    let positions = preview_pet_positions(COMPLETE, &input).unwrap();
    assert!(positions.iter().all(|r| r.preview_slot == r.original_slot));
    let complete: Vec<_> = (0..160)
        .rev()
        .map(|slot| row(slot, 63000, u32::from(slot) + 1, RowEvidence::Plain))
        .collect();
    let full_preview = preview_pet_positions(COMPLETE, &complete).unwrap();
    assert!(full_preview
        .iter()
        .all(|r| r.preview_slot == r.original_slot));
}

#[test]
fn unknown_layout_reference_or_row_evidence_is_rejected() {
    let input = fixture();
    assert_eq!(
        preview_pet_positions(PreviewEvidence::UnknownOrReferenced, &input),
        Err(E::UnsupportedEvidence)
    );
    let mut bad = input;
    bad[0].evidence = RowEvidence::Unknown;
    assert_eq!(
        preview_pet_positions(COMPLETE, &bad),
        Err(E::UnsupportedEvidence)
    );
    let mut bad = input;
    bad[0].template = u32::MAX - 1;
    assert_eq!(
        preview_pet_positions(COMPLETE, &bad),
        Err(E::UnknownTemplate)
    );
    let mut bad = input;
    bad[0].slot = 900;
    assert_eq!(
        preview_pet_positions(COMPLETE, &bad),
        Err(E::InvalidSlot)
    );
}

#[test]
fn duplicate_creature_identity_and_invalid_labels_are_rejected() {
    let input = fixture();
    let mut bad = input;
    bad[0].slot = 9;
    assert_eq!(
        preview_pet_positions(COMPLETE, &bad),
        Err(E::DuplicateSlot)
    );
    let mut bad = input;
    bad[0].serial_label = 101;
    assert_eq!(
        preview_pet_positions(COMPLETE, &bad),
        Err(E::DuplicateCreatureSerial)
    );
    let mut bad = input;
    bad[0].serial_label = 100;
    assert_eq!(
        preview_pet_positions(COMPLETE, &bad),
        Err(E::DuplicateCreatureSerial)
    );
    let mut bad = input;
    bad[0].serial_label = 0;
    assert_eq!(
        preview_pet_positions(COMPLETE, &bad),
        Err(E::InvalidIdentity)
    );
    let oversized = vec![input[0]; 278];
    assert_eq!(
        preview_pet_positions(COMPLETE, &oversized),
        Err(E::TooManyRows)
    );
}
