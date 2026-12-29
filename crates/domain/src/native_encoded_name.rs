//! Strict canonical names for one verified .NET/ICU profile, not a C5 or roster authority.
use std::sync::OnceLock;

const DATA: &[u8] = include_bytes!("../resources/native_name_nnc1/NNC1.bin");
const PROFILE: &[u8] = include_bytes!("../resources/native_name_nnc1/profile.json");
const MANIFEST: &[u8] = include_bytes!("../resources/native_name_nnc1/manifest.json");
pub const VERIFIED_NATIVE_NAME_PROFILE_ID: &str = "nnc1-dotnet10.0.16-linux-x64-icu78.2:9a96cd9bbc1ebe3b1b31db13c009b6f27a76f9cbd02fc533e0e7107bc2e7de38";
const PROFILE_HASH: &str = "9a96cd9bbc1ebe3b1b31db13c009b6f27a76f9cbd02fc533e0e7107bc2e7de38";
const DATA_HASH: &str = "8c187de991cac29b604308c3b1ccad1d5efb57ed4126d677d32ae7c39c4766d3";
const MANIFEST_HASH: &str = "c0fa151040a490de833616ca3a3a32f8c3f68c0eaf0040bec59bcf34de8cc865";
const INVALID: u32 = u32::MAX;
const SCALAR_LIMIT: usize = 0x11_0000;
const SCALAR_COUNT: u32 = 1_112_064;
const POINTER_LIMIT: u32 = 1_587_600;
const HEADER: usize = 80;
const FLAG_BYTES: usize = 8192;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NativeEncodedNameError {
    UnsupportedProfile,
    CorruptVerifiedData,
    InvalidLength,
    NonCanonicalEncoding,
    Control,
    Blank,
}

/// An explicitly selected, pinned compatibility profile. This is not authority to import a realm.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct VerifiedNativeNameProfile(());

impl VerifiedNativeNameProfile {
    pub fn require(id: &str) -> Result<Self, NativeEncodedNameError> {
        if id != VERIFIED_NATIVE_NAME_PROFILE_ID {
            return Err(NativeEncodedNameError::UnsupportedProfile);
        }
        table()?;
        Ok(Self(()))
    }

    pub fn id(self) -> &'static str {
        VERIFIED_NATIVE_NAME_PROFILE_ID
    }

    /// General national-text encoding for server strings, without role-name
    /// normalization or replacement. The packet producer owns its byte limit.
    pub fn encode_text(self, text: &str) -> Result<Vec<u8>, NativeEncodedNameError> {
        let t = table()?;
        let mut raw = Vec::new();
        for point in text.chars() {
            let packed = t.inverse[point as usize];
            if packed == INVALID {
                return Err(NativeEncodedNameError::NonCanonicalEncoding);
            }
            let (bytes, start) = packed_bytes(packed);
            raw.extend_from_slice(&bytes[start..]);
        }
        Ok(raw)
    }

    /// Native social fields can legitimately be empty (such as clearing a
    /// remark) but must still have a canonical representation and no controls.
    pub fn decode_optional_text(
        self,
        raw: &[u8],
        maximum: usize,
    ) -> Result<String, NativeEncodedNameError> {
        use NativeEncodedNameError as E;
        if raw.len() > maximum {
            return Err(E::InvalidLength);
        }
        let t = table()?;
        let decoded = t.decode(raw)?;
        if decoded.encode_utf16().any(|u| flag(&t.control, u)) {
            return Err(E::Control);
        }
        Ok(decoded)
    }

    /// Canonical native text with the source's .NET Char control and blank
    /// checks. The caller owns the explicit packet-specific byte limit.
    pub fn decode_nonblank_text(
        self,
        raw: &[u8],
        maximum: usize,
    ) -> Result<String, NativeEncodedNameError> {
        use NativeEncodedNameError as E;
        if raw.is_empty() || raw.len() > maximum {
            return Err(E::InvalidLength);
        }
        let t = table()?;
        let decoded = t.decode(raw)?;
        if decoded.encode_utf16().any(|u| flag(&t.control, u)) {
            return Err(E::Control);
        }
        if decoded.encode_utf16().all(|u| flag(&t.whitespace, u)) {
            return Err(E::Blank);
        }
        Ok(decoded)
    }

    /// Detached original horn-text normalization only. This grants no right
    /// to send a message or perform any associated operation.
    pub fn normalize_horn_text(self, text: &str) -> Result<String, NativeEncodedNameError> {
        use NativeEncodedNameError as E;
        // The source checks the original encoded and UTF-16 lengths before
        // replacing percent signs, not the length of the normalized result.
        let encoded = self.encode_text(text)?;
        let decoded = self.decode_optional_text(&encoded, 511)?;
        if decoded.encode_utf16().count() >= 255 {
            return Err(E::InvalidLength);
        }
        let normalized = decoded.replace('%', " ");
        let t = table()?;
        if normalized.encode_utf16().all(|u| flag(&t.whitespace, u)) {
            return Err(E::Blank);
        }
        Ok(normalized)
    }

    /// Compare existing SQL names and reserved spellings, including imported
    /// names longer than the new-role byte limit, using the pinned .NET relation.
    pub fn ordinal_ignore_case_equal(
        self,
        left: &str,
        right: &str,
    ) -> Result<bool, NativeEncodedNameError> {
        let t = table()?;
        Ok(left
            .chars()
            .map(|c| t.representative(u32::from(c)))
            .eq(right.chars().map(|c| t.representative(u32::from(c)))))
    }
}

