//! Original c1a8d2 C205 framing and strict .NET CP936 decode predicate.
//! The text is only validated; it does not authorize an item or a character.

const CP936: &[u8; 8224] = include_bytes!("../resources/native-entry/amplify-book-request-cp936.bin");

fn bit(bytes: &[u8], index: usize) -> bool {
    bytes[index / 8] & (1 << (index % 8)) != 0
}

fn decodes(text: &[u8]) -> bool {
    let mut at = 0;
    while at < text.len() {
        let first = usize::from(text[at]);
        if bit(&CP936[..32], first) {
            at += 1;
        } else if at + 1 < text.len()
            && bit(&CP936[32..], first * 256 + usize::from(text[at + 1]))
        {
            at += 2;
        } else {
            return false;
        }
    }
    true
}

pub(super) fn valid(body: &[u8]) -> bool {
    if body.len() < 14 || body[0] > 2 {
        return false;
    }
    if body.len() == 14 {
        return body[0] != 2;
    }
    if body.len() == 16 {
        return body[0] != 2 && body[14..] == [0, 0];
    }
    if body.len() < 18 {
        return false;
    }
    let count = i32::from_le_bytes(body[14..18].try_into().expect("length checked"));
    if !(0..=512).contains(&count) || count as usize > body.len() - 18 {
        return false;
    }
    let end = 18 + count as usize;
    let text = &body[18..end];
    let tail = &body[end..];
    if text.contains(&0)
        || (!tail.is_empty()
            && (body.len() & 15 != 0 || tail.len() >= 16 || tail.iter().any(|byte| *byte != 0)))
    {
        return false;
    }
    decodes(text)
}
