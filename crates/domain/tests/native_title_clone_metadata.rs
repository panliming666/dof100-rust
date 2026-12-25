use dof100_domain::native_title_clone_metadata::{
    TITLE_CLONE_SOURCE_MINIMUM_LEVEL, TITLE_CLONE_SOURCE_QUEST, TITLE_CLONE_SOURCE_SLOT_COUNT,
    title_clone_source_ids, title_clone_source_template,
};

#[test]
fn complete_original_224_template_source_list() {
    assert_eq!(TITLE_CLONE_SOURCE_QUEST, 6582);
    assert_eq!(TITLE_CLONE_SOURCE_MINIMUM_LEVEL, 10);
    assert_eq!(TITLE_CLONE_SOURCE_SLOT_COUNT, 8);
    let ids = title_clone_source_ids();
    assert_eq!(ids.len(), 224);
    assert!(ids.windows(2).all(|pair| pair[0] < pair[1]));
    let mut hash = 0xcbf29ce484222325u64;
    for &id in ids {
        assert_eq!(title_clone_source_template(id), Some(id));
        for byte in id.to_le_bytes() {
            hash = (hash ^ u64::from(byte)).wrapping_mul(0x100000001b3);
        }
    }
    // Independently extracted from the pinned source list.
    assert_eq!(hash, 0x12ea0234955f4813);
}

#[test]
fn individual_original_entries_not_broad_ranges_or_upgrade_tools() {
    for known in [
        42601, 42603, 1690008, 1690015, 112500035, 413500281, 416570147,
    ] {
        assert_eq!(title_clone_source_template(known), Some(known));
    }
    for unknown in [
        0,
        42600,
        42602,
        1690007,
        1690016,
        413500006,
        416570148,
        490710134,
        u32::MAX,
    ] {
        assert_eq!(title_clone_source_template(unknown), None);
    }
}
