//! Generate only fixed synthetic fixture SQL using the real codec; no connection or data import.
use dof100_domain::{
    AccountId,
    battle_pass::{BattlePass, BattlePassContext},
};
use dof100_storage::{BattlePassSnapshotCodec, VersionedBattlePass};
use std::{error::Error, fmt::Write, num::NonZeroU64};

fn main() -> Result<(), Box<dyn Error>> {
    let codec = BattlePassSnapshotCodec::new(NonZeroU64::new(1).unwrap());
    println!("USE dof100_rust_test;");
    for id in [300, 301, 302, 304, 305, 306, 307, 308, 309] {
        let owner = AccountId::new(if id == 306 { 399 } else { id })?;
        let mut state = BattlePass::new(owner);
        let revision = if id == 304 {
            state.record_shop_visit(
                BattlePassContext {
                    owner,
                    unix_seconds: 7000 * 86400 - 7200,
                    activity_open: true,
                },
                2,
                1,
                0,
            )?;
            u64::MAX
        } else {
            0
        };
        let row = VersionedBattlePass { state, revision };
        let mut bytes = codec.encode(&row)?;
        assert_eq!(codec.decode(owner, &bytes)?, row);
        if id == 305 {
            let end = bytes.len() - 1;
            bytes[end] ^= 1; // Deliberate bounded corrupt synthetic fixture, not a legitimate record.
        }
        let mut hex = String::with_capacity(bytes.len() * 2);
        for byte in bytes {
            write!(&mut hex, "{byte:02x}")?;
        }
        let sql_revision = if id == 307 { 1 } else { revision };
        println!(
            "INSERT INTO dof100_rust_battle_pass (account_id,revision,snapshot) VALUES ({id},{sql_revision},UNHEX('{hex}'));"
        );
    }
    Ok(())
}
