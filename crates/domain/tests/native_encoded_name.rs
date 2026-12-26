use dof100_domain::native_encoded_name::{
    NativeEncodedNameError, NativeEncodedRoleName, VERIFIED_NATIVE_NAME_PROFILE_ID,
    VerifiedNativeNameProfile,
};

type ByteOracleCase = (
    &'static str,
    &'static [u8],
    usize,
    i32,
    bool,
    &'static [u32],
);
type PairOracleCase = (&'static str, &'static [u8], &'static [u8], bool, bool, bool);

fn profile() -> VerifiedNativeNameProfile {
    VerifiedNativeNameProfile::require(VERIFIED_NATIVE_NAME_PROFILE_ID).unwrap()
}

#[test]
fn finite_actual_cn100_name_oracle_38_byte_cases() {
    // Actual C# job159663477981; offsets belong to that harness, not a new wire parser.
    let cases: &[ByteOracleCase] = &[
        ("empty", &[], 0, 0, false, &[]),
        ("ascii-one", &[0x41], 0, 1, true, &[0x0041]),
        (
            "ascii-twelve",
            &[
                0x41, 0x62, 0x43, 0x64, 0x31, 0x32, 0x33, 0x34, 0x78, 0x79, 0x5a, 0x39,
            ],
            0,
            12,
            true,
            &[
                0x0041, 0x0062, 0x0043, 0x0064, 0x0031, 0x0032, 0x0033, 0x0034, 0x0078, 0x0079,
                0x005a, 0x0039,
            ],
        ),
        (
            "ascii-thirteen",
            &[
                0x41, 0x62, 0x43, 0x64, 0x31, 0x32, 0x33, 0x34, 0x78, 0x79, 0x5a, 0x39, 0x30,
            ],
            0,
            13,
            false,
            &[],
        ),
        (
            "six-gbk-han",
            &[
                0xbd, 0xc7, 0xc9, 0xab, 0xc3, 0xfb, 0xb3, 0xc6, 0xb2, 0xe2, 0xca, 0xd4,
            ],
            0,
            12,
            true,
            &[0x89d2, 0x8272, 0x540d, 0x79f0, 0x6d4b, 0x8bd5],
        ),
        (
            "seven-gbk-han",
            &[
                0xbd, 0xc7, 0xc9, 0xab, 0xc3, 0xfb, 0xb3, 0xc6, 0xb2, 0xe2, 0xca, 0xd4, 0xbc, 0xd7,
            ],
            0,
            14,
            false,
            &[],
        ),
        (
            "supplementary-cjk-one",
            &[0x95, 0x32, 0x82, 0x36],
            0,
            4,
            true,
            &[0x20000],
        ),
        (
            "supplementary-cjk-three",
            &[
                0x95, 0x32, 0x82, 0x36, 0x95, 0x32, 0x82, 0x36, 0x95, 0x32, 0x82, 0x36,
            ],
            0,
            12,
            true,
            &[0x20000, 0x20000, 0x20000],
        ),
        (
            "supplementary-cjk-four",
            &[
                0x95, 0x32, 0x82, 0x36, 0x95, 0x32, 0x82, 0x36, 0x95, 0x32, 0x82, 0x36, 0x95, 0x32,
                0x82, 0x36,
            ],
            0,
            16,
            false,
            &[],
        ),
        (
            "mixed-han-twelve",
            &[
                0xbc, 0xd7, 0x95, 0x32, 0x82, 0x36, 0xd2, 0xd2, 0x95, 0x32, 0x82, 0x36,
            ],
            0,
            12,
            true,
            &[0x7532, 0x20000, 0x4e59, 0x20000],
        ),
        (
            "mixed-han-thirteen",
            &[
                0xbc, 0xd7, 0x95, 0x32, 0x82, 0x36, 0xd2, 0xd2, 0x95, 0x32, 0x82, 0x36, 0x41,
            ],
            0,
            13,
            false,
            &[],
        ),
        (
            "leading-trailing-ascii-space",
            &[0x20, 0x41, 0x20],
            0,
            3,
            true,
            &[0x0020, 0x0041, 0x0020],
        ),
        (
            "embedded-ascii-space",
            &[0xbc, 0xd7, 0x20, 0x41, 0x20, 0xd2, 0xd2],
            0,
            7,
            true,
            &[0x7532, 0x0020, 0x0041, 0x0020, 0x4e59],
        ),
        (
            "only-ascii-space",
            &[0x20, 0x20],
            0,
            2,
            false,
            &[0x0020, 0x0020],
        ),
        (
            "only-ideographic-space",
            &[0xa1, 0xa1],
            0,
            2,
            false,
            &[0x3000],
        ),
        (
            "embedded-ideographic-space",
            &[0xbc, 0xd7, 0xa1, 0xa1, 0xd2, 0xd2],
            0,
            6,
            true,
            &[0x7532, 0x3000, 0x4e59],
        ),
        (
            "nul-control",
            &[0xbc, 0xd7, 0x00, 0xd2, 0xd2],
            0,
            5,
            false,
            &[0x7532, 0x0000, 0x4e59],
        ),
        ("tab-control", &[0x09, 0x41], 0, 2, false, &[0x0009, 0x0041]),
        ("del-control", &[0x41, 0x7f], 0, 2, false, &[0x0041, 0x007f]),
        (
            "c1-control",
            &[0xbc, 0xd7, 0x81, 0x30, 0x81, 0x35, 0xd2, 0xd2],
            0,
            8,
            false,
            &[0x7532, 0x0085, 0x4e59],
        ),
        (
            "fullwidth-latin",
            &[0xa3, 0xc1, 0xa3, 0xe2],
            0,
            4,
            true,
            &[0xff21, 0xff42],
        ),
        ("precomposed-latin", &[0xa8, 0xa6], 0, 2, true, &[0x00e9]),
        (
            "decomposed-latin",
            &[0x65, 0x81, 0x30, 0xbc, 0x37],
            0,
            5,
            true,
            &[0x0065, 0x0301],
        ),
        ("euro-scalar", &[0xa2, 0xe3], 0, 2, true, &[0x20ac]),
        (
            "format-bom",
            &[0x84, 0x31, 0x95, 0x33],
            0,
            4,
            true,
            &[0xfeff],
        ),
        (
            "zero-width-format",
            &[0x81, 0x36, 0xa4, 0x37],
            0,
            4,
            true,
            &[0x200b],
        ),
        (
            "replacement-scalar",
            &[0x84, 0x31, 0xa4, 0x37],
            0,
            4,
            true,
            &[0xfffd],
        ),
        ("malformed-lone-lead", &[0x81], 0, 1, false, &[0x003f]),
        (
            "malformed-truncated-four",
            &[0x81, 0x30, 0x81],
            0,
            3,
            false,
            &[0x003f, 0x003f],
        ),
        (
            "malformed-invalid-trail",
            &[0x81, 0x7f],
            0,
            2,
            false,
            &[0x003f, 0x007f],
        ),
        (
            "malformed-invalid-third",
            &[0x81, 0x30, 0x80, 0x30],
            0,
            4,
            false,
            &[0x003f, 0x0030, 0x003f, 0x0030],
        ),
        ("single-80-runtime", &[0x80], 0, 1, false, &[0x003f]),
        ("single-ff-runtime", &[0xff], 0, 1, false, &[0x003f]),
        ("double-a140-runtime", &[0xa1, 0x40], 0, 2, true, &[0xe4c6]),
        (
            "four-81308130-runtime",
            &[0x81, 0x30, 0x81, 0x30],
            0,
            4,
            false,
            &[0x0080],
        ),
        (
            "framed-segment-exact",
            &[0xff, 0x00, 0xbc, 0xd7, 0x41, 0xff],
            2,
            3,
            true,
            &[0x7532, 0x0041],
        ),
        (
            "framed-segment-too-long",
            &[0xff, 0x00, 0xbc, 0xd7, 0x41, 0xff],
            2,
            6,
            false,
            &[],
        ),
        (
            "negative-size",
            &[0xff, 0x00, 0xbc, 0xd7, 0x41, 0xff],
            2,
            -1,
            false,
            &[],
        ),
    ];
    assert_eq!(cases.len(), 38);
    for &(label, body, offset, size, accepted, decoded_scalars) in cases {
        let segment = usize::try_from(size)
            .ok()
            .and_then(|size| offset.checked_add(size))
            .and_then(|end| body.get(offset..end));
        let result = segment.and_then(|raw| NativeEncodedRoleName::new(profile(), raw).ok());
        assert_eq!(result.is_some(), accepted, "{label}");
        if let Some(name) = result {
            assert_eq!(name.raw(), segment.unwrap(), "{label}");
            assert_eq!(
                name.decoded().chars().map(u32::from).collect::<Vec<_>>(),
                decoded_scalars,
                "{label}"
            );
        }
    }
}

#[test]
fn finite_actual_cn100_name_oracle_21_ordinal_pairs() {
    let pairs: &[PairOracleCase] = &[
        (
            "ascii-case",
            &[0x41, 0x62, 0x43],
            &[0x61, 0x42, 0x63],
            true,
            true,
            true,
        ),
        (
            "han-identical",
            &[0xbd, 0xc7, 0xc9, 0xab, 0xbc, 0xd7],
            &[0xbd, 0xc7, 0xc9, 0xab, 0xbc, 0xd7],
            true,
            true,
            true,
        ),
        (
            "han-distinct",
            &[0xbd, 0xc7, 0xc9, 0xab, 0xbc, 0xd7],
            &[0xbd, 0xc7, 0xc9, 0xab, 0xd2, 0xd2],
            true,
            true,
            false,
        ),
        (
            "space-prefix-distinct",
            &[0x20, 0x41],
            &[0x41],
            true,
            true,
            false,
        ),
        (
            "space-suffix-distinct",
            &[0x41, 0x20],
            &[0x41],
            true,
            true,
            false,
        ),
        (
            "spacing-preserved",
            &[0x20, 0x41, 0x20],
            &[0x20, 0x61, 0x20],
            true,
            true,
            true,
        ),
        (
            "fullwidth-vs-ascii",
            &[0xa3, 0xc1],
            &[0x41],
            true,
            true,
            false,
        ),
        (
            "canonical-normalization-not-applied",
            &[0xa8, 0xa6],
            &[0x65, 0x81, 0x30, 0xbc, 0x37],
            true,
            true,
            false,
        ),
        (
            "sharp-s-not-expanded",
            &[0x81, 0x30, 0x89, 0x38],
            &[0x53, 0x53],
            true,
            true,
            false,
        ),
        (
            "supplementary-cjk-identical",
            &[0x95, 0x32, 0x82, 0x36],
            &[0x95, 0x32, 0x82, 0x36],
            true,
            true,
            true,
        ),
        (
            "supplementary-cjk-distinct",
            &[0x95, 0x32, 0x82, 0x36],
            &[0x95, 0x32, 0x82, 0x37],
            true,
            true,
            false,
        ),
        (
            "fullwidth-case-runtime",
            &[0xa3, 0xc1],
            &[0xa3, 0xe1],
            true,
            true,
            true,
        ),
        (
            "accent-case-runtime",
            &[0xa8, 0xa6],
            &[0x81, 0x30, 0x87, 0x37],
            true,
            true,
            true,
        ),
        (
            "sharp-s-capital-runtime",
            &[0x81, 0x30, 0x89, 0x38],
            &[0x81, 0x35, 0xfe, 0x32],
            true,
            true,
            false,
        ),
        (
            "latin-i-dotless-runtime",
            &[0x49],
            &[0x81, 0x30, 0x90, 0x33],
            true,
            true,
            false,
        ),
        (
            "latin-i-dotted-runtime",
            &[0x69],
            &[0x81, 0x30, 0x90, 0x32],
            true,
            true,
            false,
        ),
        (
            "greek-sigma-runtime",
            &[0xa6, 0xb2],
            &[0xa6, 0xd2],
            true,
            true,
            true,
        ),
        (
            "greek-final-sigma-runtime",
            &[0x81, 0x30, 0xcb, 0x39],
            &[0xa6, 0xd2],
            true,
            true,
            true,
        ),
        (
            "kelvin-runtime",
            &[0x4b],
            &[0x81, 0x36, 0xbf, 0x32],
            true,
            true,
            false,
        ),
        (
            "long-s-runtime",
            &[0x53],
            &[0x81, 0x30, 0x97, 0x37],
            true,
            true,
            false,
        ),
        (
            "deseret-supplementary-case-runtime",
            &[0x90, 0x30, 0xe7, 0x34],
            &[0x90, 0x30, 0xeb, 0x34],
            true,
            true,
            true,
        ),
    ];
    assert_eq!(pairs.len(), 21);
    for &(label, left, right, left_valid, right_valid, equal) in pairs {
        let a = NativeEncodedRoleName::new(profile(), left);
        let b = NativeEncodedRoleName::new(profile(), right);
        assert_eq!(a.is_ok(), left_valid, "{label}");
        assert_eq!(b.is_ok(), right_valid, "{label}");
        if let (Ok(a), Ok(b)) = (a, b) {
            assert_eq!(a.ordinal_ignore_case_eq(&b), equal, "{label}");
            assert_eq!(a.comparison_key() == b.comparison_key(), equal, "{label}");
        }
    }
}

#[test]
fn pinned_profile_and_no_normalization() {
    use NativeEncodedNameError as E;
    assert_eq!(
        VerifiedNativeNameProfile::require("windows-nls"),
        Err(E::UnsupportedProfile)
    );
    assert_eq!(
        VerifiedNativeNameProfile::require("nnc1-dotnet-other"),
        Err(E::UnsupportedProfile)
    );
    let plain = NativeEncodedRoleName::new(profile(), b" A ").unwrap();
    let lower = NativeEncodedRoleName::new(profile(), b" a ").unwrap();
    assert_ne!(plain, lower);
    assert!(plain.ordinal_ignore_case_eq(&lower));
    assert_eq!(plain.decoded(), " A ");
    for text in [" A ", "角色名", "𠀀", "\u{fffd}", "İıſ", "😀ABC"] {
        let encoded = NativeEncodedRoleName::from_decoded(profile(), text).unwrap();
        assert_eq!(encoded.decoded(), text);
        assert_eq!(
            NativeEncodedRoleName::new(profile(), encoded.raw()).unwrap(),
            encoded
        );
    }
    assert_eq!(
        NativeEncodedRoleName::from_decoded(profile(), "角色名字超过长度"),
        Err(E::InvalidLength)
    );
    assert_eq!(plain.profile().id(), VERIFIED_NATIVE_NAME_PROFILE_ID);
    assert_eq!(
        NativeEncodedRoleName::new(profile(), b""),
        Err(E::InvalidLength)
    );
    assert_eq!(
        NativeEncodedRoleName::new(profile(), b"abcdefghijklm"),
        Err(E::InvalidLength)
    );
    assert_eq!(
        NativeEncodedRoleName::new(profile(), &[0x81]),
        Err(E::NonCanonicalEncoding)
    );
    assert_eq!(
        NativeEncodedRoleName::new(profile(), &[0xff]),
        Err(E::NonCanonicalEncoding)
    );
    assert_eq!(
        NativeEncodedRoleName::new(profile(), &[0x81, 0x30, 0x81, 0x35]),
        Err(E::Control)
    );
    assert_eq!(
        NativeEncodedRoleName::new(profile(), &[0xa1, 0xa1]),
        Err(E::Blank)
    );
    // U+FFFD is a valid canonical codepoint; malformed data is not replaced by it.
    assert_eq!(
        NativeEncodedRoleName::new(profile(), &[0x84, 0x31, 0xa4, 0x37])
            .unwrap()
            .decoded(),
        "\u{fffd}"
    );
}
