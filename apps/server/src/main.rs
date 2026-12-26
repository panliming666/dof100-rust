//! 合成测试入口。本阶段没有网络监听，也不处理真实客户端连接。

use dof100_domain::{
    AccountId, Character, CharacterId, DungeonId, FatigueDay, FatigueState, InventoryError,
    InventoryRules, ItemChange, ItemId, OrdinaryDungeonCatalog, Product, ProductCatalog, ProductId,
    PurchaseLine, QuestCatalog, QuestDefinition, QuestId, QuestProgress, QuestSignal, QuestStep,
    VerifiedQuestEvent,
};
use dof100_server::{
    CONTENT_STAGE_ENV, CharacterQuestEvent, CharacterRef, CharacterService, Command, ErrorCode,
    HostContentStageConfig, OrdinaryEntryEvent, OrdinaryEntryService, QuestService, Response,
};
use dof100_storage::{
    CharacterInventoryRepository, CharacterPurchaseRepository, CharacterRepository,
    CharacterVersion, InventoryBatchError, MemoryCharacterRepository, PurchaseTransactionError,
    StoreError,
};
use std::{error::Error, io, num::NonZeroU64, process::ExitCode};

fn self_test() -> Result<(), Box<dyn Error>> {
    let owner = AccountId::new(1)?;
    let foreign_owner = AccountId::new(2)?;
    let id = CharacterId::new(1)?;
    let store = MemoryCharacterRepository::default();
    let initial = store.create(Character::new(id, owner, "合成角色".into())?)?;
    let mut next = initial.state.clone();
    next.credit_gold(100)?;
    next.spend_gold(25)?;
    let saved = store.save(initial.revision, next)?;
    let correct = saved.revision == 1
        && saved.state.gold() == 75
        && store.load(owner, id)? == saved
        && store.load(foreign_owner, id) == Err(StoreError::NotFound)
        && store.save(initial.revision, initial.state) == Err(StoreError::RevisionConflict);
    if !correct {
        return Err(io::Error::other("synthetic storage self-test failed").into());
    }
    println!("SELF_TEST_PASS revision=1 gold=75 backend=memory network=disabled");
    Ok(())
}

fn inventory_self_test() -> Result<(), Box<dyn Error>> {
    let store = MemoryCharacterRepository::default();
    let owner = AccountId::new(1)?;
    let id = CharacterId::new(1)?;
    let first = ItemId::new(1)?;
    let second = ItemId::new(2)?;
    let rules = InventoryRules::new(2, [(first, 5), (second, 3)])?;
    let initial = store.create(Character::new(id, owner, "合成背包".into())?)?;
    let version = CharacterVersion {
        owner,
        id,
        revision: initial.revision,
    };
    let batch = [
        ItemChange::Grant {
            item: first,
            quantity: 2,
        },
        ItemChange::Grant {
            item: first,
            quantity: 2,
        },
        ItemChange::Grant {
            item: second,
            quantity: 3,
        },
    ];
    let committed = store.apply_inventory_batch(version, &rules, &batch)?;
    let after_version = CharacterVersion {
        revision: committed.revision,
        ..version
    };
    let over_capacity = [ItemChange::Grant {
        item: first,
        quantity: 2,
    }];
    let correct = committed.revision == 1
        && committed.state.gold() == 0
        && committed.state.inventory().quantity(first) == 4
        && committed.state.inventory().quantity(second) == 3
        && committed.state.inventory().occupied_slots(&rules)? == 2
        && store.apply_inventory_batch(version, &rules, &batch)
            == Err(InventoryBatchError::Store(StoreError::RevisionConflict))
        && store.apply_inventory_batch(after_version, &rules, &over_capacity)
            == Err(InventoryBatchError::Domain(
                InventoryError::CapacityExceeded { capacity: 2 },
            ))
        && store.load(owner, id)? == committed;
    if !correct {
        return Err(io::Error::other("synthetic inventory self-test failed").into());
    }
    println!(
        "INVENTORY_SELF_TEST_PASS revision=1 slots=2 items=7 gold=0 backend=memory network=disabled"
    );
    Ok(())
}

