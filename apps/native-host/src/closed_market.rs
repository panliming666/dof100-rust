//! The standalone native host advertises a closed market. The mailbox and
//! festival document remains independent of the market's availability.
pub const MARKET_ENABLED: bool = false;

/// Source AuctionHouse.RejectClosedAuctionAsync: every mode-bearing response
/// retains the original window discriminator, even for malformed requests.
/// The enabled path is deliberately not handled by this closed-only guard.
pub fn rejection(enabled: bool, opcode: u16, request: &[u8]) -> Option<Vec<u8>> {
    if enabled || !matches!(opcode, 182..=190 | 334) {
        return None;
    }
    let mut body = vec![0, 20, 0];
    if matches!(opcode, 182..=189) {
        body.push(u8::from(request.first() == Some(&1)));
    }
    Some(body)
}

/// The closed route has one send boundary and no save boundary. The caller's
/// existing shared writer owns transport retirement on failure.
pub fn publish(
    opcode: u16,
    request: &[u8],
    mut send: impl FnMut(&[u8]) -> std::io::Result<()>,
) -> std::io::Result<()> {
    let body = rejection(MARKET_ENABLED, opcode, request)
        .ok_or_else(|| std::io::Error::other("not a closed market command"))?;
    send(&body)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_closed_route_propagates_the_only_send_failure() {
        for opcode in (182..=190).chain([334]) {
            let mut attempts = 0;
            let result = publish(opcode, &[1], |body| {
                attempts += 1;
                assert_eq!(body, rejection(false, opcode, &[1]).unwrap());
                Err(std::io::Error::other("closed market send fault"))
            });
            assert!(result.is_err());
            assert_eq!(attempts, 1);
        }
    }

    #[test]
    fn closed_market_does_not_capture_enabled_or_unrelated_commands() {
        for opcode in 0..=u16::MAX {
            assert_eq!(
                rejection(false, opcode, &[1]).is_some(),
                matches!(opcode, 182..=190 | 334)
            );
            assert!(rejection(true, opcode, &[1]).is_none());
        }
    }
}
