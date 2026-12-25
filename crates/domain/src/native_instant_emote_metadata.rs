//! Source-exact static instant-emote voucher metadata, not an unlock or use rule.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InstantEmoteVoucherMetadata {
    pub voucher_item: u32,
    pub face_skin: u32,
}

/// Original skin cargo category (not a current account observation).
pub const SKIN_CARGO_TYPE: u8 = 3;
/// Original number of selection positions, not an actual character selection.
pub const SELECTION_POSITION_COUNT: usize = 4;

pub const INSTANT_EMOTE_VOUCHERS: [InstantEmoteVoucherMetadata; 7] = [
    InstantEmoteVoucherMetadata {
        voucher_item: 490020245,
        face_skin: 410000054,
    },
    InstantEmoteVoucherMetadata {
        voucher_item: 490020246,
        face_skin: 410000055,
    },
    InstantEmoteVoucherMetadata {
        voucher_item: 490020247,
        face_skin: 410000056,
    },
    InstantEmoteVoucherMetadata {
        voucher_item: 490020248,
        face_skin: 410000057,
    },
    InstantEmoteVoucherMetadata {
        voucher_item: 490020249,
        face_skin: 410000058,
    },
    InstantEmoteVoucherMetadata {
        voucher_item: 490020250,
        face_skin: 410000059,
    },
    InstantEmoteVoucherMetadata {
        voucher_item: 490020251,
        face_skin: 410000060,
    },
];

/// Looks up only the original declared numeric mapping.
pub fn instant_emote_voucher_metadata(item: u32) -> Option<&'static InstantEmoteVoucherMetadata> {
    INSTANT_EMOTE_VOUCHERS
        .iter()
        .find(|row| row.voucher_item == item)
}