/// Raw canonical bytes and exact decoded spelling are retained. Equality of this record is
/// structural; use ordinal_ignore_case_eq for the pinned name-equivalence relation.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NativeEncodedRoleName {
    profile: VerifiedNativeNameProfile,
    raw: Vec<u8>,
    decoded: String,
    key: Vec<u32>,
}

impl NativeEncodedRoleName {
    /// Encode a stored .NET string with the same verified inverse table used
    /// for packet canonicality. No replacement characters or normalization.
    pub fn from_decoded(
        profile: VerifiedNativeNameProfile,
        text: &str,
    ) -> Result<Self, NativeEncodedNameError> {
        let t = table()?;
        let mut raw = Vec::new();
        for point in text.chars() {
            let packed = t.inverse[point as usize];
            if packed == INVALID {
                return Err(NativeEncodedNameError::NonCanonicalEncoding);
            }
            let (bytes, start) = packed_bytes(packed);
            raw.extend_from_slice(&bytes[start..]);
            if raw.len() > crate::NATIVE_ROLE_NAME_BYTES {
                return Err(NativeEncodedNameError::InvalidLength);
            }
        }
        let name = Self::new(profile, &raw)?;
        if name.decoded != text {
            return Err(NativeEncodedNameError::NonCanonicalEncoding);
        }
        Ok(name)
    }

    pub fn new(
        profile: VerifiedNativeNameProfile,
        raw: &[u8],
    ) -> Result<Self, NativeEncodedNameError> {
        use NativeEncodedNameError as E;
        if raw.is_empty() || raw.len() > crate::NATIVE_ROLE_NAME_BYTES {
            return Err(E::InvalidLength);
        }
        let t = table()?;
        let decoded = t.decode(raw)?;
        if decoded.encode_utf16().any(|u| flag(&t.control, u)) {
            return Err(E::Control);
        }
        if decoded.encode_utf16().all(|u| flag(&t.whitespace, u)) {
            return Err(E::Blank);
        }
        let key = decoded
            .chars()
            .map(|c| t.representative(u32::from(c)))
            .collect();
        Ok(Self {
            profile,
            raw: raw.to_vec(),
            decoded,
            key,
        })
    }

    /// C135 is stricter than C684's availability query. Use the same
    /// verified .NET UTF-16 whitespace table, rather than a guessed locale.
    pub fn valid_rename_name(&self) -> Result<bool, NativeEncodedNameError> {
        let t = table()?;
        Ok(!self.decoded.encode_utf16().any(|u| flag(&t.whitespace, u))
            && !self.decoded.chars().any(|c| "\\/:*?\"<>|".contains(c)))
    }

