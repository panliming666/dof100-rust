//! C65's unavailable external payment UI. The selected-owner retirement guard
//! runs before this route. No authenticated-player or wallet lookup is needed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PaymentReply {
    pub class: u8,
    pub opcode: u16,
    pub body: [u8; 3],
}

pub fn unavailable(body: &[u8]) -> Option<PaymentReply> {
    body.is_empty().then_some(PaymentReply {
        class: 1,
        opcode: 65,
        body: [0, 0, 0],
    })
}
