use dof100_domain::native_worn_quality_display::{
    ObservedCraftQuality, ObservedWornQuality, QualityDisplaySource, WornQualityDisplay,
    WornQualityDisplayError, observe_worn_quality_display,
};

const ITEM: u32 = 101010912;

fn observed(template_quality: u32, craft: ObservedCraftQuality) -> ObservedWornQuality {
    ObservedWornQuality {
        item_template: Some(ITEM),
        template_quality: Some(template_quality),
        craft: Some(craft),
    }
}

fn record(item_template: i64, quality: u32) -> ObservedCraftQuality {
    ObservedCraftQuality::Recorded {
        item_template,
        quality,
    }
}

#[test]
fn source_quality_override_requires_matching_template_and_positive_record() {
    for (craft, display, source) in [
        (
            ObservedCraftQuality::KnownAbsent,
            7,
            QualityDisplaySource::Template,
        ),
        (
            record(i64::from(ITEM), 0),
            7,
            QualityDisplaySource::Template,
        ),
        (
            record(i64::from(ITEM) + 1, 10),
            7,
            QualityDisplaySource::Template,
        ),
        (
            record(i64::MIN, u32::MAX),
            7,
            QualityDisplaySource::Template,
        ),
        (
            record(i64::from(ITEM), 1),
            1,
            QualityDisplaySource::MatchingNonzeroRecord,
        ),
        (
            record(i64::from(ITEM), u32::MAX),
            u32::MAX,
            QualityDisplaySource::MatchingNonzeroRecord,
        ),
    ] {
        let input = observed(7, craft);
        assert_eq!(
            observe_worn_quality_display(input),
            Ok(WornQualityDisplay {
                item_template: ITEM,
                template_quality: 7,
                displayed_quality: display,
                source,
            })
        );
        assert_eq!(input.template_quality, Some(7));
        assert_eq!(input.craft, Some(craft));
    }
}

#[test]
fn explicit_zero_and_unknown_source_fields_stay_distinct() {
    let known = observed(0, ObservedCraftQuality::KnownAbsent);
    assert_eq!(
        observe_worn_quality_display(known)
            .unwrap()
            .displayed_quality,
        0
    );
    assert_eq!(
        observe_worn_quality_display(observed(u32::MAX, ObservedCraftQuality::KnownAbsent))
            .unwrap()
            .displayed_quality,
        u32::MAX
    );
    assert_eq!(
        observe_worn_quality_display(ObservedWornQuality {
            item_template: None,
            ..known
        }),
        Err(WornQualityDisplayError::UnknownTemplate)
    );
    assert_eq!(
        observe_worn_quality_display(ObservedWornQuality {
            item_template: Some(0),
            ..known
        }),
        Err(WornQualityDisplayError::InvalidTemplate)
    );
    assert_eq!(
        observe_worn_quality_display(ObservedWornQuality {
            template_quality: None,
            ..known
        }),
        Err(WornQualityDisplayError::UnknownTemplateQuality)
    );
    assert_eq!(
        observe_worn_quality_display(ObservedWornQuality {
            craft: None,
            ..known
        }),
        Err(WornQualityDisplayError::UnknownCraftObservation)
    );
    let max_item = ObservedWornQuality {
        item_template: Some(u32::MAX),
        template_quality: Some(0),
        craft: Some(record(i64::from(u32::MAX), 1)),
    };
    assert_eq!(
        observe_worn_quality_display(max_item)
            .unwrap()
            .displayed_quality,
        1
    );
}
