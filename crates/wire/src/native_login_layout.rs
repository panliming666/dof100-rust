//! Read-only C1/C585 body layouts. Neither parsed view is an authenticated identity.
use crate::{Direction, MAX_FRAME_LENGTH, UnverifiedFrame, WireError};

/// Original C1 parser layout. Raw slices retain opaque bytes; do not log them.
/// Parsing does not establish a password, ticket, launcher, connection or owner proof.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct NativeLogin1Layout<'a> {
    account: &'a [u8],
    separator: u8,
    signature: &'a [u8],
    website: u8,
    numeric: &'a [u8],
    ten_bount: &'a [u8],
    versions: [u32; 3],
    server_group: u16,
    trailing: &'a [u8],
}

/// C585 has an 8-byte legacy form or a report form of at least 20 bytes.
/// Report text is observational only, not a verified pending login or MAC identity.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct NativeLogin585Layout<'a> {
    prefix: &'a [u8],
    report: Option<&'a [u8]>,
    trailing: &'a [u8],
}

fn ascii_replacement(bytes: &[u8]) -> String {
    bytes
        .iter()
        .map(|&b| if b.is_ascii() { char::from(b) } else { '?' })
        .collect()
}

fn take<'a>(remaining: &mut &'a [u8], len: usize) -> Result<&'a [u8], WireError> {
    let (head, tail) = remaining
        .split_at_checked(len)
        .ok_or(WireError::InvalidBodyLength)?;
    *remaining = tail;
    Ok(head)
}

fn u32_le(remaining: &mut &[u8]) -> Result<u32, WireError> {
    let raw = take(remaining, 4)?;
    Ok(u32::from_le_bytes([raw[0], raw[1], raw[2], raw[3]]))
}

fn blob<'a>(
    remaining: &mut &'a [u8],
    minimum: u32,
    maximum: u32,
) -> Result<&'a [u8], WireError> {
    let len = u32_le(remaining)?;
    if len < minimum || len > maximum {
        return Err(WireError::InvalidBodyLength);
    }
    take(remaining, len as usize)
}

fn inspect_layout(frame: UnverifiedFrame<'_>, opcode: u16) -> Result<&[u8], WireError> {
    if frame.direction() != Direction::ClientToServer {
        return Err(WireError::UnsupportedDirection);
    }
    if frame.key().opcode != opcode {
        return Err(WireError::UnsupportedMessage);
    }
    Ok(frame.body())
}

impl<'a> NativeLogin1Layout<'a> {
    pub fn inspect(frame: UnverifiedFrame<'a>) -> Result<Self, WireError> {
        Self::decode(inspect_layout(frame, 1)?)
    }

    pub fn decode(body: &'a [u8]) -> Result<Self, WireError> {
        if body.is_empty() {
            return Err(WireError::InvalidBodyLength);
        }
        if body.len() > MAX_FRAME_LENGTH {
            return Err(WireError::FrameTooLarge);
        }
        let mut remaining = body;
        let account = blob(&mut remaining, 1, 30)?;
        // .NET Encoding.ASCII replaces bytes >=128 with '?', then C# checks !..~.
        if account
            .iter()
            .any(|&b| b.is_ascii() && !(b'!'..=b'~').contains(&b))
        {
            return Err(WireError::InvalidBodyValue);
        }
        let separator = take(&mut remaining, 1)?[0];
        let signature = blob(&mut remaining, 0, 64)?;
        let website = take(&mut remaining, 1)?[0];
        let numeric = blob(&mut remaining, 0, i32::MAX as u32)?;
        let ten_bount = blob(&mut remaining, 512, 512)?;
        let versions = [
            u32_le(&mut remaining)?,
            u32_le(&mut remaining)?,
            u32_le(&mut remaining)?,
        ];
        let group = take(&mut remaining, 2)?;
        Ok(Self {
            account,
            separator,
            signature,
            website,
            numeric,
            ten_bount,
            versions,
            server_group: u16::from_le_bytes([group[0], group[1]]),
            trailing: remaining,
        })
    }

    pub fn account_raw(&self) -> &'a [u8] {
        self.account
    }

    pub fn account_observation(&self) -> String {
        ascii_replacement(self.account)
    }

    pub fn separator(&self) -> u8 {
        self.separator
    }

    pub fn signature_raw(&self) -> &'a [u8] {
        self.signature
    }

    pub fn signature_observation(&self) -> String {
        ascii_replacement(self.signature)
    }

    pub fn website(&self) -> u8 {
        self.website
    }

    pub fn numeric_blob(&self) -> &'a [u8] {
        self.numeric
    }

    pub fn ten_bount_blob(&self) -> &'a [u8] {
        self.ten_bount
    }

    pub fn versions(&self) -> [u32; 3] {
        self.versions
    }

    pub fn server_group(&self) -> u16 {
        self.server_group
    }

    pub fn trailing(&self) -> &'a [u8] {
        self.trailing
    }
}

impl<'a> NativeLogin585Layout<'a> {
    pub fn inspect(frame: UnverifiedFrame<'a>) -> Result<Self, WireError> {
        Self::decode(inspect_layout(frame, 585)?)
    }

    pub fn decode(body: &'a [u8]) -> Result<Self, WireError> {
        if body.len() > MAX_FRAME_LENGTH {
            return Err(WireError::FrameTooLarge);
        }
        if body.len() != 8 && body.len() < 20 {
            return Err(WireError::InvalidBodyLength);
        }
        Ok(Self {
            prefix: &body[..8],
            report: body.get(8..20),
            trailing: body.get(20..).unwrap_or_default(),
        })
    }

    pub fn prefix(&self) -> &'a [u8] {
        self.prefix
    }

    pub fn report_raw(&self) -> Option<&'a [u8]> {
        self.report
    }

    /// Text before the original host normalizes the report. Not an owner lookup.
    pub fn report_observation(&self) -> Option<String> {
        self.report.map(ascii_replacement)
    }

    pub fn trailing(&self) -> &'a [u8] {
        self.trailing
    }
}