    pub fn profile(&self) -> VerifiedNativeNameProfile {
        self.profile
    }
    pub fn raw(&self) -> &[u8] {
        &self.raw
    }
    pub fn decoded(&self) -> &str {
        &self.decoded
    }
    /// Equality key only, not .NET string ordering or a database collation.
    pub fn comparison_key(&self) -> &[u32] {
        &self.key
    }
    pub fn ordinal_ignore_case_eq(&self, other: &Self) -> bool {
        self.profile == other.profile && self.key == other.key
    }
}

#[derive(Clone, Copy, Debug)]
struct Range {
    pointer: u32,
    len: u32,
    scalar: u32,
}

#[derive(Debug)]
struct NameTable {
    single: Vec<u32>,
    double: Vec<u32>,
    four: Vec<Range>,
    whitespace: Vec<u8>,
    control: Vec<u8>,
    cases: Vec<(u32, u32)>,
    inverse: Vec<u32>,
}

static TABLE: OnceLock<Result<NameTable, NativeEncodedNameError>> = OnceLock::new();

fn table() -> Result<&'static NameTable, NativeEncodedNameError> {
    TABLE
        .get_or_init(|| NameTable::verified(DATA, PROFILE, MANIFEST))
        .as_ref()
        .map_err(|e| *e)
}

fn bad<T>() -> Result<T, NativeEncodedNameError> {
    Err(NativeEncodedNameError::CorruptVerifiedData)
}

fn read_u32(data: &[u8], at: usize) -> Result<u32, NativeEncodedNameError> {
    let bytes = data
        .get(
            at..at
                .checked_add(4)
                .ok_or(NativeEncodedNameError::CorruptVerifiedData)?,
        )
        .ok_or(NativeEncodedNameError::CorruptVerifiedData)?;
    Ok(u32::from_le_bytes(bytes.try_into().map_err(|_| {
        NativeEncodedNameError::CorruptVerifiedData
    })?))
}

fn scalar(value: u32) -> bool {
    char::from_u32(value).is_some()
}
fn flag(data: &[u8], unit: u16) -> bool {
    let i = usize::from(unit);
    data[i >> 3] & (1 << (i & 7)) != 0
}

fn lead(b: u8) -> bool {
    (0x81..=0xfe).contains(&b)
}
fn digit(b: u8) -> bool {
    b.is_ascii_digit()
}
fn trail_index(b: u8) -> Option<usize> {
    match b {
        0x40..=0x7e => Some(usize::from(b - 0x40)),
        0x80..=0xfe => Some(63 + usize::from(b - 0x80)),
        _ => None,
    }
}
fn pointer(b: &[u8]) -> u32 {
    (((u32::from(b[0] - 0x81) * 10 + u32::from(b[1] - b'0')) * 126 + u32::from(b[2] - 0x81)) * 10)
        + u32::from(b[3] - b'0')
}
fn packed_four(mut index: u32) -> u32 {
    let b4 = index % 10 + 0x30;
    index /= 10;
    let b3 = index % 126 + 0x81;
    index /= 126;
    let b2 = index % 10 + 0x30;
    index /= 10;
    ((index + 0x81) << 24) | (b2 << 16) | (b3 << 8) | b4
}
fn packed_bytes(packed: u32) -> ([u8; 4], usize) {
    let array = packed.to_be_bytes();
    let start = if packed <= 0xff {
        3
    } else if packed <= 0xffff {
        2
    } else {
        0
    };
    (array, start)
}

fn put_inverse(inverse: &mut [u32], point: u32, packed: u32) -> Result<(), NativeEncodedNameError> {
    if !scalar(point) || inverse[point as usize] != INVALID {
        return bad();
    }
    inverse[point as usize] = packed;
    Ok(())
}

impl NameTable {
    fn verified(
        data: &[u8],
        profile: &[u8],
        manifest: &[u8],
    ) -> Result<Self, NativeEncodedNameError> {
        // Exact immutable CI artifacts, not caller-provided mapping selection. SHA binds provenance;
        // CRC and structural checks independently reject malformed format.
        if data.len() != 127_556
            || profile.len() != 1732
            || manifest.len() != 985
            || digest_hex(data) != DATA_HASH
            || digest_hex(profile) != PROFILE_HASH
            || digest_hex(manifest) != MANIFEST_HASH
        {
            return bad();
        }
        Self::parse(data, sha256(profile))
    }

