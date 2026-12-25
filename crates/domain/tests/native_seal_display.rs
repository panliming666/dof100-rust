use dof100_domain::native_seal_display::{
    ObservedSealRecord, SealDisplayAttribute, SealDisplayError, observe_seal_display,
};

fn record<'a>(
    count: i32,
    ids: &'a [i32],
    first_weights: &'a [i32],
    second_weights: &'a [i32],
) -> ObservedSealRecord<'a> {
    ObservedSealRecord::Recorded {
        count,
        ids,
        first_weights,
        second_weights,
    }
}

#[test]
fn original_three_arrays_preserve_exact_correspondence_and_order() {
    let ids = [0, 22, 255];
    let first = [255, 41, 0];
    let second = [7, 0, 122];
    let expected = [
        SealDisplayAttribute {
            id: 0,
            first_weight: 255,
            second_weight: 7,
        },
        SealDisplayAttribute {
            id: 22,
            first_weight: 41,
            second_weight: 0,
        },
        SealDisplayAttribute {
            id: 255,
            first_weight: 0,
            second_weight: 122,
        },
    ];
    for count in 1..=3 {
        let input = record(
            count as i32,
            &ids[..count],
            &first[..count],
            &second[..count],
        );
        let display = observe_seal_display(Some(input)).unwrap().unwrap();
        assert_eq!(display.attributes(), &expected[..count]);
    }
    assert_eq!(ids, [0, 22, 255]);
    assert_eq!(first, [255, 41, 0]);
    assert_eq!(second, [7, 0, 122]);
}

#[test]
fn unknown_and_malformed_source_observations_never_produce_an_override() {
    use SealDisplayError as E;
    assert_eq!(observe_seal_display(None), Err(E::UnknownRecord));
    assert_eq!(
        observe_seal_display(Some(ObservedSealRecord::KnownAbsent)),
        Ok(None)
    );
    for count in [i32::MIN, 0, 4, 255, i32::MAX] {
        assert_eq!(
            observe_seal_display(Some(record(count, &[], &[], &[]))),
            Err(E::InvalidCount)
        );
    }
    for input in [
        record(1, &[], &[1], &[1]),
        record(1, &[1], &[], &[1]),
        record(1, &[1], &[1], &[]),
        record(2, &[1, 2], &[1, 2], &[1]),
        record(3, &[0, 1, 2, 3], &[0, 1, 2], &[0, 1, 2]),
    ] {
        assert_eq!(observe_seal_display(Some(input)), Err(E::InvalidShape));
    }
    for invalid in [i32::MIN, -1, 256, i32::MAX] {
        for input in [
            record(1, &[invalid], &[1], &[1]),
            record(1, &[1], &[invalid], &[1]),
            record(1, &[1], &[1], &[invalid]),
        ] {
            assert_eq!(observe_seal_display(Some(input)), Err(E::OutsideByteRange));
        }
    }
}
