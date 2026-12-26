use dof100_domain::native_worn_craft_display::{
    ObservedSocketColor, ObservedSocketFameSubtotal, observed_socket_fame_subtotal,
};

fn stone<'a>(occupancy_marker: u32, colors: Option<&'a [&'a str]>) -> ObservedSocketColor<'a> {
    ObservedSocketColor {
        occupancy_marker,
        colors,
    }
}

fn result(subtotal: u32, missing: bool) -> Option<ObservedSocketFameSubtotal> {
    Some(ObservedSocketFameSubtotal { subtotal, missing })
}

#[test]
fn empty_markers_ignore_even_missing_or_conflicting_color_metadata() {
    let stones = [stone(0, Some(&["other"])), stone(u32::MAX, None)];
    assert_eq!(
        observed_socket_fame_subtotal(None, &stones, false),
        result(0, false)
    );
    assert_eq!(
        observed_socket_fame_subtotal(Some(&["R"]), &stones, true),
        result(0, true)
    );
    assert_eq!(
        observed_socket_fame_subtotal(None, &[], false),
        result(0, false)
    );
}

#[test]
fn missing_or_wrong_length_layout_marks_only_an_occupied_observation() {
    let stones = [stone(1, Some(&["R"])), stone(0, None)];
    assert_eq!(
        observed_socket_fame_subtotal(None, &stones, false),
        result(0, true)
    );
    assert_eq!(
        observed_socket_fame_subtotal(Some(&["R"]), &stones, false),
        result(0, true)
    );
    assert_eq!(
        observed_socket_fame_subtotal(Some(&["R", "B", "G"]), &stones, false),
        result(0, true)
    );
}

#[test]
fn original_compatible_and_universal_colors_add_twenty_once_per_socket() {
    let stones = [
        stone(1, Some(&["R"])),
        stone(2, Some(&["[M socket]"])),
        stone(3, Some(&["G", "[M socket]"])),
        stone(4, Some(&["r"])),
        stone(5, None),
        stone(6, Some(&[])),
        stone(0, Some(&["incorrect"])),
        stone(u32::MAX, None),
    ];
    let holes = ["R", "B", "G", "R", "G", "B", "R", "G"];
    assert_eq!(
        observed_socket_fame_subtotal(Some(&holes), &stones, false),
        result(60, true)
    );
}

#[test]
fn missing_flag_is_preserved_without_losing_compatible_subtotal() {
    let stones = [stone(1, Some(&["R"])), stone(2, Some(&["[M socket]"]))];
    let holes = ["R", "G"];
    assert_eq!(
        observed_socket_fame_subtotal(Some(&holes), &stones, false),
        result(40, false)
    );
    assert_eq!(
        observed_socket_fame_subtotal(Some(&holes), &stones, true),
        result(40, true)
    );
    let stones = [stone(1, Some(&["[m socket]"]))];
    assert_eq!(
        observed_socket_fame_subtotal(Some(&["R"]), &stones, false),
        result(0, true)
    );
}
