//! 合成测试入口。本阶段没有网络监听，也不处理真实客户端连接。

use dof100_domain::{AccountId, Character, CharacterId};
use dof100_storage::{CharacterRepository, MemoryCharacterRepository, StoreError};
use std::{error::Error, io, process::ExitCode};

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

fn main() -> ExitCode {
    let args: Vec<_> = std::env::args().skip(1).collect();
    match args.as_slice() {
        [flag] if flag == "--self-test" => match self_test() {
            Ok(()) => ExitCode::SUCCESS,
            Err(error) => {
                eprintln!("{error}");
                ExitCode::FAILURE
            }
        },
        [flag] if flag == "--version" => {
            println!("dof100-server {}", env!("CARGO_PKG_VERSION"));
            ExitCode::SUCCESS
        }
        [] => {
            println!("dof100-server: foundation only. Use --self-test or --version.");
            ExitCode::SUCCESS
        }
        [flag] if flag == "--help" || flag == "-h" => {
            println!("dof100-server: foundation only. Use --self-test or --version.");
            ExitCode::SUCCESS
        }
        _ => {
            eprintln!("unsupported arguments; use --help");
            ExitCode::from(2)
        }
    }
}
