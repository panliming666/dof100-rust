use dof100_wire::{MAX_FRAME_LENGTH, NativeLogin1Layout, NativeLogin585Layout, WireError};

// Source-derived, inert layout bytes. No actual account, signature or ticket.
fn observed_layout() -> Vec<u8> {
    let mut bytes = vec![3, 0, 0, 0, b'A', 0xff, b'Z', 0xcc, 2, 0, 0, 0, 0xfe, 0, 7];
    bytes.extend([2, 0, 0, 0, 0xab, 0xcd, 0, 2, 0, 0]);
    bytes.extend([0; 512]);
    bytes.extend([1, 0, 0, 0, 2, 0, 0, 0, 3, 0, 0, 0, 4, 0]);
    bytes
}

#[test]
fn login1_source_layout_preserves_ascii_replacement_and_opaque_fields() {
    let mut bytes = observed_layout();
    bytes.extend([0xfa, 0xfb]);
    let layout = NativeLogin1Layout::decode(&bytes).unwrap();
    assert_eq!(layout.account_raw(), &[b'A', 0xff, b'Z']);
    assert_eq!(layout.account_observation(), "A?Z");
    assert_eq!(layout.separator(), 0xcc);
    assert_eq!(layout.signature_raw(), &[0xfe, 0]);
    assert_eq!(layout.signature_observation(), "?\0");
    assert_eq!(layout.website(), 7);
    assert_eq!(layout.numeric_blob(), &[0xab, 0xcd]);
    assert_eq!(layout.ten_bount_blob(), &[0; 512]);
    assert_eq!(layout.versions(), [1, 2, 3]);
    assert_eq!(layout.server_group(), 4);
    assert_eq!(layout.trailing(), &[0xfa, 0xfb]);
}

#[test]
fn login1_rejects_truncation_invalid_blob_lengths_and_ascii_controls() {
    let bytes = observed_layout();
    for end in 0..bytes.len() {
        assert!(NativeLogin1Layout::decode(&bytes[..end]).is_err());
    }
    let mut bad = bytes.clone();
    bad[0] = 31;
    assert!(NativeLogin1Layout::decode(&bad).is_err());
    for byte in [b' ', 0, 0x7f] {
        let mut bad = bytes.clone();
        bad[4] = byte;
        assert_eq!(
            NativeLogin1Layout::decode(&bad).err(),
            Some(WireError::InvalidBodyValue)
        );
    }
    let mut bad = bytes.clone();
    bad[21..25].copy_from_slice(&511u32.to_le_bytes());
    assert!(NativeLogin1Layout::decode(&bad).is_err());
    let oversized = vec![0; MAX_FRAME_LENGTH + 1];
    assert_eq!(
        NativeLogin1Layout::decode(&oversized).err(),
        Some(WireError::FrameTooLarge)
    );
}

#[test]
fn login585_observes_legacy_or_long_report_without_identity_claim() {
    let bytes = [0; 8];
    let legacy = NativeLogin585Layout::decode(&bytes).unwrap();
    assert_eq!(legacy.prefix(), &bytes);
    assert_eq!(legacy.report_raw(), None);
    assert_eq!(legacy.report_observation(), None);
    assert!(legacy.trailing().is_empty());

    let mut observed = vec![0; 8];
    observed.extend([0xff; 12]);
    observed.extend([0xab, 0xcd]);
    let report = NativeLogin585Layout::decode(&observed).unwrap();
    assert_eq!(report.report_raw(), Some(&[0xff; 12][..]));
    assert_eq!(report.report_observation().as_deref(), Some("????????????"));
    assert_eq!(report.trailing(), &[0xab, 0xcd]);
    for len in (0..8).chain(9..20) {
        assert!(NativeLogin585Layout::decode(&observed[..len]).is_err());
    }
    let oversized = vec![0; MAX_FRAME_LENGTH + 1];
    assert_eq!(
        NativeLogin585Layout::decode(&oversized).err(),
        Some(WireError::FrameTooLarge)
    );
}
