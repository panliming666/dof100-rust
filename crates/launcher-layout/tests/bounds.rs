use dof100_launcher_layout::{PlacementError, Rect, fit_bounds};

fn rect(x: i32, y: i32, width: i32, height: i32) -> Rect {
    Rect {
        x,
        y,
        width,
        height,
    }
}

#[test]
fn minimum_dimensions_without_repositioning() {
    let area = rect(0, 0, 1920, 1080);
    let current = rect(100, 200, 640, 400);
    let expected = rect(100, 200, 780, 500);
    assert_eq!(fit_bounds(area, current, false), Ok(expected));
}

#[test]
fn minimum_dimensions_centered() {
    let area = rect(0, 0, 1920, 1080);
    let current = rect(100, 200, 640, 400);
    let expected = rect(570, 290, 780, 500);
    assert_eq!(fit_bounds(area, current, true), Ok(expected));
}

#[test]
fn already_fitted_rectangle_is_preserved() {
    let area = rect(40, 80, 1920, 1080);
    let current = rect(300, 400, 1000, 700);
    assert_eq!(fit_bounds(area, current, false), Ok(current));
}

#[test]
fn small_area_overrides_minimum_dimensions() {
    let area = rect(20, 30, 640, 480);
    let current = rect(100, 200, 1000, 800);
    assert_eq!(fit_bounds(area, current, false), Ok(area));
    assert_eq!(fit_bounds(area, current, true), Ok(area));
}

#[test]
fn positive_and_negative_origins_clamp_independently() {
    let area = rect(-1920, -200, 1600, 900);
    let current = rect(-2100, 800, 1000, 700);
    let expected = rect(-1920, 0, 1000, 700);
    assert_eq!(fit_bounds(area, current, false), Ok(expected));
    let current = rect(0, -900, 1000, 700);
    let expected = rect(-1320, -200, 1000, 700);
    assert_eq!(fit_bounds(area, current, false), Ok(expected));
}

#[test]
fn negative_origin_is_used_when_centering() {
    let area = rect(-1920, -200, 1600, 900);
    let current = rect(-2100, 800, 1000, 700);
    let expected = rect(-1620, -100, 1000, 700);
    assert_eq!(fit_bounds(area, current, true), Ok(expected));
}

#[test]
fn center_uses_integer_truncation_on_odd_margin() {
    let area = rect(11, -9, 1001, 801);
    let current = rect(0, 0, 780, 500);
    let expected = rect(121, 141, 780, 500);
    assert_eq!(fit_bounds(area, current, true), Ok(expected));
}

#[test]
fn dimensions_fit_independently_in_a_narrow_area() {
    let area = rect(0, 0, 600, 900);
    let current = rect(0, 700, 800, 550);
    let expected = rect(0, 350, 600, 550);
    assert_eq!(fit_bounds(area, current, false), Ok(expected));
}

#[test]
fn oversized_input_fits_area_exactly() {
    let area = rect(-100, -50, 800, 600);
    let current = rect(0, 0, 2000, 1000);
    assert_eq!(fit_bounds(area, current, true), Ok(area));
    assert_eq!(fit_bounds(area, current, false), Ok(area));
}

#[test]
fn extreme_representable_area_does_not_overflow() {
    let area = rect(i32::MAX - 100, i32::MIN, 100, 1);
    let current = rect(0, 0, 1, 1);
    assert_eq!(fit_bounds(area, current, true), Ok(area));
    assert_eq!(fit_bounds(area, current, false), Ok(area));
}

#[test]
fn non_positive_dimensions_are_not_part_of_contract() {
    let valid = rect(0, 0, 800, 600);
    let expected = Err(PlacementError::NonPositiveDimensions);
    for invalid in [rect(0, 0, 0, 1), rect(0, 0, 1, -1)] {
        assert_eq!(fit_bounds(valid, invalid, true), expected);
        assert_eq!(fit_bounds(invalid, valid, false), expected);
    }
}

#[test]
fn unrepresentable_right_or_bottom_edge_is_rejected() {
    let valid = rect(0, 0, 800, 600);
    let expected = Err(PlacementError::CoordinateOverflow);
    for invalid in [rect(i32::MAX, 0, 1, 1), rect(0, i32::MAX, 1, 1)] {
        assert_eq!(fit_bounds(valid, invalid, false), expected);
        assert_eq!(fit_bounds(invalid, valid, true), expected);
    }
}