    fn parse(data: &[u8], profile_hash: [u8; 32]) -> Result<Self, NativeEncodedNameError> {
        use NativeEncodedNameError as E;
        if !(HEADER..=1_048_576).contains(&data.len())
            || &data[..4] != b"NNC1"
            || data[4..8] != [1, 0, 80, 0]
            || read_u32(data, 8)? as usize != data.len()
            || read_u32(data, 12)? != crc32(&data[HEADER..])
            || data[44..76] != profile_hash
            || read_u32(data, 76)? != 0
            || read_u32(data, 16)? != 256
            || read_u32(data, 20)? != 23940
            || read_u32(data, 32)? != (FLAG_BYTES * 2) as u32
            || read_u32(data, 36)? != SCALAR_COUNT
            || read_u32(data, 40)? != SCALAR_COUNT
        {
            return bad();
        }
        let range_count = read_u32(data, 24)? as usize;
        let case_count = read_u32(data, 28)? as usize;
        if range_count == 0 || range_count > 8192 || case_count > 65536 {
            return bad();
        }
        // Counts are bounded before multiplication; exact length closes every section.
        let expected =
            HEADER + 256 * 4 + 23940 * 4 + range_count * 12 + 2 * FLAG_BYTES + case_count * 8;
        if expected != data.len() {
            return bad();
        }
        let mut cursor = HEADER;
        let mut inverse = vec![INVALID; SCALAR_LIMIT];
        let mut single = Vec::with_capacity(256);
        for b in 0..256u32 {
            let point = read_u32(data, cursor)?;
            cursor += 4;
            // The verified source admits canonical single bytes exactly ASCII.
            if (b <= 0x7f && point != b) || (b > 0x7f && point != INVALID) {
                return bad();
            }
            if point != INVALID {
                put_inverse(&mut inverse, point, b)?;
            }
            single.push(point);
        }
        let mut double = Vec::with_capacity(23940);
        for idx in 0..23940u32 {
            let point = read_u32(data, cursor)?;
            cursor += 4;
            if point != INVALID {
                let trail = idx % 190;
                let trail = if trail < 63 {
                    trail + 0x40
                } else {
                    trail - 63 + 0x80
                };
                let packed = ((idx / 190 + 0x81) << 8) | trail;
                put_inverse(&mut inverse, point, packed)?;
            }
            double.push(point);
        }
        let mut four: Vec<Range> = Vec::with_capacity(range_count);
        for _ in 0..range_count {
            let r = Range {
                pointer: read_u32(data, cursor)?,
                len: read_u32(data, cursor + 4)?,
                scalar: read_u32(data, cursor + 8)?,
            };
            cursor += 12;
            let end = r.pointer.checked_add(r.len).ok_or(E::CorruptVerifiedData)?;
            let point_end = r.scalar.checked_add(r.len).ok_or(E::CorruptVerifiedData)?;
            if r.len == 0
                || end > POINTER_LIMIT
                || point_end > SCALAR_LIMIT as u32
                || (r.scalar < 0xe000 && point_end > 0xd800)
            {
                return bad();
            }
            if let Some(prev) = four.last() {
                let prev_end = prev.pointer + prev.len;
                if r.pointer < prev_end
                    || (r.pointer == prev_end && r.scalar == prev.scalar + prev.len)
                {
                    return bad();
                }
            }
            for offset in 0..r.len {
                put_inverse(
                    &mut inverse,
                    r.scalar + offset,
                    packed_four(r.pointer + offset),
                )?;
            }
            four.push(r);
        }
        if inverse.iter().filter(|&&p| p != INVALID).count() != SCALAR_COUNT as usize {
            return bad();
        }
        let whitespace = data[cursor..cursor + FLAG_BYTES].to_vec();
        cursor += FLAG_BYTES;
        let control = data[cursor..cursor + FLAG_BYTES].to_vec();
        cursor += FLAG_BYTES;
        let mut cases: Vec<(u32, u32)> = Vec::with_capacity(case_count);
        for _ in 0..case_count {
            let point = read_u32(data, cursor)?;
            let rep = read_u32(data, cursor + 4)?;
            cursor += 8;
            if !scalar(point)
                || !scalar(rep)
                || rep >= point
                || (rep < 0x1_0000) != (point < 0x1_0000)
                || cases.last().is_some_and(|&(prior, _)| prior >= point)
            {
                return bad();
            }
            cases.push((point, rep));
        }
        if cursor != expected
            || cases
                .iter()
                .any(|&(_, rep)| cases.binary_search_by_key(&rep, |&(p, _)| p).is_ok())
        {
            return bad();
        }
        Ok(Self {
            single,
            double,
            four,
            whitespace,
            control,
            cases,
            inverse,
        })
    }

