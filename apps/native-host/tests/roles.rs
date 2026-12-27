use base64::{Engine, engine::general_purpose::STANDARD};
#[path = "support/appearance.rs"]
mod appearance;
use dof100_domain::native_encoded_name::{
    NativeEncodedRoleName, VERIFIED_NATIVE_NAME_PROFILE_ID, VerifiedNativeNameProfile,
};
use dof100_native_host::{
    adventure::NativeAdventureProfile,
    adventure_account::{normalized_account, note_login, weekly_dungeons_body},
    arad_catalog::AradCatalog,
    arad_packets::AradOverview,
    arad_progress::{advance_campaign, rollover_gabriel},
    arad_roster::synchronize_owned,
    arad_state::AradAccountState,
    challenges::ChallengeCatalog,
    elite::elite1762_body,
    entry_actor::{ActorContext, detailed_actor, scene_actor},
    entry_selection::ordinary_selection_bodies,
    entry_static::{TownLiteral, channel1_body, town86_body},
    inventory::{arad_inventory_body, main_bag_body},
    pet_inventory::{pet_bag_body, pet_details_body, read_pets},
    quests::{NativeQuestCatalog, QuestEnvironment},
    roster::roster_body,
    skills::{NativeTpCatalog, skill19_body},
    skins::{InstantEmotes, skin_packets},
    store::{
        AccountRecord, AccountRepository, CharacterRecord, NativeAccountSnapshot,
        NativeMysqlConfig, NativeMysqlStore,
    },
    worn_inventory::ordinary_worn13_and_weapon14,
};
use dof100_wire::{NativeCreation5Accepted, NativeCreation5Reply};
use mysql::{Conn, OptsBuilder, params, prelude::Queryable};
use serde_json::Value;
use std::io::Read;

