//! Original C5 body subset, offline only. This codec neither validates GB18030 nor authorizes creation.
use crate::WireError;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NativeCreation5Request {
    job: u8,
    raw_branch: u8,
    name: Vec<u8>,
}

impl NativeCreation5Request {
    pub fn decode(body: &[u8]) -> Result<Self, WireError> {
        if !(14..=29).contains(&body.len()) {
            return Err(WireError::InvalidBodyLength);
        }
        let length = u32::from_le_bytes([body[1], body[2], body[3], body[4]]);
        if !(1..=12).contains(&length) {
            return Err(WireError::InvalidBodyLength);
        }
        let end = 5 + length as usize;
        if end > body.len() {
            return Err(WireError::InvalidBodyLength);
        }
        let tail = &body[end..];
        let prefix = match tail.len() {
            8 => 2,
            12 => 6,
            _ => return Err(WireError::InvalidBodyLength),
        };
        if body[0] > 15
            || tail[..prefix].iter().any(|&byte| byte != 0)
            || tail[prefix..prefix + 2] != [255, 0]
        {
            return Err(WireError::InvalidBodyValue);
        }
        let branch = u32::from_le_bytes([
            tail[prefix + 2],
            tail[prefix + 3],
            tail[prefix + 4],
            tail[prefix + 5],
        ]);
        if branch > 5 {
            return Err(WireError::InvalidBodyValue);
        }
        Ok(Self {
            job: body[0],
            raw_branch: branch as u8,
            name: body[5..end].to_vec(),
        })
    }

    pub fn job(&self) -> u8 {
        self.job
    }

    pub fn raw_branch(&self) -> u8 {
        self.raw_branch
    }

    pub fn name(&self) -> &[u8] {
        &self.name
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NativeCreation5Accepted {
    roster_index: u16,
    name: Vec<u8>,
}

impl NativeCreation5Accepted {
    /// Index is the actual ordered account roster index, not the role ID or a bag slot.
    /// A raw name must additionally be validated by the pinned profile in the application.
    pub fn new(roster_index: u16, name: &[u8]) -> Result<Self, WireError> {
        if !(1..=12).contains(&name.len()) {
            return Err(WireError::InvalidBodyLength);
        }
        if roster_index >= 50 {
            return Err(WireError::InvalidBodyValue);
        }
        Ok(Self {
            roster_index,
            name: name.to_vec(),
        })
    }

    pub fn roster_index(&self) -> u16 {
        self.roster_index
    }

    pub fn name(&self) -> &[u8] {
        &self.name
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum NativeCreation5Reply {
    Accepted(NativeCreation5Accepted),
    Rejected20,
}

impl NativeCreation5Reply {
    pub fn encode(&self) -> Vec<u8> {
        match self {
            Self::Rejected20 => vec![0, 20, 0],
            Self::Accepted(accepted) => {
                let mut body = vec![1];
                body.extend(accepted.roster_index.to_le_bytes());
                body.extend((accepted.name.len() as u32).to_le_bytes());
                body.extend(&accepted.name);
                body
            }
        }
    }

    pub fn decode(body: &[u8]) -> Result<Self, WireError> {
        if body == [0, 20, 0] {
            return Ok(Self::Rejected20);
        }
        if !(8..=19).contains(&body.len()) {
            return Err(WireError::InvalidBodyLength);
        }
        if body[0] != 1 {
            return Err(WireError::InvalidBodyValue);
        }
        let length = u32::from_le_bytes([body[3], body[4], body[5], body[6]]);
        if length as usize != body.len() - 7 {
            return Err(WireError::InvalidBodyLength);
        }
        Ok(Self::Accepted(NativeCreation5Accepted::new(
            u16::from_le_bytes([body[1], body[2]]),
            &body[7..],
        )?))
    }
}
