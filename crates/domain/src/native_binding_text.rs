//! Native profile text validation only. No numeric decoding, transport,
//! profile persistence or effective key mapping.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum BindingTextError {
    InvalidLength,
    ContainsNul,
    MissingLineTerminator,
    InvalidRow,
    InvalidDecimal,
}

/// Borrowed, validated original bytes. No normalization or key-code range
/// is inferred from an accepted text value.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct BindingText<'a> {
    bytes: &'a [u8],
}

impl<'a> BindingText<'a> {
    /// Original raw text length is strictly between zero and this bound.
    pub const LENGTH_LIMIT: usize = 0x578;

    pub fn parse(bytes: &'a [u8]) -> Result<Self, BindingTextError> {
        use BindingTextError as E;
        if bytes.is_empty() || bytes.len() >= Self::LENGTH_LIMIT {
            return Err(E::InvalidLength);
        }
        if bytes.contains(&0) {
            return Err(E::ContainsNul);
        }
        let mut remaining = bytes;
        while !remaining.is_empty() {
            let end = remaining
                .iter()
                .position(|&byte| byte == b'\n')
                .ok_or(E::MissingLineTerminator)?;
            let line = &remaining[..end];
            let tab = line
                .iter()
                .position(|&byte| byte == b'\t')
                .ok_or(E::InvalidRow)?;
            if tab == 0 || tab + 1 == line.len() {
                return Err(E::InvalidRow);
            }
            let value = &line[tab + 1..];
            if value.contains(&b'\t') {
                return Err(E::InvalidRow);
            }
            if !decimal_key(value) {
                return Err(E::InvalidDecimal);
            }
            remaining = &remaining[end + 1..];
        }
        Ok(Self { bytes })
    }

    pub const fn as_bytes(self) -> &'a [u8] {
        self.bytes
    }
}

fn edge_space(byte: u8) -> bool {
    matches!(byte, b' ' | b'\r' | 0x0b | 0x0c)
}

fn decimal_key(mut value: &[u8]) -> bool {
    while value.first().is_some_and(|&byte| edge_space(byte)) {
        value = &value[1..];
    }
    while value.last().is_some_and(|&byte| edge_space(byte)) {
        value = &value[..value.len() - 1];
    }
    if matches!(value.first(), Some(b'+' | b'-')) {
        value = &value[1..];
    }
    !value.is_empty() && value.iter().all(u8::is_ascii_digit)
}
