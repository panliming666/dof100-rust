//! Non-authoritative integer rectangle geometry for an eventual layout caller.
//!
//! There are no screen, DPI, window or system APIs in this crate.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlacementError {
    NonPositiveDimensions,
    CoordinateOverflow,
}

impl Rect {
    fn checked_edges(self) -> Result<(i32, i32), PlacementError> {
        if self.width <= 0 || self.height <= 0 {
            return Err(PlacementError::NonPositiveDimensions);
        }
        let right = self
            .x
            .checked_add(self.width)
            .ok_or(PlacementError::CoordinateOverflow)?;
        let bottom = self
            .y
            .checked_add(self.height)
            .ok_or(PlacementError::CoordinateOverflow)?;
        Ok((right, bottom))
    }
}

/// Compute fitted bounds within an explicitly provided positive work area.
/// Both rectangles must have positive dimensions and representable i32
/// right and bottom edges. Reject inputs outside this integer domain.
///
/// The original dimensions are constrained to at least 780 × 500 where the
/// area permits, and at most the area's size. When centering, odd residual
/// pixels remain at the right and bottom. Otherwise clamp the existing origin.
pub fn fit_bounds(area: Rect, current: Rect, center: bool) -> Result<Rect, PlacementError> {
    let (right, bottom) = area.checked_edges()?;
    current.checked_edges()?;

    let width = current.width.max(area.width.min(780)).min(area.width);
    let height = current.height.max(area.height.min(500)).min(area.height);
    let x = if center {
        area.x + (area.width - width) / 2
    } else {
        current.x.clamp(area.x, right - width)
    };
    let y = if center {
        area.y + (area.height - height) / 2
    } else {
        current.y.clamp(area.y, bottom - height)
    };
    Ok(Rect {
        x,
        y,
        width,
        height,
    })
}