    fn representative(&self, point: u32) -> u32 {
        self.cases
            .binary_search_by_key(&point, |&(p, _)| p)
            .map_or(point, |i| self.cases[i].1)
    }

    fn decode_token(&self, raw: &[u8]) -> Option<(u32, usize)> {
        let &b = raw.first()?;
        let (point, size) = if !lead(b) {
            (self.single[usize::from(b)], 1)
        } else {
            let &second = raw.get(1)?;
            if let Some(trail) = trail_index(second) {
                (self.double[usize::from(b - 0x81) * 190 + trail], 2)
            } else {
                if !digit(second) || !lead(*raw.get(2)?) || !digit(*raw.get(3)?) {
                    return None;
                }
                let p = pointer(raw);
                let i = self
                    .four
                    .partition_point(|r| r.pointer <= p)
                    .checked_sub(1)?;
                let r = self.four[i];
                let offset = p - r.pointer;
                if offset >= r.len {
                    return None;
                }
                (r.scalar + offset, 4)
            }
        };
        if point == INVALID {
            return None;
        }
        let (encoded, start) = packed_bytes(self.inverse[point as usize]);
        (raw.get(..size)? == &encoded[start..]).then_some((point, size))
    }

    fn decode(&self, mut raw: &[u8]) -> Result<String, NativeEncodedNameError> {
        let mut out = String::new();
        while !raw.is_empty() {
            let (point, size) = self
                .decode_token(raw)
                .ok_or(NativeEncodedNameError::NonCanonicalEncoding)?;
            out.push(char::from_u32(point).ok_or(NativeEncodedNameError::CorruptVerifiedData)?);
            raw = &raw[size..];
        }
        Ok(out)
    }
}

fn crc32(bytes: &[u8]) -> u32 {
    let mut crc = !0u32;
    for &byte in bytes {
        crc ^= u32::from(byte);
        for _ in 0..8 {
            crc = (crc >> 1) ^ (0xedb8_8320 & 0u32.wrapping_sub(crc & 1));
        }
    }
    !crc
}

fn digest_hex(bytes: &[u8]) -> String {
    use std::fmt::Write;
    let mut out = String::with_capacity(64);
    for b in sha256(bytes) {
        // Writing into String is infallible.
        let _ = write!(out, "{b:02x}");
    }
    out
}

