//! Six exact original C# mail attachment *source classifications*.
//! This module does not allocate inventory, claim/receive a letter,
//! authorize access, prepare raw attachment bytes or encode a packet.

/// Symbolic source receiver family, not a receiver operation or proof that
/// a recipient has enough space or satisfies the original eligibility rules.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum OriginalMailReceiveFamily {
    OrdinaryMaterial,
    Creature,
    CreatureEgg,
    CreatureArtifact,
    CreatureFood,
    WeaponAvatar,
}

/// Fresh summary branch identified in current original C# source. In
/// particular, this is not an inferred client inventory type.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum OriginalFreshMailSummaryBranch {
    CreatureSpecific,
    GenericQuantityField,
    GenericEquipmentMarker,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct OriginalMailAttachmentSourceMetadata {
    template: u32,
    receive_family: OriginalMailReceiveFamily,
    fresh_summary_branch: OriginalFreshMailSummaryBranch,
}
impl OriginalMailAttachmentSourceMetadata {
    /// Static exact source IDs only, no general equipment-ID classification.
    pub const fn lookup(template: u32) -> Option<Self> {
        use OriginalFreshMailSummaryBranch as S;
        use OriginalMailReceiveFamily as R;
        let (receive_family, fresh_summary_branch) = match template {
            3300 => (R::OrdinaryMaterial, S::GenericQuantityField),
            63000 => (R::Creature, S::CreatureSpecific),
            63006 => (R::CreatureEgg, S::CreatureSpecific),
            63500 => (R::CreatureArtifact, S::GenericQuantityField),
            24 => (R::CreatureFood, S::GenericQuantityField),
            // Explicit original weapon avatar source. The current C# fresh
            // summary falls through the generic equipment-marker branch via
            // IsKnownEquipment, not a source-verified avatar display encoding.
            101600022 => (R::WeaponAvatar, S::GenericEquipmentMarker),
            _ => return None,
        };
        Some(Self {
            template,
            receive_family,
            fresh_summary_branch,
        })
    }

    pub const fn template(self) -> u32 {
        self.template
    }
    pub const fn receive_family(self) -> OriginalMailReceiveFamily {
        self.receive_family
    }
    pub const fn fresh_summary_branch(self) -> OriginalFreshMailSummaryBranch {
        self.fresh_summary_branch
    }
}

/// Only presence is described. Actual raw attachment data is not supplied,
/// interpreted, reconstructed or emitted.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ObservedMailRawPresence {
    Absent,
    Present,
    Unknown,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ObservedMailSummarySource {
    Fresh(OriginalFreshMailSummaryBranch),
    RetainedRawOverrideUnclassified,
    UnknownRawPresence,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct MailAttachmentSourceObservation {
    pub template: u32,
    pub raw_presence: ObservedMailRawPresence,
    /// This is an independently supplied descriptive original no-MOD
    /// catalog condition, not any form of authorization or user identity.
    pub original_unmodified_catalog_verified: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ObservedMailAttachmentSourceClassification {
    metadata: OriginalMailAttachmentSourceMetadata,
    summary_source: ObservedMailSummarySource,
}
impl ObservedMailAttachmentSourceClassification {
    pub const fn metadata(self) -> OriginalMailAttachmentSourceMetadata {
        self.metadata
    }
    pub const fn summary_source(self) -> ObservedMailSummarySource {
        self.summary_source
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MailAttachmentSourceObservationError {
    UnknownTemplate,
    UnverifiedSourceCatalog,
}

/// No receiver or display bytes are generated. Even for known IDs, a
/// preserved RawItem overrides the original fresh summary branch and
/// remains explicitly unclassified here.
pub fn observe_mail_attachment_source_classification(
    observed: MailAttachmentSourceObservation,
) -> Result<ObservedMailAttachmentSourceClassification, MailAttachmentSourceObservationError> {
    use MailAttachmentSourceObservationError as E;
    let metadata = OriginalMailAttachmentSourceMetadata::lookup(observed.template)
        .ok_or(E::UnknownTemplate)?;
    if !observed.original_unmodified_catalog_verified {
        return Err(E::UnverifiedSourceCatalog);
    }
    let summary_source = match observed.raw_presence {
        ObservedMailRawPresence::Absent => {
            ObservedMailSummarySource::Fresh(metadata.fresh_summary_branch())
        }
        ObservedMailRawPresence::Present => {
            ObservedMailSummarySource::RetainedRawOverrideUnclassified
        }
        ObservedMailRawPresence::Unknown => ObservedMailSummarySource::UnknownRawPresence,
    };
    Ok(ObservedMailAttachmentSourceClassification {
        metadata,
        summary_source,
    })
}
