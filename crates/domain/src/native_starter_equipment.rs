//! Original CN100 Lv1 starter worn-equipment plan.
//! Only numeric, verified creation facts. No role mutation, instance IDs,
//! full equipment persistence, raw packet output or real creation.
#[path = "native_starter_equipment_catalog.rs"]
mod catalog;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum StarterWearSlot {
    Weapon,
    Shoulder,
    Coat,
    Waist,
    Pants,
    Shoes,
}

impl StarterWearSlot {
    pub fn internal_slot(self) -> u8 {
        match self {
            Self::Weapon => 11,
            Self::Shoulder => 12,
            Self::Coat => 13,
            Self::Waist => 14,
            Self::Pants => 15,
            Self::Shoes => 16,
        }
    }

    pub fn actor_slot(self) -> u8 {
        match self {
            Self::Weapon => 12,
            Self::Shoulder => 15,
            Self::Coat => 14,
            Self::Waist => 18,
            Self::Pants => 16,
            Self::Shoes => 17,
        }
    }

    fn from_internal(slot: u8) -> Option<Self> {
        match slot {
            11 => Some(Self::Weapon),
            12 => Some(Self::Shoulder),
            13 => Some(Self::Coat),
            14 => Some(Self::Waist),
            15 => Some(Self::Pants),
            16 => Some(Self::Shoes),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct StarterWeaponRule {
    pub job_mask: u16,
    pub light_skill_required: bool,
}

impl StarterWeaponRule {
    pub fn allows_job(self, job: u8) -> bool {
        job < 16 && (self.job_mask == 0 || self.job_mask & (1_u16 << job) != 0)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct StarterEquipmentMetadata {
    pub template: u32,
    pub slot: StarterWearSlot,
    pub rarity: u8,
    pub minimum_level: u8,
    pub sell_price: u16,
    pub repair_price: u16,
    pub repair_grade: u8,
    pub max_durability: u16,
    pub weapon_rule: Option<StarterWeaponRule>,
}

/// Known original starter templates only; no generic fallback metadata.
pub fn starter_equipment_metadata(template: u32) -> Option<StarterEquipmentMetadata> {
    let index = catalog::METADATA
        .binary_search_by_key(&template, |row| row.0)
        .ok()?;
    let (id, slot, sell_price, repair_price, max_durability, job_mask, light_skill_required) =
        catalog::METADATA[index];
    let slot = StarterWearSlot::from_internal(slot)?;
    let weapon_rule = (slot == StarterWearSlot::Weapon).then_some(StarterWeaponRule {
        job_mask,
        light_skill_required,
    });
    Some(StarterEquipmentMetadata {
        template: id,
        slot,
        rarity: 0,
        minimum_level: 1,
        sell_price,
        repair_price,
        repair_grade: 1,
        max_durability,
        weapon_rule,
    })
}

/// Independent actual initial-skill proof for the same fresh canonical career.
/// It is not generated from the weapon ID or inferred from a client request.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct StarterSkillEvidence {
    pub job: u8,
    pub branch: u8,
    pub skill_id: u16,
    pub skill_level: u8,
}

/// Fresh creation has no explicit equipment attribute records. This is a
/// creation-only plan, not permission to erase existing or unknown records.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FreshStarterAttributes {
    NoExplicitRecords,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct StarterWornRow {
    pub metadata: StarterEquipmentMetadata,
    pub current_durability: u16,
    pub attributes: FreshStarterAttributes,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum StarterEquipmentError {
    UnsupportedCareer,
    UnsupportedLevel,
    SkillEvidenceRequired,
    SkillEvidenceMismatch,
    InvalidMetadata,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NativeStarterEquipmentPlan {
    job: u8,
    branch: u8,
    rows: [StarterWornRow; 6],
}

impl NativeStarterEquipmentPlan {
    pub fn job(&self) -> u8 {
        self.job
    }

    pub fn branch(&self) -> u8 {
        self.branch
    }

    pub fn rows(&self) -> &[StarterWornRow; 6] {
        &self.rows
    }
}

/// Accept canonical Lv1 job/branch only. Jobs9/10 have canonical branch0;
/// an upstream original creation parser must normalize their raw alias before
/// calling this module. Unknown careers cannot use the ordinary starter fallback.
/// The only flagged starter weapon requires the corresponding actual rank1 skill.
pub fn plan_native_starter_equipment(
    job: u8,
    branch: u8,
    level: u8,
    evidence: Option<StarterSkillEvidence>,
) -> Result<NativeStarterEquipmentPlan, StarterEquipmentError> {
    use StarterEquipmentError as E;
    if level != 1 {
        return Err(E::UnsupportedLevel);
    }
    let index = catalog::KITS
        .binary_search_by_key(&(job, branch), |row| (row.0, row.1))
        .map_err(|_| E::UnsupportedCareer)?;
    let (_, _, weapon, group) = catalog::KITS[index];
    let armour = catalog::ARMOUR
        .get(usize::from(group))
        .ok_or(E::InvalidMetadata)?;
    let ids = [
        weapon, armour[0], armour[1], armour[2], armour[3], armour[4],
    ];
    let mut rows = Vec::with_capacity(6);
    for (index, template) in ids.into_iter().enumerate() {
        let metadata = starter_equipment_metadata(template).ok_or(E::InvalidMetadata)?;
        if usize::from(metadata.slot.internal_slot()) != 11 + index
            || metadata.minimum_level != level
            || metadata.max_durability == 0
        {
            return Err(E::InvalidMetadata);
        }
        if index == 0 {
            let rule = metadata.weapon_rule.ok_or(E::InvalidMetadata)?;
            if !rule.allows_job(job) {
                return Err(E::InvalidMetadata);
            }
            if rule.light_skill_required {
                // Only 401040091 carries this flag in the actual starter subset.
                let required = match job {
                    0 | 9 => 33,
                    11 => 95,
                    _ => return Err(E::InvalidMetadata),
                };
                let skill = evidence.ok_or(E::SkillEvidenceRequired)?;
                if skill.job != job
                    || skill.branch != branch
                    || skill.skill_id != required
                    || skill.skill_level != 1
                {
                    return Err(E::SkillEvidenceMismatch);
                }
            } else if evidence.is_some() {
                // The optional proof is only for the exact light-weapon grant,
                // not a generic claim that other skills or careers are present.
                return Err(E::SkillEvidenceMismatch);
            }
        } else if metadata.weapon_rule.is_some() {
            return Err(E::InvalidMetadata);
        }
        rows.push(StarterWornRow {
            metadata,
            current_durability: metadata.max_durability,
            attributes: FreshStarterAttributes::NoExplicitRecords,
        });
    }
    Ok(NativeStarterEquipmentPlan {
        job,
        branch,
        rows: rows.try_into().map_err(|_| E::InvalidMetadata)?,
    })
}
