use OriginalFreshMailSummaryBranch as S;
use OriginalMailReceiveFamily as R;
use dof100_domain::native_mail_attachment_source_metadata::*;

const ORIGINAL_SIX: [(u32, R, S); 6] = [
    (3300, R::OrdinaryMaterial, S::GenericQuantityField),
    (63000, R::Creature, S::CreatureSpecific),
    (63006, R::CreatureEgg, S::CreatureSpecific),
    (63500, R::CreatureArtifact, S::GenericQuantityField),
    (24, R::CreatureFood, S::GenericQuantityField),
    (101600022, R::WeaponAvatar, S::GenericEquipmentMarker),
];

fn observation(
    template: u32,
    raw_presence: ObservedMailRawPresence,
) -> MailAttachmentSourceObservation {
    MailAttachmentSourceObservation {
        template,
        raw_presence,
        original_unmodified_catalog_verified: true,
    }
}

#[test]
fn exact_six_original_templates_receiver_family_and_source_branch_are_distinct() {
    for (template, receive_family, branch) in ORIGINAL_SIX {
        let metadata = OriginalMailAttachmentSourceMetadata::lookup(template).unwrap();
        assert_eq!(metadata.template(), template);
        assert_eq!(metadata.receive_family(), receive_family);
        assert_eq!(metadata.fresh_summary_branch(), branch);
        let result = observe_mail_attachment_source_classification(observation(
            template,
            ObservedMailRawPresence::Absent,
        ))
        .unwrap();
        assert_eq!(result.metadata(), metadata);
        assert_eq!(
            result.summary_source(),
            ObservedMailSummarySource::Fresh(branch)
        );
    }
    // Pet food and artifacts share the fresh generic source branch with
    // ordinary materials, even though their symbolic receive families differ.
    let food = OriginalMailAttachmentSourceMetadata::lookup(24).unwrap();
    let artifact = OriginalMailAttachmentSourceMetadata::lookup(63500).unwrap();
    let material = OriginalMailAttachmentSourceMetadata::lookup(3300).unwrap();
    assert_ne!(food.receive_family(), artifact.receive_family());
    assert_ne!(artifact.receive_family(), material.receive_family());
    assert_eq!(food.fresh_summary_branch(), artifact.fresh_summary_branch());
    assert_eq!(
        artifact.fresh_summary_branch(),
        material.fresh_summary_branch()
    );
}

#[test]
fn avatar_current_generic_source_is_not_the_creature_specific_or_logical_count_branch() {
    let avatar = OriginalMailAttachmentSourceMetadata::lookup(101600022).unwrap();
    assert_eq!(avatar.receive_family(), R::WeaponAvatar);
    assert_eq!(avatar.fresh_summary_branch(), S::GenericEquipmentMarker);
    // No raw or client display correctness follows from this branch fact.
}

#[test]
fn retained_raw_overrides_or_unknown_presence_remain_explicitly_unclassified() {
    for (template, receive_family, _) in ORIGINAL_SIX {
        for (presence, expected) in [
            (
                ObservedMailRawPresence::Present,
                ObservedMailSummarySource::RetainedRawOverrideUnclassified,
            ),
            (
                ObservedMailRawPresence::Unknown,
                ObservedMailSummarySource::UnknownRawPresence,
            ),
        ] {
            let original = observation(template, presence);
            let result = observe_mail_attachment_source_classification(original).unwrap();
            assert_eq!(result.metadata().receive_family(), receive_family);
            assert_eq!(result.summary_source(), expected);
            assert_eq!(original.raw_presence, presence);
        }
    }
}

#[test]
fn outside_closed_templates_and_unverified_catalog_do_not_infer_classification() {
    use MailAttachmentSourceObservationError as E;
    // Do not classify a neighboring template or assume equipment ranges
    // are sufficient merely because the original selected six are known.
    for template in [
        0,
        25,
        3221,
        63001,
        63007,
        63501,
        101600021,
        101600023,
        u32::MAX,
    ] {
        assert_eq!(OriginalMailAttachmentSourceMetadata::lookup(template), None);
        assert_eq!(
            observe_mail_attachment_source_classification(observation(
                template,
                ObservedMailRawPresence::Absent
            )),
            Err(E::UnknownTemplate)
        );
    }
    for (template, _, _) in ORIGINAL_SIX {
        assert_eq!(
            observe_mail_attachment_source_classification(MailAttachmentSourceObservation {
                original_unmodified_catalog_verified: false,
                ..observation(template, ObservedMailRawPresence::Absent)
            }),
            Err(E::UnverifiedSourceCatalog)
        );
    }
}
