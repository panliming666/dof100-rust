use dof100_domain::native_worn_craft_display::{
    ObservedWornCraftDisplay, ObservedWornCraftFields, WornCraftDisplay, WornCraftDisplayError,
    WornCraftDisplayFields, WornCraftDisplaySource, observe_worn_craft_display,
};

const ITEM: u32 = 101010912;
const TEMPLATE: WornCraftDisplayFields = WornCraftDisplayFields {
    upgrade: 3,
    type_marker: 2,
    value: 7,
};

fn observation(craft: ObservedWornCraftFields) -> ObservedWornCraftDisplay {
    ObservedWornCraftDisplay {
        item_template: Some(ITEM),
        template_fields: Some(TEMPLATE),
        craft: Some(craft),
    }
}

fn record(
    item_template: i64,
    upgrade: i32,
    raw_type: i32,
    raw_value: i32,
) -> ObservedWornCraftFields {
    ObservedWornCraftFields::Recorded {
        item_template,
        upgrade,
        raw_type,
        raw_value,
    }
}

fn fields(upgrade: u8, type_marker: u8, value: u16) -> WornCraftDisplayFields {
    WornCraftDisplayFields {
        upgrade,
        type_marker,
        value,
    }
}

#[test]
fn source_three_fields_preserve_template_or_project_matching_observation() {
    use WornCraftDisplaySource as S;
    let id = i64::from(ITEM);
    for (craft, display_fields, source) in [
        (ObservedWornCraftFields::KnownAbsent, TEMPLATE, S::Template),
        (record(id + 1, 9, 128, 30), TEMPLATE, S::Template),
        (record(id, 0, 0, 0), fields(0, 0, 0), S::MatchingRecord),
        (
            record(id, 255, 127, 65_535),
            fields(255, 127, 65_535),
            S::MatchingRecord,
        ),
        (record(id, 7, 128, 7), fields(7, 128, 0), S::MatchingRecord),
        (
            record(id, 7, i32::MAX, i32::MIN),
            fields(7, 128, 0),
            S::MatchingRecord,
        ),
        (
            record(id, 7, 255, i32::MAX),
            fields(7, 128, 0),
            S::MatchingRecord,
        ),
    ] {
        let observed = observation(craft);
        assert_eq!(
            observe_worn_craft_display(observed),
            Ok(WornCraftDisplay {
                item_template: ITEM,
                template_fields: TEMPLATE,
                display_fields,
                source,
            })
        );
        assert_eq!(observed.template_fields, Some(TEMPLATE));
        assert_eq!(observed.craft, Some(craft));
    }
}

#[test]
fn unknown_and_visible_width_rejections_do_not_generate_a_display() {
    use WornCraftDisplayError as E;
    let known = observation(ObservedWornCraftFields::KnownAbsent);
    assert_eq!(
        observe_worn_craft_display(ObservedWornCraftDisplay {
            item_template: None,
            ..known
        }),
        Err(E::UnknownTemplate)
    );
    assert_eq!(
        observe_worn_craft_display(ObservedWornCraftDisplay {
            item_template: Some(0),
            ..known
        }),
        Err(E::InvalidTemplate)
    );
    assert_eq!(
        observe_worn_craft_display(ObservedWornCraftDisplay {
            template_fields: None,
            ..known
        }),
        Err(E::UnknownTemplateFields)
    );
    assert_eq!(
        observe_worn_craft_display(ObservedWornCraftDisplay {
            craft: None,
            ..known
        }),
        Err(E::UnknownCraftObservation)
    );
    let id = i64::from(ITEM);
    for invalid in [i32::MIN, -1, 256, i32::MAX] {
        assert_eq!(
            observe_worn_craft_display(observation(record(id, invalid, 0, 0))),
            Err(E::InvalidUpgrade)
        );
    }
    for invalid in [i32::MIN, -1] {
        assert_eq!(
            observe_worn_craft_display(observation(record(id, 0, invalid, 0))),
            Err(E::InvalidType)
        );
    }
    for invalid in [i32::MIN, -1, 65_536, i32::MAX] {
        assert_eq!(
            observe_worn_craft_display(observation(record(id, 0, 127, invalid))),
            Err(E::InvalidVisibleValue)
        );
    }
}