// Small fixed-purpose SHA-256 for artifact verification, not authentication or secret handling.
// FIPS 180-4 word recurrence; tests include published empty/abc vectors and all CI artifacts.
fn sha256(bytes: &[u8]) -> [u8; 32] {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4,
        0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe,
        0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f,
        0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7,
        0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc,
        0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b,
        0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116,
        0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7,
        0xc67178f2,
    ];
    let mut h = [
        0x6a09e667u32,
        0xbb67ae85,
        0x3c6ef372,
        0xa54ff53a,
        0x510e527f,
        0x9b05688c,
        0x1f83d9ab,
        0x5be0cd19,
    ];
    let mut padded = bytes.to_vec();
    padded.push(0x80);
    while padded.len() % 64 != 56 {
        padded.push(0);
    }
    padded.extend_from_slice(&(bytes.len() as u64 * 8).to_be_bytes());
    for block in padded.chunks_exact(64) {
        let mut w = [0u32; 64];
        for (word, chunk) in w[..16].iter_mut().zip(block.chunks_exact(4)) {
            *word = u32::from_be_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = h;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ (!e & g);
            let t1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let t2 = s0.wrapping_add((a & b) ^ (a & c) ^ (b & c));
            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b;
            b = a;
            a = t1.wrapping_add(t2);
        }
        for (acc, value) in h.iter_mut().zip([a, b, c, d, e, f, g, hh]) {
            *acc = acc.wrapping_add(value);
        }
    }
    let mut out = [0u8; 32];
    for (dest, word) in out.chunks_exact_mut(4).zip(h) {
        dest.copy_from_slice(&word.to_be_bytes());
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exact_artifact_digest_and_layout() {
        assert_eq!(
            digest_hex(b""),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        assert_eq!(
            digest_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        assert_eq!(crc32(b"123456789"), 0xcbf43926);
        let t = table().unwrap();
        assert_eq!((t.four.len(), t.cases.len()), (207, 1478));
        assert_eq!(crc32(&DATA[80..]), 0xde03c6a9);
        assert_eq!(digest_hex(DATA), DATA_HASH);
        assert_eq!(digest_hex(PROFILE), PROFILE_HASH);
        assert_eq!(digest_hex(MANIFEST), MANIFEST_HASH);
    }

    #[test]
    fn exhaustive_forward_reverse_canonical_tokens() {
        let t = table().unwrap();
        let mut count = 0;
        for p in 0..SCALAR_LIMIT as u32 {
            if !scalar(p) {
                assert_eq!(t.inverse[p as usize], INVALID);
                continue;
            }
            let (bytes, start) = packed_bytes(t.inverse[p as usize]);
            assert_eq!(t.decode_token(&bytes[start..]), Some((p, 4 - start)));
            count += 1;
        }
        assert_eq!(count, SCALAR_COUNT);
        let mut seen = 0;
        for b in 0..=255u8 {
            if t.decode_token(&[b]).is_some_and(|(_, n)| n == 1) {
                seen += 1;
            }
        }
        for pair in 0..=65535u16 {
            let raw = pair.to_be_bytes();
            if t.decode_token(&raw).is_some_and(|(_, n)| n == 2) {
                seen += 1;
            }
        }
        for p in 0..POINTER_LIMIT {
            let raw = packed_four(p).to_be_bytes();
            if t.decode_token(&raw).is_some_and(|(_, n)| n == 4) {
                seen += 1;
            }
        }
        assert_eq!(seen, SCALAR_COUNT);
    }

    fn re_crc(bytes: &mut [u8]) {
        let crc = crc32(&bytes[80..]);
        bytes[12..16].copy_from_slice(&crc.to_le_bytes());
    }

    #[test]
    fn rejects_corrupt_wrong_profile_and_structural_tables_even_with_recomputed_crc() {
        let profile = sha256(PROFILE);
        assert!(NameTable::parse(DATA, [0; 32]).is_err());
        assert!(NameTable::parse(&DATA[..DATA.len() - 1], profile).is_err());
        let mut corrupt = DATA.to_vec();
        corrupt[80] ^= 1;
        assert!(NameTable::verified(&corrupt, PROFILE, MANIFEST).is_err());
        re_crc(&mut corrupt);
        assert!(NameTable::parse(&corrupt, profile).is_err());
        let mut corrupt = DATA.to_vec();
        corrupt[76] = 1;
        assert!(NameTable::parse(&corrupt, profile).is_err());
        let ranges = 80 + 256 * 4 + 23940 * 4;
        let mut corrupt = DATA.to_vec();
        corrupt[ranges + 4..ranges + 8].fill(0);
        re_crc(&mut corrupt);
        assert!(NameTable::parse(&corrupt, profile).is_err());
        let cases = ranges + 207 * 12 + 2 * FLAG_BYTES;
        let mut corrupt = DATA.to_vec();
        let left = corrupt[cases..cases + 4].to_vec();
        corrupt[cases + 4..cases + 8].copy_from_slice(&left);
        re_crc(&mut corrupt);
        assert!(NameTable::parse(&corrupt, profile).is_err());
    }
}
