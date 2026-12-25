use dof100_wire::{NativeBaseStatsError, NativeOriginalBaseStats};

// Independently calculated from the fixed C# source rows and field offsets.
// These are source-derived goldens, not captured game messages.
const SOURCE_GOLDENS: [(u8, u8, &str); 16] = [
    (
        9,
        1,
        "502d00007c2e00004b004b002d002d0000000000c80038ff000000000000000000000000000000000000000000000000000000000000000000000000005307000000f40134210000102710277017cc1020a107006400000000000000",
    ),
    (
        9,
        2,
        "122f0000762f00007b007b005700570000000000c80038ff000000000000000000000000000000000000000000000000000000000000000000000000b85e070000000d0234210000102710277f17cc1020a107006400000000000000",
    ),
    (
        9,
        5,
        "58340000643200000b010b01d500d50000000000c80038ff000000000000000000000000000000000000000000000000000000000000000000000000e0810700000058023421000010271027ac17cc1020a107006400000000000000",
    ),
    (
        9,
        100,
        "56db00002a8f0000db12db126b106b1000000000c80038ff00000000000000000000000000000000000000000000000000000000000000000000000028db0b0000009f0b34210000102710273d1dcc1020a107006400000000000000",
    ),
    (
        10,
        1,
        "f82a0000d43000002d002d004b004b000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000203005000000200308200000102710278813ac0d20a107006400000000000000",
    ),
    (
        10,
        2,
        "562c000032320000550055007d007d000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000e43905000000480308200000102710279213ac0d20a107006400000000000000",
    ),
    (
        10,
        5,
        "703000004c360000cd00cd00130113010000000000000000000000000000000000000000000000000000000000000000000000000000000000000000305705000000c0030820000010271027b013ac0d20a107006400000000000000",
    ),
    (
        10,
        100,
        "52b200002eb80000a50fa50fa113a1130000000000000000000000000000000000000000000000000000000000000000000000000000000000000000ecf608000000981208200000102710276617ac0d20a107006400000000000000",
    ),
    (
        0,
        1,
        "502d00007c2e00004b004b002d002d0000000000c80038ff000000000000000000000000000000000000000000000000000000000000000000000000005307000000f401342100003421581b7017cc1020a107006400000000000000",
    ),
    (
        0,
        2,
        "122f0000762f00007b007b005700570000000000c80038ff000000000000000000000000000000000000000000000000000000000000000000000000b85e070000000d02342100003421581b7f17cc1020a107006400000000000000",
    ),
    (
        0,
        5,
        "58340000643200000b010b01d500d50000000000c80038ff000000000000000000000000000000000000000000000000000000000000000000000000e081070000005802342100003421581bac17cc1020a107006400000000000000",
    ),
    (
        0,
        100,
        "56db00002a8f0000db12db126b106b1000000000c80038ff00000000000000000000000000000000000000000000000000000000000000000000000028db0b0000009f0b342100003421581b3d1dcc1020a107006400000000000000",
    ),
    (
        11,
        1,
        "ec2c0000e02e0000460046003200320000000000c80038ff000000000000000000000000000000000000000000000000000000000000000000000000d0dd06000000f401282300002823401f7017301120a107006400000000000000",
    ),
    (
        11,
        2,
        "7c2e00000c300000740074005e005e0000000000c80038ff00000000000000000000000000000000000000000000000000000000000000000000000024e9060000000d02282300002823401f7f17301120a107006400000000000000",
    ),
    (
        11,
        5,
        "2c33000090330000fe00fe00e200e20000000000c80038ff000000000000000000000000000000000000000000000000000000000000000000000000200b070000005802282300002823401fac17301120a107006400000000000000",
    ),
    (
        11,
        100,
        "9cc70000e4a20000101210123611361100000000c80038ff0000000000000000000000000000000000000000000000000000000000000000000000004c3f0b0000009f0b282300002823401f3d1d301120a107006400000000000000",
    ),
];

fn hex(input: &str) -> Vec<u8> {
    input
        .as_bytes()
        .chunks_exact(2)
        .map(|pair| u8::from_str_radix(std::str::from_utf8(pair).unwrap(), 16).unwrap())
        .collect()
}

#[test]
fn exact_current_original_base_blocks_for_all_verified_raw0_careers() {
    for (job, level, expected) in SOURCE_GOLDENS {
        let stats = NativeOriginalBaseStats::new(job, level, 0).unwrap();
        assert_eq!(stats.body().as_slice(), hex(expected));
    }
}

fn u16_at(body: &[u8], offset: usize) -> u16 {
    u16::from_le_bytes(body[offset..offset + 2].try_into().unwrap())
}

fn u32_at(body: &[u8], offset: usize) -> u32 {
    u32::from_le_bytes(body[offset..offset + 4].try_into().unwrap())
}

#[test]
fn all_legal_levels_keep_exact_tenths_and_reserved_fields() {
    for job in [0, 9, 10, 11] {
        let (hp0, mp0, hp_growth, mp_growth, load_growth, mp_regen_growth, recovery_growth) =
            match job {
                0 | 9 => (11_600, 11_900, 450, 250, 3000, 25, 15),
                10 => (11_000, 12_500, 350, 350, 2500, 40, 10),
                11 => (11_500, 12_000, 400, 300, 2900, 25, 15),
                _ => unreachable!(),
            };
        let initial = NativeOriginalBaseStats::new(job, 1, 0).unwrap();
        for level in 1..=100 {
            let stats = NativeOriginalBaseStats::new(job, level, 0).unwrap();
            let body = stats.body();
            let n = u32::from(level) - 1;
            assert_eq!(u32_at(body, 0), hp0 + hp_growth * n);
            assert_eq!(u32_at(body, 4), mp0 + mp_growth * n);
            assert_eq!(
                u32_at(body, 60),
                u32_at(initial.body(), 60) + load_growth * n
            );
            assert_eq!(
                u32::from(u16_at(body, 66)),
                u32::from(u16_at(initial.body(), 66)) + mp_regen_growth * n
            );
            assert_eq!(
                u32::from(u16_at(body, 76)),
                u32::from(u16_at(initial.body(), 76)) + recovery_growth * n
            );
            assert_eq!(&body[24..60], &[0; 36]);
            assert_eq!(&body[64..66], &[0; 2]);
            assert_eq!(&body[84..92], &[100, 0, 0, 0, 0, 0, 0, 0]);
            assert_eq!(u16_at(body, 8), u16_at(body, 10));
            assert_eq!(u16_at(body, 12), u16_at(body, 14));
            assert_eq!(&body[16..24], &initial.body()[16..24]);
            let (attack, cast) = match job {
                0 => (8500, 7000),
                11 => (9000, 8000),
                _ => (10_000, 10_000),
            };
            assert_eq!((u16_at(body, 72), u16_at(body, 74)), (attack, cast));
        }
    }
}

#[test]
fn unsupported_careers_or_levels_do_not_fallback_or_clamp() {
    for job in 0..=255 {
        if ![0, 9, 10, 11].contains(&job) {
            assert_eq!(
                NativeOriginalBaseStats::new(job, 1, 0),
                Err(NativeBaseStatsError::UnsupportedCareer)
            );
        }
    }
    for job in [0, 9, 10, 11] {
        for grow in 1..=255 {
            assert_eq!(
                NativeOriginalBaseStats::new(job, 1, grow),
                Err(NativeBaseStatsError::UnsupportedCareer)
            );
        }
        for level in [0, 101, 255] {
            assert_eq!(
                NativeOriginalBaseStats::new(job, level, 0),
                Err(NativeBaseStatsError::InvalidLevel)
            );
        }
    }
}