fn name(text: &str) -> NativeEncodedRoleName {
    NativeEncodedRoleName::from_decoded(
        VerifiedNativeNameProfile::require(VERIFIED_NATIVE_NAME_PROFILE_ID).unwrap(),
        text,
    )
    .unwrap()
}
fn database() -> String {
    let db = std::env::var("RUST_ROLES_TEST_DATABASE").expect("fresh role schema in Actions");
    assert!(
        db.strip_prefix("dnf100_roles_rust_")
            .is_some_and(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
    );
    db
}
fn config() -> NativeMysqlConfig {
    NativeMysqlConfig::local(
        "127.0.0.1:33360".parse().unwrap(),
        &database(),
        "cn100_audit",
        std::env::var("RUST_AUTH_TEST_PASSWORD").unwrap(),
    )
    .unwrap()
}
fn sql() -> Conn {
    Conn::new(
        OptsBuilder::new()
            .ip_or_hostname(Some("127.0.0.1"))
            .tcp_port(33360)
            .prefer_socket(false)
            .db_name(Some(database()))
            .user(Some("cn100_audit"))
            .pass(Some(std::env::var("RUST_AUTH_TEST_PASSWORD").unwrap())),
    )
    .unwrap()
}
fn assert_row(actual: &CharacterRecord, expected: &CharacterRecord) {
    assert_eq!(
        (
            actual.id,
            &actual.account_id,
            actual.slot,
            &actual.name,
            actual.level,
            actual.job,
            actual.favorite_slot
        ),
        (
            expected.id,
            &expected.account_id,
            expected.slot,
            &expected.name,
            expected.level,
            expected.job,
            expected.favorite_slot
        )
    );
    assert_eq!(
        actual.state().unwrap(),
        expected.state().unwrap(),
        "persistent source state for {}",
        actual.name
    );
    assert_eq!(actual.other, expected.other);
}

#[test]
#[ignore = "real original C# creation and disposable native MySQL; GitHub Actions only"]
fn actual_csharp_creation_roster_and_atomic_native_records() {
    let path = std::env::var("CSHARP_AUTH_SOURCE_JSON").unwrap();
    assert!(std::fs::metadata(&path).unwrap().len() < 536_870_912);
    let source: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    let worn_cases = source["WornCases"].as_array().unwrap();
    assert!(worn_cases.len() >= 94);
    for (index, case) in worn_cases.iter().enumerate() {
        let row: CharacterRecord = serde_json::from_value(case["Row"].clone()).unwrap();
        let (worn, weapon) =
            ordinary_worn13_and_weapon14(&row, case["Now"].as_i64().unwrap()).unwrap();
        let pets = read_pets(&row).unwrap();
        for (key, actual) in [
            ("Worn", worn),
            ("Weapon", weapon),
            ("PetBag", pet_bag_body(&pets).unwrap()),
            ("PetDetails", pet_details_body(&pets).unwrap()),
        ] {
            assert_eq!(
                actual,
                STANDARD.decode(case[key].as_str().unwrap()).unwrap(),
                "actual original {key} case {index} job{}",
                row.job
            );
        }
    }
    println!(
        "NATIVE_WORN_PET_CSHARP_PASS cases={} cache=13,14 seals=canonical-and-legacy durability=source pets=actual",
        worn_cases.len()
    );
    let challenge_catalog = ChallengeCatalog::pinned().unwrap();
    let pinned_rules: Value = serde_json::from_slice(include_bytes!(
        "../resources/native-entry/challenge-rules.json"
    ))
    .unwrap();
    assert_eq!(
        pinned_rules, source["ChallengeMetadata"],
        "complete original 178 challenge rules"
    );
    let challenge_cases = source["ChallengeCases"].as_array().unwrap();
    assert_eq!(challenge_cases.len(), 6);
    for case in challenge_cases {
        let account = case["Account"].as_str().unwrap().to_owned();
        let snapshot = NativeAccountSnapshot {
            revision: 0,
            globals: serde_json::json!({"AdventureAccounts":{account.clone():case["Input"]}}),
            account: AccountRecord {
                id: account,
                created: 0,
                password_hash: None,
                other: Default::default(),
            },
            characters: serde_json::from_value(case["Rows"].clone()).unwrap(),
        };
        let result = challenge_catalog
            .refresh_roster(
                &snapshot,
                case["Now"].as_i64().unwrap(),
                AradCatalog::pinned().unwrap(),
            )
            .unwrap();
        assert_eq!(
            result.changed,
            case["Changed"].as_bool().unwrap(),
            "source challenge dirty flag case {}",
            case["Index"]
        );
        let mut actual = result.account.clone();
        let mut expected = case["After"].clone();
        let original: Value = serde_json::from_str(
            case["Input"]["ChallengeState"]
                .as_str()
                .filter(|s| !s.is_empty())
                .unwrap_or("{}"),
        )
        .unwrap();
        for data in [&mut actual, &mut expected] {
            let text = data["ChallengeState"].as_str().unwrap();
            data["ChallengeState"] = serde_json::from_str(text).unwrap();
            let ledger = &mut data["ChallengeState"];
            ledger["Claimed"]
                .as_array_mut()
                .unwrap()
                .sort_by_key(Value::as_i64);
            for field in ["Distinct", "GatheringTeams"] {
                for value in ledger[field].as_object_mut().unwrap().values_mut() {
                    value.as_array_mut().unwrap().sort_by_key(Value::as_i64);
                }
            }
        }
        for (id, date) in expected["ChallengeState"]["Finished"]
            .as_object_mut()
            .unwrap()
        {
            if original["Finished"].get(id).is_none() {
                assert!(
                    date.as_i64().unwrap() >= case["Before"].as_i64().unwrap()
                        && date.as_i64().unwrap() <= case["Now"].as_i64().unwrap()
                );
                *date = case["Now"].clone();
            }
        }
        assert_eq!(
            actual, expected,
            "actual source roster challenge case {}",
            case["Index"]
        );
        assert_eq!(
            challenge_catalog
                .has_unclaimed_awards(&result.account)
                .unwrap(),
            case["Unclaimed"].as_bool().unwrap()
        );
        for (visitor, key) in [(false, "Owner"), (true, "Visitor")] {
            assert_eq!(
                challenge_catalog
                    .notification1763(&result.account, visitor)
                    .unwrap(),
                STANDARD.decode(case[key].as_str().unwrap()).unwrap(),
                "original challenge notification case {} visitor={visitor}",
                case["Index"]
            );
        }
    }
    println!(
        "NATIVE_CHALLENGE_CSHARP_PASS cases=6 rules=178 owner-and-visitor=true observations=source claims=none"
    );
    let elite_cases = source["EliteCases"].as_array().unwrap();
    assert_eq!(elite_cases.len(), 6);
    for case in elite_cases {
        let account = case["Account"].as_str().unwrap().to_owned();
        let snapshot = NativeAccountSnapshot {
            revision: 0,
            globals: serde_json::json!({"AdventureAccounts":{account.clone():{"EliteState":case["EliteState"]}}}),
            account: AccountRecord {
                id: account,
                created: 0,
                password_hash: None,
                other: Default::default(),
            },
            characters: serde_json::from_value(case["Rows"].clone()).unwrap(),
        };
        assert_eq!(
            elite1762_body(&snapshot, case["Now"].as_i64().unwrap()).unwrap(),
            STANDARD.decode(case["Body"].as_str().unwrap()).unwrap(),
            "actual original elite party case {}",
            case["Index"]
        );
    }
    let weekly_cases = source["WeeklyCases"].as_array().unwrap();
    assert_eq!(weekly_cases.len(), 6);
    for (index, case) in weekly_cases.iter().enumerate() {
        assert_eq!(
            weekly_dungeons_body(&case["Account"]).unwrap().as_slice(),
            STANDARD.decode(case["Body"].as_str().unwrap()).unwrap(),
            "actual weekly read case {index}"
        );
    }
    println!(
        "NATIVE_ELITE_WEEKLY_CSHARP_PASS elite=6 weekly=6 holes=preserved deployed=source reset=view-only"
    );
    let skin_cases = source["SkinCases"].as_array().unwrap();
    assert_eq!(skin_cases.len(), 25);
    let skin_catalog = AradCatalog::pinned().unwrap();
    for case in skin_cases {
        let row: CharacterRecord = serde_json::from_value(case["Row"].clone()).unwrap();
        let old: Option<InstantEmotes> = serde_json::from_value(case["Emotes"].clone()).unwrap();
        let before = row.state_json.clone();
        let actual = skin_packets(&row, skin_catalog, old.as_ref()).unwrap();
        assert_eq!(actual.len(), 10);
        for (packet, expected) in actual.iter().zip(case["Packets"].as_array().unwrap()) {
            assert_eq!(
                u64::from(packet.opcode),
                expected["Opcode"].as_u64().unwrap()
            );
            assert_eq!(
                packet.body,
                STANDARD.decode(expected["Body"].as_str().unwrap()).unwrap(),
                "actual native skins case {} job{} opcode{}",
                case["Index"],
                row.job,
                packet.opcode
            );
        }
        assert_eq!(
            row.state_json, before,
            "view never rewrites retired choices"
        );
    }
    println!(
        "NATIVE_SKIN_CSHARP_PASS cases=25 notifications=10 jobs=16 selection-and-legacy=preserved"
    );
    let tp_catalog = NativeTpCatalog::pinned().unwrap();
    let pinned_tp: Value =
        serde_json::from_slice(include_bytes!("../resources/native-entry/tp-costs.json")).unwrap();
    assert_eq!(
        pinned_tp, source["SkillMetadata"],
        "original complete per-job TP costs"
    );
    let skill_cases = source["SkillCases"].as_array().unwrap();
    assert!(skill_cases.len() >= 93);
    for case in skill_cases {
        let row: CharacterRecord = serde_json::from_value(case["Row"].clone()).unwrap();
        assert_eq!(
            skill19_body(&row, tp_catalog, case["Contract"].as_bool().unwrap()).unwrap(),
            STANDARD.decode(case["Body"].as_str().unwrap()).unwrap(),
            "actual original N19 for {} job{} level{}",
            row.name,
            row.job,
            row.level
        );
    }
    println!(
        "NATIVE_SKILL_PANEL_CSHARP_PASS cases={} points=source fixed-ranks=true commands=preserved tp-costs=complete",
        skill_cases.len()
    );
    let entry = &source["Game"]["Entry"];
    let selected_row: CharacterRecord =
        serde_json::from_value(source["Game"]["Role"].clone()).unwrap();
    let selection = ordinary_selection_bodies(
        &selected_row,
        entry["Initial"]["BeforeMillis"].as_i64().unwrap() / 1000,
        true,
    )
    .unwrap();
    let initial_frames = entry["Initial"]["Frames"].as_array().unwrap();
    for (class, opcode, body) in [
        (1, 4, selection.reply4.as_slice()),
        (0, 36, selection.fatigue36.as_slice()),
        (0, 23, selection.area23.as_slice()),
        (0, 24, selection.self24.as_slice()),
    ] {
        let frame = initial_frames
            .iter()
            .map(|v| STANDARD.decode(v.as_str().unwrap()).unwrap())
            .find(|f| f[0] == class && u16::from_le_bytes([f[1], f[2]]) == opcode)
            .unwrap();
        assert_eq!(
            body,
            &frame[16..],
            "actual source admission component opcode {opcode}"
        );
    }
    println!(
        "NATIVE_SELECTION_COMPONENTS_CSHARP_PASS reply=4 fatigue=36 location=23,24 source=actual"
    );
    let quest_catalog = NativeQuestCatalog::from_source_json(
        &serde_json::to_vec(&source["QuestMetadata"]).unwrap(),
    )
    .unwrap();
    let pinned_quests = NativeQuestCatalog::pinned().unwrap();
    let pinned_metadata: Value = serde_json::from_slice(include_bytes!(
        "../resources/native-entry/quest-catalog.json"
    ))
    .unwrap();
    assert_eq!(
        pinned_metadata, source["QuestMetadata"],
        "pinned complete source quest metadata"
    );
    let empty_events = std::collections::BTreeSet::new();
    let quest_environment = QuestEnvironment {
        visible_events: &empty_events,
        sanctuary_week: -1,
    };
    let quest_cases = source["QuestCases"].as_array().unwrap();
    let progress_metadata: Value = serde_json::from_slice(include_bytes!(
        "../resources/native-entry/quest-progress.json"
    ))
    .unwrap();
    assert_eq!(
        progress_metadata, source["QuestProgressMetadata"],
        "complete original objective catalogs"
    );
    let progress_catalog =
        dof100_native_host::quest_progress::NativeQuestProgressCatalog::pinned().unwrap();
    let progress_cases = source["QuestProgressCases"].as_array().unwrap();
    assert_eq!(progress_cases.len(), 18);
    let mut progress_count = 0;
    let mut unsupported = 0;
    for case in progress_cases {
        let row: CharacterRecord = serde_json::from_value(case["Row"].clone()).unwrap();
        let view = dof100_native_host::quest_progress::NativeQuestProgressView::new(
            &row,
            &quest_catalog,
            progress_catalog,
            case["Now"].as_i64().unwrap(),
        )
        .unwrap();
        for result in case["Results"].as_array().unwrap() {
            let id = result["Id"].as_u64().unwrap() as u32;
            let actual = view.remaining(id);
            if result["Supported"].as_bool().unwrap() {
                assert_eq!(
                    actual.unwrap_or_else(|e| panic!("progress {} quest{id}: {e}", case["Name"])),
                    result["Remaining"].as_u64().unwrap() as u32,
                    "progress {} quest{id}",
                    case["Name"]
                );
            } else {
                assert!(
                    actual.is_err(),
                    "original unsupported {} quest{id}",
                    case["Name"]
                );
                unsupported += 1;
            }
            progress_count += 1;
        }
        let accepted = quest_catalog.effective_accepted(&row, false).unwrap();
        assert_eq!(
            accepted,
            serde_json::from_value::<Vec<u32>>(case["Accepted"].clone()).unwrap(),
            "effective accepted {}",
            case["Name"]
        );
        if let Some(body) = case["Active"].as_str() {
            assert_eq!(
                view.active561().unwrap(),
                STANDARD.decode(body).unwrap(),
                "original N561 {}",
                case["Name"]
            );
        } else {
            assert!(
                view.active561().is_err(),
                "original unsupported N561 {}",
                case["Name"]
            );
        }
    }
    assert!(progress_count >= 52000);
    println!(
        "NATIVE_QUEST_PROGRESS_CSHARP_PASS profiles={} objectives={progress_count} unsupported={unsupported} active=561 eligibility=source",
        progress_cases.len()
    );
    let daily_metadata: Value = serde_json::from_slice(include_bytes!(
        "../resources/native-entry/daily-quests.json"
    ))
    .unwrap();
    assert_eq!(
        daily_metadata["Ids"], source["DailyQuestIds"],
        "all original daily IDs including grade-only quests"
    );
    let fatigue_cases = source["FatigueCases"].as_array().unwrap();
    assert_eq!(fatigue_cases.len(), 52);
    for case in fatigue_cases {
        let now = case["Now"].as_i64().unwrap();
        let after =
            dof100_native_host::daily_fatigue::normalize_fatigue(&case["Before"], now).unwrap();
        assert_eq!(
            after, case["After"],
            "fatigue and daily quests {}",
            case["Name"]
        );
        assert_eq!(
            dof100_native_host::daily_fatigue::normalize_fatigue(&after, now).unwrap(),
            case["Repeat"],
            "repeat reset {}",
            case["Name"]
        );
    }
    println!(
        "NATIVE_DAILY_FATIGUE_CSHARP_PASS cases={} daily=103 boundary=CN06 legacy=true unknown=preserved repeat=idempotent",
        fatigue_cases.len()
    );
    let mail_items = source["Game"]["MailItems"].as_array().unwrap();
    assert_eq!(mail_items.len(), 260);
    for case in mail_items {
        let row: CharacterRecord = serde_json::from_value(case["Row"].clone()).unwrap();
        let actual = dof100_native_host::mailbox::level100_items(&row)
            .unwrap()
            .into_iter()
            .map(|(id, count)| serde_json::json!([id, count]))
            .collect::<Vec<_>>();
        assert_eq!(
            serde_json::json!(actual),
            case["Items"],
            "original level100 mail items {}",
            case["Name"]
        );
    }
    println!(
        "NATIVE_LEVEL100_MAIL_ITEMS_CSHARP_PASS cases=260 jobs=16 branches=16 exorcist=actual"
    );
    let ozma_cases = source["Game"]["OzmaCases"].as_array().unwrap();
    assert_eq!(ozma_cases.len(), 10);
    for case in ozma_cases {
        let row: CharacterRecord = serde_json::from_value(case["Row"].clone()).unwrap();
        assert_eq!(
            dof100_native_host::entry_dungeons::ozma_draft_body(&row).unwrap(),
            STANDARD.decode(case["Body"].as_str().unwrap()).unwrap(),
            "original Ozma draft {}",
            case["Name"]
        );
    }
    println!("NATIVE_OZMA_DRAFT_CSHARP_PASS cases=10 view=2071 mutations=none");
    let festival = &source["Game"]["Festivals"];
    let metadata: Value = serde_json::from_slice(include_bytes!(
        "../resources/native-entry/festival-defaults.json"
    ))
    .unwrap();
    assert_eq!(
        metadata, festival["Metadata"],
        "complete original festival defaults and grave jar names"
    );
    let catalog = dof100_native_host::festival::NativeFestivalCatalog::pinned().unwrap();
    let cases = festival["Cases"].as_array().unwrap();
    assert_eq!(cases.len(), 10);
    for case in cases {
        let account = catalog.normalize_account(Some(&case["Input"])).unwrap();
        assert_eq!(
            account, case["Account"],
            "canonical original account {}",
            case["Name"]
        );
        catalog.require_supported(&account).unwrap();
        let row: CharacterRecord = serde_json::from_value(case["Row"].clone()).unwrap();
        let roster: Vec<CharacterRecord> = serde_json::from_value(case["Roster"].clone()).unwrap();
        let packets = dof100_native_host::festival::roster_packets(
            &account,
            &row,
            &roster,
            case["Now"].as_i64().unwrap(),
        )
        .unwrap();
        let expected = case["Frames"].as_array().unwrap();
        assert_eq!(
            packets.len(),
            expected.len(),
            "original festival notification count {}",
            case["Name"]
        );
        for (packet, expected) in packets.iter().zip(expected) {
            let expected = STANDARD.decode(expected.as_str().unwrap()).unwrap();
            assert_eq!(
                packet.opcode,
                u16::from_le_bytes([expected[1], expected[2]])
            );
            assert_eq!(
                packet.body,
                expected[16..],
                "original festival body {} opcode {}",
                case["Name"],
                packet.opcode
            );
        }
    }
    println!(
        "NATIVE_FESTIVAL_VIEW_CSHARP_PASS cases=10 defaults=56 jars=40 insertion-order=original names=utf8 period=day,week mutation=none"
    );
    let pc_cases = festival["PcBuffCases"].as_array().unwrap();
    assert_eq!(pc_cases.len(), 12);
    for case in pc_cases {
        let expected = STANDARD.decode(case["Frame"].as_str().unwrap()).unwrap();
        let body = dof100_native_host::entry_static::pc_room_buff_body(
            case["Buff"].as_u64().unwrap() as u32,
            case["Now"].as_i64().unwrap(),
        )
        .unwrap();
        assert_eq!(
            body,
            expected[16..],
            "original PC buff clock {}",
            case["Name"]
        );
    }
    println!("NATIVE_PC_BUFF_CLOCK_CSHARP_PASS cases=12 expiry=next-CN06 grades=1249,1250");
    let guild = &source["Game"]["Guilds"];
    assert_eq!(
        guild["Defaults"]["Member"],
        dof100_native_host::guild::member_defaults()
    );
    assert_eq!(
        guild["Defaults"]["Group"],
        dof100_native_host::guild::group_defaults()
    );
    assert_eq!(
        guild["Defaults"]["Book"],
        dof100_native_host::guild::book_defaults()
    );
    assert_eq!(
        guild["Goals"],
        serde_json::json!(dof100_native_host::guild_packets::GOALS.to_vec())
    );
    assert_eq!(
        guild["BenefitNpcs"],
        serde_json::json!(dof100_native_host::guild_packets::benefit_npcs())
    );
    let cases = guild["Cases"].as_array().unwrap();
    assert_eq!(cases.len(), 14);
    for case in cases {
        let row: CharacterRecord = serde_json::from_value(case["Row"].clone()).unwrap();
        let roster: Vec<CharacterRecord> = serde_json::from_value(case["Roster"].clone()).unwrap();
        let globals = serde_json::json!({"Guilds":case["Before"],"AdventureAccounts":case["AdventureAccounts"]});
        let plan = dof100_native_host::guild::NativeGuildEntry::prepare(
            &globals,
            &row,
            &roster,
            case["Now"].as_i64().unwrap(),
            &dof100_native_host::guild::GuildRuntime::default(),
        )
        .unwrap();
        assert_eq!(
            serde_json::json!(plan.scene_guild),
            case["SceneGuild"],
            "guild scene {}",
            case["Name"]
        );
        assert_eq!(
            serde_json::json!(plan.scene_circle),
            case["SceneCircle"],
            "circle scene {}",
            case["Name"]
        );
        assert_eq!(
            plan.book.as_ref().unwrap_or(&case["Before"]),
            &case["After"],
            "guild ledger {}",
            case["Name"]
        );
        let final_row: CharacterRecord = serde_json::from_value(case["FinalRow"].clone()).unwrap();
        assert_eq!(
            plan.row.state().unwrap(),
            final_row.state().unwrap(),
            "guild cleanup {}",
            case["Name"]
        );
        let frames = case["Frames"].as_array().unwrap();
        assert_eq!(
            plan.packets.len(),
            frames.len(),
            "guild frame count {}",
            case["Name"]
        );
        for (packet, frame) in plan.packets.iter().zip(frames) {
            let expected = STANDARD.decode(frame.as_str().unwrap()).unwrap();
            assert_eq!(
                packet.opcode,
                u16::from_le_bytes([expected[1], expected[2]]),
                "guild opcode {}",
                case["Name"]
            );
            assert_eq!(
                packet.body,
                expected[16..],
                "guild body {} opcode {}",
                case["Name"],
                packet.opcode
            );
        }
        let repeat_globals = serde_json::json!({"Guilds":case["After"],"AdventureAccounts":case["AdventureAccounts"]});
        let repeat = dof100_native_host::guild::NativeGuildEntry::prepare(
            &repeat_globals,
            &plan.row,
            &roster,
            case["Now"].as_i64().unwrap(),
            &dof100_native_host::guild::GuildRuntime {
                online: Default::default(),
                circles: plan.circles,
            },
        )
        .unwrap();
        assert_eq!(
            repeat.book.as_ref().unwrap_or(&case["After"]),
            &case["RepeatAfter"],
            "repeated guild ledger {}",
            case["Name"]
        );
        let repeat_row: CharacterRecord =
            serde_json::from_value(case["RepeatRow"].clone()).unwrap();
        assert_eq!(repeat.row.state().unwrap(), repeat_row.state().unwrap());
        let frames = case["RepeatFrames"].as_array().unwrap();
        assert_eq!(
            repeat.packets.len(),
            frames.len(),
            "repeated guild frame count {}",
            case["Name"]
        );
        for (packet, frame) in repeat.packets.iter().zip(frames) {
            let expected = STANDARD.decode(frame.as_str().unwrap()).unwrap();
            assert_eq!(
                packet.opcode,
                u16::from_le_bytes([expected[1], expected[2]])
            );
            assert_eq!(
                packet.body,
                expected[16..],
                "repeated guild body {} opcode {}",
                case["Name"],
                packet.opcode
            );
        }
    }
    println!(
        "NATIVE_GUILD_LOGIN_CSHARP_PASS cases=28 owner=cross-account ledger=actual expiry=partial,locked,empty circles=ordered,normalized,cached facilities=advance,contract"
    );
    let source_appearance = &source["Game"]["Appearance"];
    use dof100_native_host::avatar_inventory::{Avatar, AvatarOptionCatalog};
    assert_eq!(
        AvatarOptionCatalog::metadata().unwrap(),
        source_appearance["Metadata"]
    );
    let catalog = AvatarOptionCatalog::pinned().unwrap();
    let profiles = source_appearance["Cases"].as_array().unwrap();
    assert_eq!(profiles.len(), 20);
    for case in profiles {
        let input: CharacterRecord = serde_json::from_value(case["Input"].clone()).unwrap();
        let row: CharacterRecord = serde_json::from_value(case["Row"].clone()).unwrap();
        let now = case["Now"].as_i64().unwrap();
        assert_eq!(
            catalog.normalize(&input).unwrap().state().unwrap(),
            row.state().unwrap(),
            "actual avatar repair {}",
            case["Name"]
        );
        let context = ActorContext {
            region: 99,
            channel: 14,
            adventure_name: "",
            adventure_level: case["AdventureLevel"].as_u64().unwrap() as u8,
            has_room: true,
            black_diamond: false,
            skill_contract: false,
            speech_standing: 0,
            guild_id: 0,
            guild_group: 0,
        };
        for (key, mut actual) in [
            ("Scene", scene_actor(&row, &context, now).unwrap()),
            (
                "Selected",
                detailed_actor(&row, &context, false, now).unwrap(),
            ),
            ("Town", detailed_actor(&row, &context, true, now).unwrap()),
            (
                "AvatarBag",
                dof100_native_host::avatar_inventory::bag_body(&row, now).unwrap(),
            ),
        ] {
            let expected = STANDARD.decode(case[key].as_str().unwrap()).unwrap();
            if key == "AvatarBag" || matches!(key, "Town" | "Selected") {
                appearance::normalize(&mut actual, &expected, key != "AvatarBag");
                assert_eq!(
                    actual, expected,
                    "original appearance {} {key}",
                    case["Name"]
                );
            } else {
                assert_eq!(actual, expected, "original scene {}", case["Name"]);
            }
        }
        let (worn, _) = ordinary_worn13_and_weapon14(&row, now).unwrap();
        assert_eq!(
            worn,
            STANDARD.decode(case["Worn"].as_str().unwrap()).unwrap(),
            "original avatar-excluding worn cache {}",
            case["Name"]
        );
        let pets = read_pets(&row).unwrap();
        assert_eq!(
            pet_bag_body(&pets).unwrap(),
            STANDARD.decode(case["PetBag"].as_str().unwrap()).unwrap()
        );
        assert_eq!(
            pet_details_body(&pets).unwrap(),
            STANDARD
                .decode(case["PetDetails"].as_str().unwrap())
                .unwrap()
        );
        assert_eq!(
            roster_body(&[row], 50, now).unwrap(),
            STANDARD.decode(case["Roster"].as_str().unwrap()).unwrap()
        );
    }
    let expiries = source_appearance["ExpiryCases"].as_array().unwrap();
    assert_eq!(expiries.len(), 25);
    for case in expiries {
        let period = case["Period"].as_i64().unwrap() as i32;
        let started = case["Started"].as_i64().unwrap();
        let now = case["Now"].as_i64().unwrap();
        let (value, end) =
            dof100_native_host::avatar_inventory::expiry(period, started, now).unwrap();
        assert_eq!(u64::from(value), case["AvatarValue"].as_u64().unwrap());
        assert_eq!(u64::from(end), case["ExpiresAt"].as_u64().unwrap());
        let a = Avatar {
            slot: 3,
            item: 101500001,
            period,
            started,
            count: 1,
            ability: 65537,
        };
        assert_eq!(
            dof100_native_host::avatar_inventory::bag_row(&a, now).unwrap(),
            STANDARD.decode(case["Bag"].as_str().unwrap()).unwrap()
        );
        assert_eq!(
            dof100_native_host::avatar_inventory::actor_row(
                3, 101500001, period, started, 65537, now
            )
            .unwrap(),
            STANDARD.decode(case["Actor"].as_str().unwrap()).unwrap()
        );
    }
    println!(
        "NATIVE_APPEARANCE_CSHARP_PASS profiles=20 expiry=25 repair=complete-source scene=variable aura=dye pets=real inventory=actual"
    );
    let source_craft = &source["Game"]["Craft"];
    use dof100_native_host::craft::{CraftState, NativeCraftCatalog, NativeCraftView};
    assert_eq!(
        NativeCraftCatalog::metadata().unwrap(),
        source_craft["Metadata"]
    );
    assert_eq!(
        serde_json::to_value(CraftState::default()).unwrap(),
        source_craft["Metadata"]["Default"]
    );
    let cases = source_craft["Cases"].as_array().unwrap();
    assert_eq!(cases.len(), 33);
    for case in cases {
        let row: CharacterRecord = serde_json::from_value(case["Row"].clone()).unwrap();
        let now = case["Now"].as_i64().unwrap();
        let view = NativeCraftView::read(&row.state().unwrap()).unwrap();
        assert_eq!(
            serde_json::to_value(&view.states).unwrap(),
            case["State"],
            "original complete craft records {}",
            case["Name"]
        );
        assert_eq!(
            serde_json::to_value(&view.abilities).unwrap(),
            case["Abilities"],
            "original legacy array abilities {}",
            case["Name"]
        );
        let reparsed = view
            .states
            .keys()
            .map(|key| (*key, view.reparsed_differs(*key)))
            .collect::<std::collections::BTreeMap<_, _>>();
        assert_eq!(
            serde_json::to_value(reparsed).unwrap(),
            case["ReparsedDiffers"],
            "original craft record refresh semantics {}",
            case["Name"]
        );
        let context = ActorContext {
            region: 99,
            channel: 14,
            adventure_name: "",
            adventure_level: case["AdventureLevel"].as_u64().unwrap() as u8,
            has_room: true,
            black_diamond: false,
            skill_contract: false,
            speech_standing: 0,
            guild_id: 0,
            guild_group: 0,
        };
        for (key, actual) in [
            ("Scene", scene_actor(&row, &context, now).unwrap()),
            ("Town", detailed_actor(&row, &context, true, now).unwrap()),
            (
                "Selected",
                detailed_actor(&row, &context, false, now).unwrap(),
            ),
        ] {
            assert_eq!(
                actual,
                STANDARD.decode(case[key].as_str().unwrap()).unwrap(),
                "actual original crafted actor {} {key}",
                case["Name"]
            );
        }
        for (raw, key, op) in [
            ("RawMain", "Main", 13),
            ("RawWorn", "Worn", 13),
            ("RawWeapon", "Weapon", 14),
        ] {
            let mut body = STANDARD.decode(case[raw].as_str().unwrap()).unwrap();
            view.project_packet(0, op, &mut body).unwrap();
            assert_eq!(
                body,
                STANDARD.decode(case[key].as_str().unwrap()).unwrap(),
                "actual original craft projection {} {key}",
                case["Name"]
            );
        }
        let (worn, weapon) = ordinary_worn13_and_weapon14(&row, now).unwrap();
        assert_eq!(
            worn,
            STANDARD.decode(case["Worn"].as_str().unwrap()).unwrap(),
            "full projected worn producer {}",
            case["Name"]
        );
        assert_eq!(
            weapon,
            STANDARD.decode(case["Weapon"].as_str().unwrap()).unwrap()
        );
        assert_eq!(
            roster_body(&[row], 50, now).unwrap(),
            STANDARD.decode(case["Roster"].as_str().unwrap()).unwrap()
        );
    }
    println!(
        "NATIVE_CRAFT_DISPLAY_CSHARP_PASS profiles=33 groups=122 cards=actual actor=exact cache=exact growth=visible-only metadata=preserved"
    );
    use dof100_native_host::medal_rune::{
        MedalRuneCatalog, medal_inventory, migrate_medals, talisman_inventory, worn_updates,
    };
    let source_medal = &source["Game"]["MedalRune"];
    assert_eq!(
        MedalRuneCatalog::metadata().unwrap(),
        source_medal["Metadata"]
    );
    let cases = source_medal["Cases"].as_array().unwrap();
    assert_eq!(cases.len(), 16);
    for case in cases {
        let input: CharacterRecord = serde_json::from_value(case["Input"].clone()).unwrap();
        let row: CharacterRecord = serde_json::from_value(case["Row"].clone()).unwrap();
        let now = case["Now"].as_i64().unwrap();
        assert_eq!(
            migrate_medals(&input, now).unwrap().state().unwrap(),
            row.state().unwrap(),
            "original medal migration {}",
            case["Name"]
        );
        let context = ActorContext {
            region: 99,
            channel: 14,
            adventure_name: "",
            adventure_level: case["AdventureLevel"].as_u64().unwrap() as u8,
            has_room: true,
            black_diamond: false,
            skill_contract: false,
            speech_standing: 0,
            guild_id: 0,
            guild_group: 0,
        };
        for (key, actual) in [
            ("Scene", scene_actor(&row, &context, now).unwrap()),
            ("Town", detailed_actor(&row, &context, true, now).unwrap()),
            (
                "Selected",
                detailed_actor(&row, &context, false, now).unwrap(),
            ),
            (
                "Roster",
                roster_body(std::slice::from_ref(&row), 50, now).unwrap(),
            ),
            ("Medals", medal_inventory(&row).unwrap()),
            ("Talismans", talisman_inventory(&row).unwrap()),
            ("Worn", ordinary_worn13_and_weapon14(&row, now).unwrap().0),
        ] {
            assert_eq!(
                actual,
                STANDARD.decode(case[key].as_str().unwrap()).unwrap(),
                "actual original dedicated inventory {} {key}",
                case["Name"]
            );
        }
        let mut delta = STANDARD
            .decode(case["RawMedalUpdate"].as_str().unwrap())
            .unwrap();
        NativeCraftView::read(&row.state().unwrap())
            .unwrap()
            .project_packet(0, 14, &mut delta)
            .unwrap();
        assert_eq!(
            delta,
            STANDARD
                .decode(case["MedalUpdate"].as_str().unwrap())
                .unwrap(),
            "actual dedicated N14 projection {}",
            case["Name"]
        );
        let expected = case["WornUpdates"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| STANDARD.decode(v.as_str().unwrap()).unwrap())
            .collect::<Vec<_>>();
        assert_eq!(worn_updates(&row).unwrap(), expected);
    }
    println!(
        "NATIVE_MEDAL_RUNE_CSHARP_PASS profiles=16 migration=exact bags=38,46 actor=exact hidden=preserved"
    );
    assert!(quest_cases.len() >= 93);
    for case in quest_cases {
        let row: CharacterRecord = serde_json::from_value(case["Row"].clone()).unwrap();
        let actual = quest_catalog.available(&row, &quest_environment).unwrap();
        assert_eq!(
            pinned_quests.available(&row, &quest_environment).unwrap(),
            actual
        );
        let expected: Vec<u32> = serde_json::from_value(case["Available"].clone()).unwrap();
        assert_eq!(
            actual,
            expected,
            "actual native available quests for {} job{} grow{} level{}",
            row.name,
            row.job,
            row.state().unwrap()["grow_type"],
            row.level
        );
        let completed: Vec<u32> = serde_json::from_value(case["CompletedIds"].clone()).unwrap();
        assert_eq!(quest_catalog.effective_completed(&row).unwrap(), completed);
        let mut source_plain = Vec::new();
        flate2::read::ZlibDecoder::new(
            STANDARD
                .decode(case["Completed"].as_str().unwrap())
                .unwrap()
                .as_slice(),
        )
        .read_to_end(&mut source_plain)
        .unwrap();
        assert_eq!(
            quest_catalog.completed342_plain(&row).unwrap(),
            source_plain,
            "source completed flags for {}",
            row.name
        );
        let mut roundtrip = Vec::new();
        flate2::read::ZlibDecoder::new(quest_catalog.completed342_body(&row).unwrap().as_slice())
            .read_to_end(&mut roundtrip)
            .unwrap();
        assert_eq!(roundtrip, source_plain, "native compressed completion view");
        let wire = quest_catalog.entry_view(&row, &quest_environment).unwrap();
        assert_eq!(
            wire.available_quest21(),
            STANDARD.decode(case["Body21"].as_str().unwrap()).unwrap()
        );
    }
    println!(
        "NATIVE_QUEST_AVAILABILITY_CSHARP_PASS rows={} catalog=original completed=view-only",
        quest_cases.len()
    );
    for literal in TownLiteral::ALL {
        assert_eq!(
            literal.body(),
            STANDARD
                .decode(
                    source["Game"]["Constants"][literal.name()]
                        .as_str()
                        .unwrap()
                )
                .unwrap(),
            "source literal {}",
            literal.name()
        );
    }
    assert_eq!(
        town86_body(1),
        STANDARD
            .decode(source["Game"]["Constants"]["Town86"].as_str().unwrap())
            .unwrap()
    );
    let channel = &source["Game"]["ChannelTime"];
    let body = STANDARD.decode(channel["Body"].as_str().unwrap()).unwrap();
    assert_eq!(body.len(), 28);
    let mut time = 0u32;
    for (i, byte) in body[13..18].iter().enumerate() {
        time |= u32::from(byte & 127) << (i * 7);
    }
    assert!(
        i64::from(time) >= channel["Before"].as_i64().unwrap()
            && i64::from(time) <= channel["After"].as_i64().unwrap()
    );
    assert_eq!(channel1_body(99, 14, i64::from(time)).unwrap(), body);
    println!("NATIVE_ENTRY_LITERALS_CSHARP_PASS fragments=13 channel-time=actual actor-id=dynamic");
    let account_cases = source["AdventureAccountCases"].as_array().unwrap();
    assert_eq!(account_cases.len(), 8);
    for case in account_cases {
        let previous = (!case["Input"].is_null()).then_some(&case["Input"]);
        let now = case["Now"].as_i64().unwrap();
        assert_eq!(
            normalized_account(previous, now).unwrap(),
            case["Normalized"],
            "source AdventureAccount period case {}",
            case["Index"]
        );
        let mut actual = note_login(previous, now).unwrap();
        let mut expected = case["After"].clone();
        for data in [&mut actual, &mut expected] {
            let text = data["ChallengeState"].as_str().unwrap();
            if !text.is_empty() {
                data["ChallengeState"] = serde_json::from_str(text).unwrap();
            }
        }
        if actual["ChallengeState"].is_object() {
            let old_text = previous
                .and_then(|v| v["ChallengeState"].as_str())
                .unwrap_or("");
            let old: Value = if old_text.is_empty() {
                serde_json::json!({})
            } else {
                serde_json::from_str(old_text).unwrap()
            };
            for (id, date) in expected["ChallengeState"]["Finished"]
                .as_object_mut()
                .unwrap()
            {
                if old["Finished"].get(id).is_none() {
                    let time = date.as_i64().unwrap();
                    assert!(time >= case["Before"].as_i64().unwrap() && time <= now);
                    *date = serde_json::json!(now);
                }
            }
        }
        assert_eq!(
            actual, expected,
            "source native login/account save case {}",
            case["Index"]
        );
    }
    println!(
        "NATIVE_ADVENTURE_ACCOUNT_CSHARP_PASS cases=8 login-save=actual balance-and-receipts=preserved"
    );
    assert_eq!(
        serde_json::to_value(AradAccountState::read_native(None).unwrap()).unwrap(),
        entry["AradDefaults"]
    );
    let raw = entry["AfterWorld"]["Globals"]["AdventureAccounts"]["tcp_account"]["AradState"]
        .as_str()
        .unwrap();
    let restored = AradAccountState::read_native(Some(raw)).unwrap();
    let catalog =
        AradCatalog::from_source_json(&serde_json::to_vec(&source["Metadata"]).unwrap()).unwrap();
    let pinned = AradCatalog::pinned().unwrap();
    assert_eq!(
        pinned.arad_roster.gear_power, catalog.arad_roster.gear_power,
        "pinned original metadata equals fresh actual source"
    );
    for list in &catalog.skins {
        let saved = pinned
            .skins
            .iter()
            .find(|v| (v.kind, v.job, v.trained) == (list.kind, list.job, list.trained))
            .unwrap();
        assert_eq!(
            saved.ids, list.ids,
            "actual skin catalog {} job{} trained{}",
            list.kind, list.job, list.trained
        );
    }
    assert!(catalog.arad_roster.normal.len() > 50 && catalog.arad_roster.special.len() > 50);
    let game_role: CharacterRecord =
        serde_json::from_value(source["Game"]["Role"].clone()).unwrap();
    let gear = game_role.state().unwrap()["equipment"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| catalog.item_power(r[1].as_u64().unwrap() as u32))
        .sum::<i32>();
    assert_eq!(
        gear, restored.roster.heroes[0].base_power,
        "original complete anti-evil metadata"
    );
    assert_eq!(catalog.unit_level(&restored.roster.heroes[0]), 1);
    assert!(catalog.template(&restored.roster.heroes[0]).is_some());
    let arad_cases = source["Game"]["AradCases"].as_array().unwrap();
    let material_cases = source["Game"]["AradMaterialCases"].as_array().unwrap();
    assert_eq!(material_cases.len(), 4);
    for case in material_cases {
        assert_eq!(
            arad_inventory_body(&case["Materials"]).unwrap(),
            STANDARD.decode(case["Body"].as_str().unwrap()).unwrap(),
            "original account material case {}",
            case["Index"]
        );
    }
    println!("NATIVE_ARAD_MATERIALS_CSHARP_PASS cases=4 slots=original balances=distinct");
    assert_eq!(arad_cases.len(), 9);
    for case in arad_cases {
        let state: AradAccountState = serde_json::from_value(case["State"].clone()).unwrap();
        let before = state.clone();
        let characters: Vec<CharacterRecord> =
            serde_json::from_value(case["Characters"].clone()).unwrap();
        let view = AradOverview {
            state: &state,
            characters: &characters,
            team_level: case["TeamLevel"].as_i64().unwrap() as i32,
            team_coins: case["TeamCoins"].as_i64().unwrap() as i32,
            today: case["Today"].as_i64().unwrap() as i32,
            region: case["Region"].as_u64().unwrap() as u8,
        };
        let actual = view.initial_notifications(pinned).unwrap();
        let expected = case["Packets"].as_array().unwrap();
        assert_eq!(actual.len(), 9);
        for (packet, expected) in actual.iter().zip(expected) {
            assert_eq!(
                u64::from(packet.opcode),
                expected["Opcode"].as_u64().unwrap()
            );
            assert_eq!(
                packet.body,
                STANDARD.decode(expected["Body"].as_str().unwrap()).unwrap(),
                "Arad case {} opcode {}",
                case["Index"],
                packet.opcode
            );
        }
        for (heroes, key) in [(true, "HeroUpdate"), (false, "MercenaryUpdate")] {
            assert_eq!(
                view.members(pinned, heroes, true).unwrap(),
                STANDARD.decode(case[key].as_str().unwrap()).unwrap(),
                "Arad update case {}",
                case["Index"]
            );
        }
        assert_eq!(
            state, before,
            "rendering preserves run, reward and wallet state"
        );
    }
    println!(
        "NATIVE_ARAD_PACKETS_CSHARP_PASS cases=9 notifications=9 active-and-ready-raid=true render=read-only"
    );
    let progress_cases = source["Game"]["AradProgressCases"].as_array().unwrap();
    let sync_cases = source["Game"]["AradSyncCases"].as_array().unwrap();
    assert_eq!(sync_cases.len(), 6);
    for case in sync_cases {
        let state: AradAccountState = serde_json::from_value(case["Before"].clone()).unwrap();
        let characters: Vec<CharacterRecord> =
            serde_json::from_value(case["Characters"].clone()).unwrap();
        let actual =
            synchronize_owned(&state, &characters, &catalog, case["Now"].as_i64().unwrap())
                .unwrap();
        assert_eq!(
            serde_json::to_value(actual).unwrap(),
            case["After"],
            "actual original Arad roster sync case {}",
            case["Index"]
        );
    }
    println!("NATIVE_ARAD_SYNC_CSHARP_PASS cases=6 progress-preserved=true avatars-and-jade=true");
    assert_eq!(progress_cases.len(), 10);
    for case in progress_cases {
        let mut state: AradAccountState = serde_json::from_value(case["Before"].clone()).unwrap();
        let before = state.clone();
        rollover_gabriel(&mut state, case["Today"].as_i64().unwrap() as i32);
        state.campaign = advance_campaign(
            &state.campaign,
            &catalog,
            case["Now"].as_i64().unwrap(),
            case["Online"].as_bool().unwrap(),
        )
        .unwrap();
        let mut actual = serde_json::to_value(&state).unwrap();
        let expected_state: AradAccountState =
            serde_json::from_value(case["After"].clone()).unwrap();
        let mut expected = serde_json::to_value(expected_state).unwrap();
        if case["Randomized"].as_bool().unwrap() {
            // Independent draws; compare every deterministic receipt/reward field.
            assert!(
                catalog
                    .campaign
                    .areas
                    .iter()
                    .any(|a| a.mode == 2 && a.region == state.campaign.limit_region)
            );
            for area in catalog.campaign.areas.iter().filter(|a| a.mode == 0) {
                assert_eq!(state.campaign.daily_attributes[&area.region].len(), 3);
            }
            for raid in &catalog.campaign.raids {
                assert_eq!(
                    state.campaign.daily_attributes[&raid.id].len(),
                    raid.attributes
                );
            }
            for traits in state.campaign.daily_attributes.values() {
                assert!((1..15).contains(&traits[0]));
                assert!((15..20).contains(&traits[1]));
                assert!((20..24).contains(&traits[2]));
                assert!(traits.iter().all(|v| (1..24).contains(v)));
                assert_eq!(
                    traits
                        .iter()
                        .collect::<std::collections::BTreeSet<_>>()
                        .len(),
                    traits.len()
                );
            }
            for (&area, &index) in &state.campaign.formation {
                assert!(index >= 0 && (index as usize) < catalog.campaign.formations[&area].len());
            }
            for field in ["LimitRegion", "DailyAttributes", "Formation"] {
                actual["Campaign"].as_object_mut().unwrap().remove(field);
                expected["Campaign"].as_object_mut().unwrap().remove(field);
            }
        }
        assert_eq!(
            actual, expected,
            "actual source Arad advance case {}",
            case["Index"]
        );
        assert_eq!(
            state.roster, before.roster,
            "overview cannot credit or recruit"
        );
        assert_eq!(state.skills, before.skills);
    }
    println!(
        "NATIVE_ARAD_PROGRESS_CSHARP_PASS cases=10 online-offline=true rollover=day,week rewards=unchanged"
    );
    assert_eq!(
        serde_json::to_value(&restored).unwrap(),
        serde_json::from_str::<Value>(raw).unwrap(),
        "preserve actual C# randomized campaign and roster"
    );
    for bad in [
        "null",
        "{",
        "{\"Skills\":[0,0]}",
        "{\"Campaign\":null}",
        "{\"Roster\":null}",
    ] {
        assert!(AradAccountState::read_native(Some(bad)).is_err());
    }
    println!("NATIVE_ARAD_RESTORE_CSHARP_PASS defaults=actual randomized=preserved corrupt=reject");
    let store = NativeMysqlStore::initialize_empty(config()).unwrap();
    for raw in source["Accounts"].as_array().unwrap() {
        let account: AccountRecord = serde_json::from_value(raw.clone()).unwrap();
        assert!(
            store
                .create_account(
                    &account.id,
                    account.password_hash.as_deref().unwrap(),
                    account.created
                )
                .unwrap()
        );
    }
    let mut sql = sql();
    let mut count = 0;
    for step in source["RoleSteps"].as_array().unwrap() {
        let account = step["Account"].as_str().unwrap();
        let encoded = name(step["Name"].as_str().unwrap());
        let now = step["Now"].as_i64().unwrap();
        let slots = step["Slots"].as_u64().unwrap() as u16;
        let row = store
            .create_character(
                account,
                &encoded,
                step["Job"].as_u64().unwrap() as u8,
                step["RawBranch"].as_u64().unwrap() as u8,
                slots,
                now,
            )
            .unwrap();
        let roster = store.characters(account).unwrap();
        let reply = if let Some(row) = row {
            let expected: CharacterRecord = serde_json::from_value(step["Row"].clone()).unwrap();
            assert_row(&row, &expected);
            let index = roster.iter().position(|r| r.id == row.id).unwrap() as u16;
            NativeCreation5Reply::Accepted(
                NativeCreation5Accepted::new(index, encoded.raw()).unwrap(),
            )
            .encode()
        } else {
            assert!(
                step["Row"].is_null(),
                "source created role {}",
                encoded.decoded()
            );
            NativeCreation5Reply::Rejected20.encode()
        };
        assert_eq!(
            reply,
            STANDARD.decode(step["Ack"].as_str().unwrap()).unwrap(),
            "C5 acknowledgement {count}"
        );
        assert_eq!(
            roster_body(&roster, slots, now).unwrap(),
            STANDARD.decode(step["Roster"].as_str().unwrap()).unwrap(),
            "N2 roster {count}"
        );
        let (revision, globals): (i64, String) = sql
            .query_first("SELECT revision,globals_json FROM cn100_world WHERE singleton=1")
            .unwrap()
            .unwrap();
        assert_eq!(revision, step["Revision"].as_i64().unwrap());
        assert_eq!(
            serde_json::from_str::<Value>(&globals).unwrap(),
            step["Globals"],
            "source world after {}",
            encoded.decoded()
        );
        count += 1;
    }
    assert!(
        count >= 79,
        "every canonical career and raw alias must execute"
    );
    for projection in source["Projections"].as_array().unwrap() {
        let row: CharacterRecord = serde_json::from_value(projection["Row"].clone()).unwrap();
        assert_eq!(
            roster_body(&[row], 50, 1798300000).unwrap(),
            STANDARD
                .decode(projection["Roster"].as_str().unwrap())
                .unwrap()
        );
    }
    let actors = source["Actors"].as_array().unwrap();
    assert!(actors.len() >= 79);
    for vector in actors {
        let row: CharacterRecord = serde_json::from_value(vector["Row"].clone()).unwrap();
        let context = ActorContext {
            region: 99,
            channel: 14,
            adventure_name: "",
            adventure_level: vector["AdventureLevel"].as_u64().unwrap() as u8,
            has_room: true,
            black_diamond: false,
            skill_contract: false,
            speech_standing: 0,
            guild_id: 0,
            guild_group: 0,
        };
        for (label, body) in [
            ("Scene", scene_actor(&row, &context, 0)),
            ("Selected", detailed_actor(&row, &context, false, 0)),
            ("Town", detailed_actor(&row, &context, true, 0)),
        ] {
            let body = body.unwrap_or_else(|e| {
                panic!(
                    "{label} projection failed for {} job{} level{}: {e}",
                    row.name, row.job, row.level
                )
            });
            let expected = STANDARD.decode(vector[label].as_str().unwrap()).unwrap();
            assert_eq!(
                body.len(),
                expected.len(),
                "{label} length {} job{} level{}",
                row.name,
                row.job,
                row.level
            );
            for (at, (&actual, &expected)) in body.iter().zip(&expected).enumerate() {
                assert_eq!(
                    actual, expected,
                    "{label} byte {at} {} job{} level{}",
                    row.name, row.job, row.level
                );
            }
        }
    }
    println!(
        "NATIVE_ACTOR_CSHARP_PASS rows={} views=3 source=current-role",
        actors.len()
    );
    let profiles = source["Profiles"].as_array().unwrap();
    assert_eq!(profiles.len(), 6);
    for (case, profile) in profiles.iter().enumerate() {
        let account = profile["Account"].as_str().unwrap();
        // Import actual source snapshots only into this disposable test schema;
        // the runtime continues to read ordinary native SQL records itself.
        let mut tx = sql.start_transaction(mysql::TxOpts::default()).unwrap();
        for raw in profile["Rows"].as_array().unwrap() {
            let row: CharacterRecord = serde_json::from_value(raw.clone()).unwrap();
            assert_eq!(row.account_id, account);
            tx.exec_drop("UPDATE cn100_characters SET snapshot_json=:snapshot WHERE character_id=:id AND account_id=:owner",
                params!{"snapshot"=>serde_json::to_string(&row).unwrap(),"id"=>row.id,"owner"=>account}).unwrap();
        }
        tx.exec_drop("UPDATE cn100_world SET revision=:revision,globals_json=:globals WHERE singleton=1",
            params!{"revision"=>profile["Revision"].as_i64().unwrap(),"globals"=>profile["Globals"].to_string()}).unwrap();
        tx.commit().unwrap();
        let snapshot = store.account_snapshot(account).unwrap();
        let view =
            NativeAdventureProfile::from_snapshot(&snapshot, profile["Now"].as_i64().unwrap())
                .unwrap();
        assert_eq!(u64::from(view.level), profile["Level"].as_u64().unwrap());
        let body = view.info_body(0, false).unwrap();
        let expected = STANDARD.decode(profile["Body"].as_str().unwrap()).unwrap();
        assert_eq!(
            body.len(),
            expected.len(),
            "adventure profile {case} length"
        );
        for (at, (&actual, &expected)) in body.iter().zip(&expected).enumerate() {
            assert_eq!(actual, expected, "adventure profile {case} byte {at}");
        }
        assert_eq!(
            view.name_body().unwrap(),
            STANDARD
                .decode(profile["NameBody"].as_str().unwrap())
                .unwrap()
        );
    }
    println!(
        "NATIVE_ADVENTURE_PROFILE_CSHARP_PASS cases={} source=native-world",
        profiles.len()
    );
    let bags = source["Bags"].as_array().unwrap();
    assert_eq!(bags.len(), 4);
    for (case, bag) in bags.iter().enumerate() {
        let row: CharacterRecord = serde_json::from_value(bag["Raw"].clone()).unwrap();
        sql.exec_drop("UPDATE cn100_characters SET snapshot_json=:json WHERE character_id=:id AND account_id=:owner",
            params!{"json"=>serde_json::to_string(&row).unwrap(),"id"=>row.id,"owner"=>&row.account_id}).unwrap();
        sql.exec_drop("UPDATE cn100_world SET revision=:revision,globals_json=:globals WHERE singleton=1",
            params!{"revision"=>bag["Revision"].as_i64().unwrap(),"globals"=>bag["Globals"].to_string()}).unwrap();
        let snapshot = store.account_snapshot(&row.account_id).unwrap();
        let row = snapshot.characters.iter().find(|r| r.id == row.id).unwrap();
        let body = main_bag_body(&snapshot, row, 0).unwrap();
        let expected = STANDARD.decode(bag["Body"].as_str().unwrap()).unwrap();
        assert_eq!(body.len(), expected.len(), "native main bag {case} length");
        for (at, (&actual, &expected)) in body.iter().zip(&expected).enumerate() {
            assert_eq!(actual, expected, "native main bag {case} byte {at}");
        }
    }
    println!(
        "NATIVE_MAIN_BAG_CSHARP_PASS cases={} shared=one-pool seals=actual durability=complete-catalog",
        bags.len()
    );
    let revision = store.world_revision().unwrap();
    let before = store.characters("existing").unwrap();
    sql.query_drop("CREATE TRIGGER reject_role_world BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated role rollback'").unwrap();
    assert!(
        store
            .create_character("existing", &name("rollback"), 0, 0, 50, 1798300000)
            .is_err()
    );
    assert_eq!(store.characters("existing").unwrap(), before);
    assert_eq!(store.world_revision().unwrap(), revision);
    sql.query_drop("DROP TRIGGER reject_role_world").unwrap();
    let handles: Vec<_> = ["existing", "new_account"]
        .into_iter()
        .map(|account| {
            std::thread::spawn(move || {
                NativeMysqlStore::open(config())
                    .unwrap()
                    .create_character(account, &name("race_role"), 0, 0, 50, 1798300000)
                    .unwrap()
                    .is_some()
            })
        })
        .collect();
    assert_eq!(
        handles
            .into_iter()
            .map(|h| u8::from(h.join().unwrap()))
            .sum::<u8>(),
        1
    );
    assert_eq!(store.world_revision().unwrap(), revision + 1);
    // A stale allocator catches up to the highest durable id; it never reuses it.
    sql.query_drop("UPDATE cn100_world SET globals_json=JSON_SET(globals_json,'$.NextCharId',1) WHERE singleton=1").unwrap();
    let maximum: Option<u16> = sql
        .query_first("SELECT MAX(character_id) FROM cn100_characters")
        .unwrap()
        .unwrap();
    let allocated = store
        .create_character("existing", &name("next_id"), 0, 0, 50, 1798300000)
        .unwrap()
        .unwrap();
    assert_eq!(allocated.id, maximum.unwrap() + 1);
    let before_revision = store.world_revision().unwrap();
    sql.exec_drop("UPDATE cn100_world SET globals_json=JSON_SET(globals_json,'$.NextCharId',:next) WHERE singleton=1",params!{"next"=>65536}).unwrap();
    assert!(
        store
            .create_character("existing", &name("exhausted"), 0, 0, 50, 1798300000)
            .unwrap()
            .is_none()
    );
    assert!(
        store
            .create_character("missing", &name("missing"), 0, 0, 50, 1798300000)
            .unwrap()
            .is_none()
    );
    assert_eq!(store.world_revision().unwrap(), before_revision);
    let reopened = NativeMysqlStore::open(config()).unwrap();
    assert_eq!(
        reopened.characters("existing").unwrap(),
        store.characters("existing").unwrap()
    );
    println!(
        "NATIVE_ROLES_CSHARP_MYSQL_PASS steps={count} rollback=actual names=global duplicate=concurrent ids=no-wrap reopen=durable"
    );
}
