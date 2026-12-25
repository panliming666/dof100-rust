use dof100_wire::{
    ACCOUNT_TUTORIAL715_KEY, INFORM_NOTICES426_KEY, NativeSelectionListError,
    NativeSelectionStaticPart as Part, PreparedAccountTutorial715, PreparedInformNotices426,
};

fn crc32(bytes: &[u8]) -> u32 {
    let mut crc = !0u32;
    for &byte in bytes {
        crc ^= u32::from(byte);
        for _ in 0..8 {
            crc = (crc >> 1) ^ (0xedb8_8320 & 0u32.wrapping_sub(crc & 1));
        }
    }
    !crc
}

#[test]
fn exact_source_static_fragments_relative_order_and_bytes() {
    let expected = [402, 397, 1372, 344, 344, 344, 344, 344, 1585, 362, 105, 345];
    assert_eq!(Part::SOURCE_ORDER.map(|part| part.key().opcode), expected);
    assert!(Part::SOURCE_ORDER.iter().all(|part| part.key().class == 0));
    assert_eq!(Part::N402.body(), &[0]);
    assert_eq!(Part::N1372.body(), &[0; 72]);
    for (i, part) in [
        Part::N344Part0,
        Part::N344Part1,
        Part::N344Part2,
        Part::N344Part3,
        Part::N344Part4,
    ]
    .into_iter()
    .enumerate()
    {
        assert_eq!(part.body(), &[0, 0, 0, i as u8, 0, 0, 0, 0, 0, 0, 0]);
    }
    assert_eq!(
        Part::N1585.body(),
        &[0, 2, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0]
    );
    assert_eq!(Part::N362.body(), &[0; 3]);
    assert_eq!(Part::N105.body(), &[0]);
    assert_eq!(Part::N345.body(), &[0; 20]);
}

#[test]
fn exact_original_397_opaque_numeric_and_byte_records() {
    // Source S100LogBytes.cs Select397, independent fingerprint from
    // the actual hex constant and exact numeric framing of all rows.
    let body = Part::N397.body();
    assert_eq!(body.len(), 1366);
    assert_eq!(crc32(body), 0x649c_707e);
    assert_eq!(
        &body[..18],
        &[
            89, 0, 0, 0, 1, 0, 8, 0, 0, 0, 0xc6, 0xd5, 0xcd, 0xa8, 0xce, 0xa2, 0xd0, 0xa6
        ]
    );
    assert_eq!(
        &body[body.len() - 18..],
        &[
            88, 0, 104, 0, 10, 0, 0, 0, 0xc0, 0xf1, 0xc3, 0xb2, 0xb5, 0xc4, 0xce, 0xa2, 0xd0, 0xa6
        ]
    );
    let count = u16::from_le_bytes(body[..2].try_into().unwrap());
    assert_eq!(count, 89);
    let mut tail = &body[2..];
    for index in 0..count {
        assert!(tail.len() >= 8);
        assert_eq!(u16::from_le_bytes(tail[..2].try_into().unwrap()), index);
        let len = u32::from_le_bytes(tail[4..8].try_into().unwrap()) as usize;
        assert!(tail.len() >= 8 + len);
        tail = &tail[8 + len..];
    }
    assert!(tail.is_empty());
}

#[test]
fn role_second_notices_and_account_flags_are_separate_explicit_observations() {
    assert_eq!(INFORM_NOTICES426_KEY.class, 0);
    assert_eq!(INFORM_NOTICES426_KEY.opcode, 426);
    assert_eq!(ACCOUNT_TUTORIAL715_KEY.class, 0);
    assert_eq!(ACCOUNT_TUTORIAL715_KEY.opcode, 715);
    assert_eq!(
        PreparedInformNotices426::new(None),
        Err(NativeSelectionListError::Unobserved)
    );
    assert_eq!(
        PreparedAccountTutorial715::new(None),
        Err(NativeSelectionListError::Unobserved)
    );
    assert_eq!(
        PreparedInformNotices426::new(Some(&[]))
            .unwrap()
            .encode_body(),
        vec![0]
    );
    assert_eq!(
        PreparedAccountTutorial715::new(Some(&[]))
            .unwrap()
            .encode_body(),
        vec![0]
    );
    let notices = PreparedInformNotices426::new(Some(&[254, 3, 0, 3, 99])).unwrap();
    assert_eq!(notices.ids(), &[0, 3, 99, 254]);
    assert_eq!(notices.encode_body(), vec![4, 0, 3, 99, 254]);
    let flags = PreparedAccountTutorial715::new(Some(&[15, 1, 0, 15])).unwrap();
    assert_eq!(flags.flags(), &[0, 1, 15]);
    assert_eq!(flags.encode_body(), vec![3, 0, 1, 15]);
    assert_eq!(
        PreparedInformNotices426::new(Some(&[255])),
        Err(NativeSelectionListError::InvalidValue)
    );
    assert_eq!(
        PreparedAccountTutorial715::new(Some(&[16])),
        Err(NativeSelectionListError::InvalidValue)
    );
    let all_notices: Vec<u8> = (0..=254).rev().collect();
    let max = PreparedInformNotices426::new(Some(&all_notices))
        .unwrap()
        .encode_body();
    assert_eq!(max.len(), 256);
    assert_eq!(max[0], 255);
    assert_eq!(&max[1..], &(0..=254).collect::<Vec<u8>>());
    let all_flags: Vec<u8> = (0..=15).rev().collect();
    let full = PreparedAccountTutorial715::new(Some(&all_flags))
        .unwrap()
        .encode_body();
    assert_eq!(full[0], 16);
    assert_eq!(&full[1..], &(0..=15).collect::<Vec<u8>>());
}
