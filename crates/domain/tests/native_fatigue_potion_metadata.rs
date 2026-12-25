use dof100_domain::native_fatigue_potion_metadata::{
    ORIGINAL_FATIGUE_SHOP_TEMPLATES, OriginalFatiguePotionClassification,
    OriginalFatiguePotionMetadata, original_fatigue_potion_classification,
    original_fatigue_potion_metadata, original_fatigue_potion_templates,
};

fn fingerprint(words: impl IntoIterator<Item = u32>) -> u64 {
    words
        .into_iter()
        .flat_map(u32::to_le_bytes)
        .fold(0xcbf29ce484222325, |hash, byte| {
            (hash ^ u64::from(byte)).wrapping_mul(0x100000001b3)
        })
}

#[test]
fn original_available_and_source_tables_are_complete() {
    let rows: Vec<_> = original_fatigue_potion_metadata().collect();
    let sources = original_fatigue_potion_templates();
    assert_eq!(rows.len(), 33);
    assert_eq!(sources.len(), 354);
    assert!(sources.windows(2).all(|pair| pair[0] < pair[1]));
    assert!(
        rows.windows(2)
            .all(|pair| pair[0].template < pair[1].template)
    );
    assert_eq!(fingerprint(sources.iter().copied()), 0xe5e5e0917073957e);
    assert_eq!(
        fingerprint(rows.iter().flat_map(|row| [
            row.template,
            row.amount,
            row.daily_raw,
            row.cooldown_ms,
            row.min_level,
            row.max_level,
            row.below_raw
        ])),
        0x03ad51c182911384
    );
    for row in rows {
        assert!(sources.binary_search(&row.template).is_ok());
        assert_eq!(
            original_fatigue_potion_classification(row.template),
            OriginalFatiguePotionClassification::Catalogued(row)
        );
    }
}

#[test]
fn numeric_restrictions_preserve_raw_zero_and_milliseconds() {
    for (template, amount, daily_raw, cooldown_ms, min_level, max_level, below_raw) in [
        (416, 50, 3, 1000, 1, 100, 106),
        (8132, 20, 0, 86400000, 1, 100, 0),
        (490012301, 50, 1, 0, 1, 30, 0),
        (490007911, 50, 0, 0, 50, 100, 0),
        (490000031, 156, 1, 10000, 1, 100, 0),
    ] {
        assert_eq!(
            original_fatigue_potion_classification(template),
            OriginalFatiguePotionClassification::Catalogued(OriginalFatiguePotionMetadata {
                template,
                amount,
                daily_raw,
                cooldown_ms,
                min_level,
                max_level,
                below_raw
            })
        );
    }
}

#[test]
fn shop_source_classification_is_not_a_consumption_limit() {
    assert_eq!(
        ORIGINAL_FATIGUE_SHOP_TEMPLATES,
        [490706432, 490706433, 490709073]
    );
    for (template, expected) in ORIGINAL_FATIGUE_SHOP_TEMPLATES
        .into_iter()
        .zip([10, 30, 50])
    {
        let OriginalFatiguePotionClassification::Catalogued(row) =
            original_fatigue_potion_classification(template)
        else {
            panic!("shop source requires numeric row")
        };
        assert_eq!(row.amount, expected);
        assert_eq!(row.daily_raw, 0);
    }
}

#[test]
fn source_only_and_unknown_never_invent_a_numeric_record() {
    for template in [7456, 7518, 10164964, 490710652] {
        assert_eq!(
            original_fatigue_potion_classification(template),
            OriginalFatiguePotionClassification::SourceOnly
        );
    }
    for template in [0, 24, 3033, u32::MAX] {
        assert_eq!(
            original_fatigue_potion_classification(template),
            OriginalFatiguePotionClassification::Unknown
        );
    }
    let source_only = original_fatigue_potion_templates()
        .iter()
        .filter(|&&id| {
            original_fatigue_potion_classification(id)
                == OriginalFatiguePotionClassification::SourceOnly
        })
        .count();
    assert_eq!(source_only, 321);
}
