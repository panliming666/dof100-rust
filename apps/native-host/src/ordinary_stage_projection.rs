//! Pure stage restriction projection for a resolved original ordinary C16 plan.
//! No caller, registration, transport, store, route permission or grant.
//! The existing ordinary3_entry::plan remains the source business authority.
use crate::{
    ordinary_catalog, ordinary3_entry::Ordinary3Plan, room_loading::RoomRuntime,
    store::CharacterRecord,
};
use dof100_domain::{
    content_stage::ContentStage,
    native_stage_manifest::{StageContentKey, StageManifest},
    native_stage_ordinary_catalog::OrdinaryDungeonIdentity,
    stage_launch_policy::{DungeonStageRestriction, StageLaunch},
};

/// Additional restriction only, never an admission proof. A future caller must
/// establish the real current owner, release and account qualification from
/// existing trusted game facts, not from a client request or this result.
/// It must compare the actual resolved source candidate before any existing
/// remember_public_town write, then recheck the exact fresh candidate in the
/// existing locked transaction. A staged non-base result is unresolved here;
/// do not use this scoped helper as a generic route classifier.
///
/// Legacy preserves the original plan result without further checks. In
/// explicit staged mode only a current, known, resolved ordinary *base* mode
/// can be projected: a dungeon number never reinterprets an active story
/// quest or maze. Ordinary Anton/Luke layout facts are metadata only; this
/// ordinary3 entry planner cannot create those routes.
pub fn project_resolved_ordinary_base(
    launch: StageLaunch,
    qualified: Option<ContentStage>,
    manifest: &StageManifest,
    previous_role: &CharacterRecord,
    previous_runtime: &RoomRuntime,
    original: &Ordinary3Plan,
) -> DungeonStageRestriction {
    use DungeonStageRestriction as D;

    if !original.admitted {
        return D::ExistingDenied;
    }
    if launch == StageLaunch::Legacy {
        return D::NoAdditionalRestriction;
    }

    let candidate = &original.character;
    let after = &original.runtime;
    let mut same_role = candidate.clone();
    same_role.state_json = previous_role.state_json.clone();
    if same_role != *previous_role
        || previous_runtime.phase != "Town"
        || after.phase != "DungeonSelect"
        || after.pre_dungeon_town != previous_runtime.town
        || after.pre_dungeon_area != previous_runtime.area
        || after.pre_dungeon_x != previous_runtime.x
        || after.pre_dungeon_y != previous_runtime.y
        || after.pre_dungeon_dir != previous_runtime.dir
        || after.siroco_chain_quest != 0
        || after.active_dungeon_route.is_some()
    {
        return D::UnknownDungeonRequirement;
    }

    let identity = OrdinaryDungeonIdentity::Base {
        dungeon: after.dungeon_id,
    };
    let Some(facts) = identity.source_facts() else {
        return D::UnknownDungeonRequirement;
    };
    if previous_runtime.town != facts.source_town
        || previous_runtime.area != facts.source_area
        || after.dungeon_difficulty != facts.source_fixed_difficulty
        || !ordinary_catalog::native_ordinary(after.dungeon_id)
        || ordinary_catalog::base_map(after.dungeon_id, after.map_id).ok() != Some(true)
        || after
            .pending_room
            .is_none_or(|room| room[2] != after.map_id)
    {
        return D::UnknownDungeonRequirement;
    }

    // Candidate consistency only: actual source success confirmation is not
    // supplied by the client, and does not itself grant any stage authority.
    let mut expected_ack = vec![1, 3];
    expected_ack.extend(candidate.id.to_le_bytes());
    let mut acknowledgements = original
        .packets
        .iter()
        .filter(|packet| packet.class == 1 && packet.opcode == 16);
    if acknowledgements
        .next()
        .is_none_or(|packet| packet.body != expected_ack)
        || acknowledgements.next().is_some()
    {
        return D::UnknownDungeonRequirement;
    }

    launch.evaluate_existing(
        qualified,
        previous_role.level,
        manifest,
        StageContentKey::OrdinaryDungeon(identity),
        true,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::town_entry::EntryPacket;
    use dof100_domain::native_stage_manifest::StageRule;
    use std::collections::BTreeMap;

    // Synthetic source-shaped *comparison labels* for a pure unit test. No
    // actual selected role or source eligibility is asserted or created.
    fn comparison_fixture() -> (CharacterRecord, RoomRuntime, Ordinary3Plan) {
        let role = CharacterRecord {
            id: 1,
            account_id: "unit-comparison-only".to_owned(),
            slot: 0,
            name: "unit-comparison-only".to_owned(),
            level: 2,
            job: 2,
            state_json: "{}".to_owned(),
            favorite_slot: 0,
            other: BTreeMap::new(),
        };
        let before = RoomRuntime {
            phase: "Town".to_owned(),
            town: 38,
            area: 2,
            ..Default::default()
        };
        let mut candidate = role.clone();
        candidate.state_json = r#"{"fatigue":155}"#.to_owned();
        let after = RoomRuntime {
            phase: "DungeonSelect".to_owned(),
            dungeon_id: 3,
            map_id: 58548,
            pending_room: Some([0, 0, 58548]),
            pre_dungeon_town: 38,
            pre_dungeon_area: 2,
            ..Default::default()
        };
        let mut ack = vec![1, 3];
        ack.extend(role.id.to_le_bytes());
        let original = Ordinary3Plan {
            character: candidate,
            runtime: after,
            packets: vec![EntryPacket {
                class: 1,
                opcode: 16,
                body: ack,
                compressed: false,
            }],
            admitted: true,
        };
        (role, before, original)
    }

    #[test]
    fn existing_base_plan_remains_unclassified_without_explicit_rule() {
        use DungeonStageRestriction as D;
        let (role, runtime, original) = comparison_fixture();
        let staged = StageLaunch::Staged {
            release_highest: ContentStage::Level86,
        };
        let empty = StageManifest::default();
        let before_role = original.character.clone();
        let before_runtime = original.runtime.clone();
        let before_ack = original.packets[0].body.clone();
        assert_eq!(
            project_resolved_ordinary_base(
                StageLaunch::Legacy,
                None,
                &empty,
                &role,
                &runtime,
                &original,
            ),
            D::NoAdditionalRestriction,
        );
        assert_eq!(
            project_resolved_ordinary_base(
                staged,
                Some(ContentStage::Level86),
                &empty,
                &role,
                &runtime,
                &original,
            ),
            D::UnknownDungeonRequirement,
        );
        let manifest = StageManifest::from_server_config(&[StageRule {
            key: StageContentKey::OrdinaryDungeon(OrdinaryDungeonIdentity::Base { dungeon: 3 }),
            // Fictional operator comparison input, not a historical stage claim.
            required_stage: ContentStage::Level86,
        }])
        .unwrap();
        assert_eq!(
            project_resolved_ordinary_base(
                staged,
                Some(ContentStage::Level86),
                &manifest,
                &role,
                &runtime,
                &original,
            ),
            D::NoAdditionalRestriction,
        );
        assert_eq!(
            project_resolved_ordinary_base(staged, None, &manifest, &role, &runtime, &original,),
            D::UnknownAccountQualification,
        );
        assert!(original.character == before_role);
        assert!(original.runtime == before_runtime);
        assert!(original.packets[0].body == before_ack);
    }

    #[test]
    fn existing_denial_and_non_base_mode_are_not_reclassified() {
        use DungeonStageRestriction as D;
        let (role, runtime, mut original) = comparison_fixture();
        let staged = StageLaunch::Staged {
            release_highest: ContentStage::Level100,
        };
        let manifest = StageManifest::from_server_config(&[StageRule {
            key: StageContentKey::OrdinaryDungeon(OrdinaryDungeonIdentity::Base { dungeon: 3 }),
            required_stage: ContentStage::Level86,
        }])
        .unwrap();
        original.admitted = false;
        assert_eq!(
            project_resolved_ordinary_base(
                staged,
                Some(ContentStage::Level86),
                &manifest,
                &role,
                &runtime,
                &original,
            ),
            D::ExistingDenied,
        );
        assert_eq!(
            project_resolved_ordinary_base(
                StageLaunch::Legacy,
                None,
                &manifest,
                &role,
                &runtime,
                &original,
            ),
            D::ExistingDenied,
        );
        original.admitted = true;
        original.runtime.siroco_chain_quest = 3146;
        assert_eq!(
            project_resolved_ordinary_base(
                staged,
                Some(ContentStage::Level86),
                &manifest,
                &role,
                &runtime,
                &original,
            ),
            D::UnknownDungeonRequirement,
        );
        original.runtime.siroco_chain_quest = 0;
        original.runtime.active_dungeon_route = Some(serde_json::json!({"Quest":3146,"Maze":2}));
        assert_eq!(
            project_resolved_ordinary_base(
                staged,
                Some(ContentStage::Level86),
                &manifest,
                &role,
                &runtime,
                &original,
            ),
            D::UnknownDungeonRequirement,
        );
        original.runtime.active_dungeon_route = None;
        original.runtime.map_id = 76131;
        original.runtime.pending_room = Some([0, 0, 76131]);
        assert_eq!(
            project_resolved_ordinary_base(
                staged,
                Some(ContentStage::Level86),
                &manifest,
                &role,
                &runtime,
                &original,
            ),
            D::UnknownDungeonRequirement,
        );
        original.runtime.map_id = 58548;
        original.runtime.pending_room = Some([0, 0, 58548]);
        original.character.account_id = "different-comparison-label".to_owned();
        assert_eq!(
            project_resolved_ordinary_base(
                staged,
                Some(ContentStage::Level86),
                &manifest,
                &role,
                &runtime,
                &original,
            ),
            D::UnknownDungeonRequirement,
        );
        original.character.account_id = role.account_id.clone();
        original.packets[0].body[0] = 0;
        assert_eq!(
            project_resolved_ordinary_base(
                staged,
                Some(ContentStage::Level86),
                &manifest,
                &role,
                &runtime,
                &original,
            ),
            D::UnknownDungeonRequirement,
        );
    }
}