fn purchase_self_test() -> Result<(), Box<dyn Error>> {
    let store = MemoryCharacterRepository::default();
    let owner = AccountId::new(1)?;
    let id = CharacterId::new(1)?;
    let first = ItemId::new(1)?;
    let second = ItemId::new(2)?;
    let alpha = ProductId::new(1)?;
    let beta = ProductId::new(2)?;
    let rules = InventoryRules::new(2, [(first, 5), (second, 3)])?;
    let catalog = ProductCatalog::new([
        Product {
            id: alpha,
            item: first,
            gold_per_unit: 10,
            items_per_unit: 2,
        },
        Product {
            id: beta,
            item: second,
            gold_per_unit: 15,
            items_per_unit: 3,
        },
    ])?;
    let initial = store.create(Character::restore(id, owner, "合成购买".into(), 1, 100)?)?;
    let version = CharacterVersion {
        owner,
        id,
        revision: initial.revision,
    };
    let lines = [
        PurchaseLine {
            product: alpha,
            units: 2,
        },
        PurchaseLine {
            product: beta,
            units: 1,
        },
    ];
    let receipt = store.purchase(version, &catalog, &rules, &lines)?;
    let correct = receipt.gold_spent == 35
        && receipt.character.revision == 1
        && receipt.character.state.gold() == 65
        && receipt.character.state.inventory().quantity(first) == 4
        && receipt.character.state.inventory().quantity(second) == 3
        && store.purchase(version, &catalog, &rules, &lines)
            == Err(PurchaseTransactionError::Store(
                StoreError::RevisionConflict,
            ))
        && store.load(owner, id)? == receipt.character;
    if !correct {
        return Err(io::Error::other("synthetic purchase self-test failed").into());
    }
    println!(
        "PURCHASE_SELF_TEST_PASS revision=1 spent=35 gold=65 items=7 backend=memory network=disabled"
    );
    Ok(())
}

fn service_self_test() -> Result<(), Box<dyn Error>> {
    let store = MemoryCharacterRepository::default();
    let owner = AccountId::new(1)?;
    let other = AccountId::new(2)?;
    let id = CharacterId::new(1)?;
    let item = ItemId::new(1)?;
    let product = ProductId::new(1)?;
    let rules = InventoryRules::new(1, [(item, 4)])?;
    let catalog = ProductCatalog::new([Product {
        id: product,
        item,
        gold_per_unit: 5,
        items_per_unit: 2,
    }])?;
    let initial = store.create(Character::restore(id, owner, "合成服务".into(), 1, 40)?)?;
    let expected = CharacterVersion {
        owner,
        id,
        revision: initial.revision,
    };
    let service = CharacterService::new(&store, &catalog, &rules);
    let command = Command::Purchase {
        expected,
        lines: vec![PurchaseLine { product, units: 2 }],
    };
    let Ok(Response::Purchased {
        character,
        gold_spent,
    }) = service.execute(owner, command.clone())
    else {
        return Err(io::Error::other("synthetic service purchase failed").into());
    };
    let correct = gold_spent == 10
        && character.revision == 1
        && character.state.gold() == 30
        && character.state.inventory().quantity(item) == 4
        && service.execute(other, command.clone()) == Err(ErrorCode::CharacterUnavailable)
        && service.execute(owner, command) == Err(ErrorCode::Conflict)
        && service.execute(owner, Command::Read(CharacterRef { owner, id }))
            == Ok(Response::Character(character));
    if !correct {
        return Err(io::Error::other("synthetic service self-test failed").into());
    }
    println!("SERVICE_SELF_TEST_PASS revision=1 gold=30 items=4 backend=memory network=disabled");
    Ok(())
}

fn quest_self_test() -> Result<(), Box<dyn Error>> {
    let store = MemoryCharacterRepository::default();
    let owner = AccountId::new(1)?;
    let id = CharacterId::new(1)?;
    let item = ItemId::new(1)?;
    let quest = QuestId::new(1)?;
    let npc = QuestSignal::NpcDialogue(NonZeroU64::new(1).unwrap());
    let rules = InventoryRules::new(1, [(item, 4)])?;
    let catalog = QuestCatalog::new([QuestDefinition {
        id: quest,
        prerequisites: vec![],
        steps: vec![QuestStep {
            signal: npc,
            materials: vec![],
            rewards: vec![(item, 2)],
            reward_gold: 5,
        }],
    }])?;
    let initial = store.create(Character::new(id, owner, "合成任务".into())?)?;
    let key = CharacterVersion {
        owner,
        id,
        revision: initial.revision,
    };
    let service = QuestService::new(&store, &catalog, &rules);
    let Ok(Response::Character(started)) = service.start_trusted(owner, key, quest) else {
        return Err(io::Error::other("synthetic quest activation failed").into());
    };
    let key = CharacterVersion {
        revision: started.revision,
        ..key
    };
    let event = CharacterQuestEvent {
        owner,
        character: id,
        quest,
        step: 0,
        event: VerifiedQuestEvent {
            id: NonZeroU64::new(1).unwrap(),
            signal: npc,
        },
    };
    let Ok(Response::Character(completed)) = service.advance_trusted(owner, key, event) else {
        return Err(io::Error::other("synthetic quest advance failed").into());
    };
    let next = CharacterVersion {
        revision: completed.revision,
        ..key
    };
    let correct = completed.revision == 2
        && completed.state.gold() == 5
        && completed.state.inventory().quantity(item) == 2
        && completed.state.quests().progress(quest) == Some(QuestProgress::Completed)
        && service.advance_trusted(owner, next, event) == Err(ErrorCode::Conflict)
        && store.load(owner, id)? == completed;
    if !correct {
        return Err(io::Error::other("synthetic quest self-test failed").into());
    }
    println!("QUEST_SELF_TEST_PASS revision=2 gold=5 items=2 backend=memory network=disabled");
    Ok(())
}

