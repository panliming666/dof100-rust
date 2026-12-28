//! Original name request bytes. No account or role authority.
use dof100_domain::native_encoded_name::{
    VERIFIED_NATIVE_NAME_PROFILE_ID, VerifiedNativeNameProfile,
};

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct NameRequest {
    pub name: String,
    pub ack: Vec<u8>,
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Intent {
    pub owner: String,
    pub name: String,
}

impl Intent {
    pub(crate) fn matches(&self, owner: &str, request: &NameRequest) -> bool {
        self.owner == owner && self.name == request.name
    }
}

pub(crate) fn parse(body: &[u8]) -> Option<NameRequest> {
    let size = i32::from_le_bytes(body.get(..4)?.try_into().ok()?);
    if !(1..=16).contains(&size) {
        return None;
    }
    let end = 4 + usize::try_from(size).ok()?;
    let raw = body.get(4..end)?;
    let profile = VerifiedNativeNameProfile::require(VERIFIED_NATIVE_NAME_PROFILE_ID).ok()?;
    let name = profile.decode_nonblank_text(raw, 16).ok()?;
    if profile.encode_text(&name).ok()?.as_slice() != raw {
        return None;
    }
    let mut ack = vec![1];
    ack.extend_from_slice(&body[..end]);
    Some(NameRequest { name, ack })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn source_name_byte_limit_and_exact_intent() {
        let mut valid = 16i32.to_le_bytes().to_vec();
        valid.extend(b"1234567890123456");
        let mut trailing = valid.clone();
        trailing.extend([9, 3]);
        let parsed = parse(&trailing).unwrap();
        assert_eq!(parsed.ack, [&[1][..], &valid].concat());
        let intent = Intent {
            owner: "own".into(),
            name: parsed.name.clone(),
        };
        assert!(intent.matches("own", &parsed));
        assert!(!intent.matches("other", &parsed));
        assert!(parse(&17i32.to_le_bytes()).is_none());
        assert!(parse(&(-1i32).to_le_bytes()).is_none());
        assert!(parse(&[1, 0, 0, 0, b' ']).is_none());
        assert!(parse(&[1, 0, 0, 0, 0]).is_none());
        assert!(parse(&[1, 0, 0, 0, 0x81]).is_none());
    }
}
