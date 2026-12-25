use dof100_wire::{
    PreparedTownArea36NoSelectionRefusal, TOWN_AREA36, TOWN_AREA36_NO_SELECTION_REPLY_KEY,
    TownArea36Request, TownArea36SelectionObservation, WireError,
};

#[test]
fn ordinary_source_prefix_and_optional_direction_preserve_raw_location() {
    // Source-derived bytes for known initial/return placements, NOT
    // a captured real movement request or an authorized map transition.
    let prefix = [38, 0, 0, 0, 1, 194, 1, 234, 0];
    let nine = TownArea36Request::decode(&prefix).unwrap();
    assert_eq!(
        (nine.town(), nine.area(), nine.x(), nine.y()),
        (38, 1, 450, 234)
    );
    assert_eq!(nine.direction(), None);
    assert!(nine.uninterpreted_tail().is_empty());
    assert_eq!(nine.encode(), prefix);
    let body = [38, 0, 0, 0, 0, 141, 6, 222, 0, 5];
    let ten = TownArea36Request::decode(&body).unwrap();
    assert_eq!(
        (ten.town(), ten.area(), ten.x(), ten.y()),
        (38, 0, 1677, 222)
    );
    assert_eq!(ten.direction(), Some(5));
    assert!(ten.uninterpreted_tail().is_empty());
    assert_eq!(ten.encode(), body);
    // Some original special portal handlers read this tail. This generic
    // prefix parser intentionally preserves every raw byte without guessing.
    let mut extended = body.to_vec();
    extended.extend([7, 0, 99, 255, 42, 0, 1, 2, 3, 4]);
    let request = TownArea36Request::decode(&extended).unwrap();
    assert_eq!(request.direction(), Some(5));
    assert_eq!(request.uninterpreted_tail(), &extended[10..]);
    assert_eq!(request.encode(), extended);
}

#[test]
fn strict_request_bounds_do_not_invent_map_or_direction_policy() {
    for len in 0..9 {
        assert_eq!(
            TownArea36Request::decode(&[0; 9][..len]),
            Err(WireError::InvalidBodyLength)
        );
    }
    let raw = [255; 10];
    let max = TownArea36Request::decode(&raw).unwrap();
    assert_eq!(max.town(), u32::MAX);
    assert_eq!(max.area(), u8::MAX);
    assert_eq!((max.x(), max.y()), (u16::MAX, u16::MAX));
    assert_eq!(max.direction(), Some(u8::MAX));
    assert_eq!(max.encode(), raw);
    // Valid syntax does not authorize any such real location.
    let over = vec![0; dof100_wire::MAX_FRAME_LENGTH];
    assert_eq!(
        TownArea36Request::decode(&over),
        Err(WireError::FrameTooLarge)
    );
}

#[test]
fn explicit_no_selection_refusal_echoes_only_complete_area_prefix() {
    // Exact original no-selected-role source, not actual captured client
    // request or success. A five-byte prefix is echoed, while shorter input
    // produces entirely zero location bytes rather than partial echo.
    let known = Some(TownArea36SelectionObservation::KnownAbsent);
    let raw = [38, 0, 0, 0, 1, 194, 1, 234, 0, 5];
    for len in 0..5 {
        let prepared = PreparedTownArea36NoSelectionRefusal::new(&raw[..len], known).unwrap();
        assert_eq!(prepared.encode_body(), [0, 20, 0, 0, 0, 0, 0, 0]);
    }
    for len in 5..=raw.len() {
        let prepared = PreparedTownArea36NoSelectionRefusal::new(&raw[..len], known).unwrap();
        assert_eq!(prepared.body(), &[0, 20, 0, 38, 0, 0, 0, 1]);
    }
    for observed in [None, Some(TownArea36SelectionObservation::KnownPresent)] {
        assert_eq!(
            PreparedTownArea36NoSelectionRefusal::new(&raw, observed),
            Err(WireError::InvalidBodyValue)
        );
    }
    assert_eq!(TOWN_AREA36, 36);
    assert_eq!(TOWN_AREA36_NO_SELECTION_REPLY_KEY.class, 1);
    assert_eq!(TOWN_AREA36_NO_SELECTION_REPLY_KEY.opcode, 36);
}