fn fatigue_self_test() -> Result<(), Box<dyn Error>> {
    let store = MemoryCharacterRepository::default();
    let owner = AccountId::new(1)?;
    let id = CharacterId::new(1)?;
    let dungeon = DungeonId::new(1)?;
    let catalog = OrdinaryDungeonCatalog::new([dungeon])?;
    let mut state = Character::new(id, owner, "合成疲劳".into())?;
    state.initialize_fatigue(FatigueState::fresh(FatigueDay::from_unix_seconds(0)))?;
    let initial = store.create(state)?;
    let key = CharacterVersion {
        owner,
        id,
        revision: initial.revision,
    };
    let service = OrdinaryEntryService::new(&store, &catalog, || 0);
    let event = OrdinaryEntryEvent {
        owner,
        character: id,
        dungeon,
        entry_id: NonZeroU64::new(1).unwrap(),
    };
    let Ok(receipt) = service.admit_trusted(owner, key, event) else {
        return Err(io::Error::other("ordinary fatigue transaction failed").into());
    };
    let correct = receipt.character.revision == 1
        && receipt.character.state.fatigue().map(|s| s.remaining()) == Some(155)
        && receipt.notification
            == dof100_wire::ServerBody::Fatigue {
                used: 1,
                limit: 156,
            }
        && service.admit_trusted(owner, key, event) == Err(ErrorCode::Conflict);
    if !correct {
        return Err(io::Error::other("ordinary fatigue self-test failed").into());
    }
    println!(
        "FATIGUE_SELF_TEST_PASS revision=1 remaining=155 used=1 limit=156 backend=memory network=disabled"
    );
    Ok(())
}

fn cli_output(message: std::fmt::Arguments<'_>) -> ExitCode {
    use std::io::Write;

    let mut stdout = io::stdout().lock();
    match writeln!(stdout, "{message}").and_then(|()| stdout.flush()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            let _ = writeln!(io::stderr().lock(), "failed to write CLI output: {error}");
            ExitCode::FAILURE
        }
    }
}

fn cli_usage_error(message: std::fmt::Arguments<'_>) -> ExitCode {
    use std::io::Write;

    // Even if stderr is unavailable, invalid input remains a usage error.
    let _ = writeln!(io::stderr().lock(), "{message}");
    ExitCode::from(2)
}

fn content_stage_check() -> ExitCode {
    match HostContentStageConfig::from_environment() {
        Ok(config) => cli_output(format_args!(
            "CONTENT_STAGE_CHECK_PASS requested={} level_cap={} configuration_only=true network=disabled",
            config.requested().max_level(),
            config.requested_policy().max_level()
        )),
        Err(error) => cli_usage_error(format_args!(
            "{CONTENT_STAGE_ENV}: invalid configuration ({error:?}); expected 86, 90, 95 or 100"
        )),
    }
}

fn main() -> ExitCode {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    match args.as_slice() {
        [flag] if flag == "--self-test" => match self_test() {
            Ok(()) => ExitCode::SUCCESS,
            Err(error) => {
                eprintln!("{error}");
                ExitCode::FAILURE
            }
        },
        [flag] if flag == "--inventory-self-test" => match inventory_self_test() {
            Ok(()) => ExitCode::SUCCESS,
            Err(error) => {
                eprintln!("{error}");
                ExitCode::FAILURE
            }
        },
        [flag] if flag == "--purchase-self-test" => match purchase_self_test() {
            Ok(()) => ExitCode::SUCCESS,
            Err(error) => {
                eprintln!("{error}");
                ExitCode::FAILURE
            }
        },
        [flag] if flag == "--service-self-test" => match service_self_test() {
            Ok(()) => ExitCode::SUCCESS,
            Err(error) => {
                eprintln!("{error}");
                ExitCode::FAILURE
            }
        },
        [flag] if flag == "--quest-self-test" => match quest_self_test() {
            Ok(()) => ExitCode::SUCCESS,
            Err(error) => {
                eprintln!("{error}");
                ExitCode::FAILURE
            }
        },
        [flag] if flag == "--fatigue-self-test" => match fatigue_self_test() {
            Ok(()) => ExitCode::SUCCESS,
            Err(error) => {
                eprintln!("{error}");
                ExitCode::FAILURE
            }
        },
        [flag] if flag == "--content-stage-check" => content_stage_check(),
        [flag] if flag == "--version" => {
            cli_output(format_args!("dof100-server {}", env!("CARGO_PKG_VERSION")))
        }
        [] => cli_output(format_args!(
            "dof100-server: foundation only. Use --self-test, --inventory-self-test, --purchase-self-test, --service-self-test, --quest-self-test, --fatigue-self-test, --content-stage-check or --version."
        )),
        [flag] if flag == "--help" || flag == "-h" => cli_output(format_args!(
            "dof100-server: foundation only. Use --self-test, --inventory-self-test, --purchase-self-test, --service-self-test, --quest-self-test, --fatigue-self-test, --content-stage-check or --version."
        )),
        _ => cli_usage_error(format_args!("unsupported arguments; use --help")),
    }
}
