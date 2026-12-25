//! Current CN100 original avatar dye material display metadata.
//! Source AvatarDyes.Pvf.cs (bbe6f65e), exact 70-entry Colors table.
//! Not an outfit eligibility, item use, or state transition.

pub const AVATAR_DYE_SOURCE_FIRST: u32 = 490704668;
pub const AVATAR_DYE_SOURCE_LAST: u32 = 490704737;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AvatarDyeSourceFamily {
    Reset,
    Ordinary,
    Rare,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct AvatarDyeSourceMetadata {
    pub material: u32,
    pub color: u8,
    pub family: AvatarDyeSourceFamily,
}

const COLORS: [u8; 70] = [
    0, 24, 16, 10, 23, 25, 2, 9, 21, 1, 26, 33, 17, 3,
    11, 32, 12, 18, 4, 5, 28, 29, 13, 31, 35, 19, 20, 27,
    6, 15, 14, 7, 34, 30, 22, 8, 36, 37, 38, 39, 40, 41,
    42, 43, 44, 45, 46, 47, 8, 34, 32, 20, 28, 35, 17, 26,
    16, 24, 36, 37, 38, 39, 40, 41, 42, 43, 44, 45, 46, 47,
];

/// Returns only the original material's color and source family.
/// Does not decide whether a target could or should be dyed.
pub fn avatar_dye_source_metadata(material: u32) -> Option<AvatarDyeSourceMetadata> {
    let index = material.checked_sub(AVATAR_DYE_SOURCE_FIRST)?;
    let color = *COLORS.get(index as usize)?;
    let family = if index == 0 {
        AvatarDyeSourceFamily::Reset
    } else if material < 490704716 {
        AvatarDyeSourceFamily::Ordinary
    } else {
        AvatarDyeSourceFamily::Rare
    };
    Some(AvatarDyeSourceMetadata {
        material,
        color,
        family,
    })
}
