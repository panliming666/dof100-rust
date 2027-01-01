//! Public CN100 Pixel side-shop descriptors, fixed fd72.
//! Activities03/GameServer.SideShops03.cs (665d2fbac788f30f17bda8a3c473d8bc68ecc348)
//! and FestivalTradeGoods.Pvf.cs (10554ddfbbbebbc96077c91ab959200b551f826f).
//! Only observed product/quantity arithmetic; no stock, purchase, or grant.

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum EditionLimitDescription {
    AccountTotal(u32),
    Weekly(u32),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PixelSideOfferDescription {
    pub item: u32,
    pub currency: u32,
    pub unit_cost: u32,
    pub limit_description: EditionLimitDescription,
}

const fn offer(
    item: u32,
    unit_cost: u32,
    limit_description: EditionLimitDescription,
) -> PixelSideOfferDescription {
    PixelSideOfferDescription {
        item,
        currency: 490020712,
        unit_cost,
        limit_description,
    }
}

use EditionLimitDescription::{AccountTotal, Weekly};
pub const SOURCE_PIXEL_SIDE_OFFERS: [PixelSideOfferDescription; 7] = [
    offer(490020766, 700, AccountTotal(2)),
    offer(490020767, 450, AccountTotal(1)),
    offer(490020769, 450, AccountTotal(1)),
    offer(490020770, 100, Weekly(1)),
    offer(490020772, 450, AccountTotal(3)),
    offer(490020773, 300, Weekly(1)),
    offer(490020776, 1000, AccountTotal(1)),
];

pub fn observe_pixel_side_offer(item: u32) -> Option<PixelSideOfferDescription> {
    SOURCE_PIXEL_SIDE_OFFERS
        .into_iter()
        .find(|row| row.item == item)
}

/// Describe only material multiplication for an already observed numeric
/// quantity. The original arithmetic is within signed 32-bit range.
/// The catalog limit is descriptive, NOT a current remaining limit; this
/// function never decides whether a quantity is available or permitted.
pub fn observed_pixel_amount_cost(item: u32, observed_quantity: u32) -> Option<u32> {
    let row = observe_pixel_side_offer(item)?;
    if observed_quantity == 0 {
        return None;
    }
    let amount = observed_quantity.checked_mul(row.unit_cost)?;
    (amount <= i32::MAX as u32).then_some(amount)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn source_seven_descriptions_and_amounts() {
        for (item, unit, limit) in [
            (490020766, 700, AccountTotal(2)),
            (490020767, 450, AccountTotal(1)),
            (490020769, 450, AccountTotal(1)),
            (490020770, 100, Weekly(1)),
            (490020772, 450, AccountTotal(3)),
            (490020773, 300, Weekly(1)),
            (490020776, 1000, AccountTotal(1)),
        ] {
            assert_eq!(
                observe_pixel_side_offer(item),
                Some(offer(item, unit, limit))
            );
            assert_eq!(observed_pixel_amount_cost(item, 2), Some(unit * 2));
        }
        // The original side-shop list omits this neighboring supply item.
        assert_eq!(observe_pixel_side_offer(490020771), None);
        assert_eq!(observe_pixel_side_offer(490022049), None);
    }

    #[test]
    fn arithmetic_does_not_infer_limits_or_overflow() {
        for row in SOURCE_PIXEL_SIDE_OFFERS {
            let largest = i32::MAX as u32 / row.unit_cost;
            assert_eq!(
                observed_pixel_amount_cost(row.item, largest),
                Some(largest * row.unit_cost)
            );
            assert_eq!(observed_pixel_amount_cost(row.item, largest + 1), None);
            assert_eq!(observed_pixel_amount_cost(row.item, 0), None);
            assert_eq!(observed_pixel_amount_cost(row.item, u32::MAX), None);
        }
        assert_eq!(observed_pixel_amount_cost(0, 1), None);
    }
}
