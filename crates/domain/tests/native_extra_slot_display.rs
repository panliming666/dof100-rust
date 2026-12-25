use dof100_domain::native_extra_slot_display::{
    AUXILIARY_BIT, EARRING_BIT, EXTRA_SLOT_DISPLAY_MASK, ExtraSlotDisplay, ExtraSlotDisplayError,
    MAGIC_STONE_BIT, observed_extra_slot_display,
};

#[test]
fn source_display_mask_preserves_unrelated_bits() {
    assert_eq!(
        (
            AUXILIARY_BIT,
            MAGIC_STONE_BIT,
            EARRING_BIT,
            EXTRA_SLOT_DISPLAY_MASK
        ),
        (1, 2, 16, 19)
    );
    for (raw, mask, auxiliary, stone, earring) in [
        (0, 0, false, false, false),
        (1, 1, true, false, false),
        (2, 2, false, true, false),
        (16, 16, false, false, true),
        (19, 19, true, true, true),
        (32, 0, false, false, false),
        (48, 16, false, false, true),
        (255, 19, true, true, true),
    ] {
        assert_eq!(
            observed_extra_slot_display(Some(i32::from(raw))),
            Ok(ExtraSlotDisplay {
                raw,
                panel_mask: mask,
                auxiliary_flag: auxiliary,
                magic_stone_flag: stone,
                earring_flag: earring,
            })
        );
    }
}

#[test]
fn all_known_byte_values_and_unknown_raw_rejection() {
    for raw in 0u8..=255 {
        let d = observed_extra_slot_display(Some(i32::from(raw))).unwrap();
        assert_eq!(d.raw, raw);
        assert_eq!(d.panel_mask, raw & 19);
        assert_eq!(d.auxiliary_flag, raw & 1 != 0);
        assert_eq!(d.magic_stone_flag, raw & 2 != 0);
        assert_eq!(d.earring_flag, raw & 16 != 0);
    }
    assert_eq!(
        observed_extra_slot_display(None),
        Err(ExtraSlotDisplayError::UnknownRaw)
    );
    for invalid in [i32::MIN, -1, 256, 257, i32::MAX] {
        assert_eq!(
            observed_extra_slot_display(Some(invalid)),
            Err(ExtraSlotDisplayError::OutsideDisplayWidth)
        );
    }
}
