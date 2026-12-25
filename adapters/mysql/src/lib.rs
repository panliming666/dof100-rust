//! 独立合成 MySQL 角色仓储；必须由调用方显式授权打开专用 Unix socket。
//! 不接入 C# 存档、真实账号、游戏协议或网络。主 workspace 不依赖本 crate。

#[cfg(unix)]
mod fatigue_native;
#[cfg(unix)]
mod repository;
#[cfg(unix)]
mod seria_native;
#[cfg(unix)]
pub use repository::{MysqlCharacterRepository, SyntheticMysqlConfig};

#[cfg(all(test, unix))]
mod tests {
    use dof100_domain::{AccountId, CharacterId};
    use dof100_storage::{CharacterRepository, MemoryCharacterRepository};
    use mysql::{LocalInfileHandler, Opts, OptsBuilder, Pool, PoolConstraints, PoolOpts};
    use std::{io, time::Duration};

    #[test]
    fn driver_pool_and_repository_contract_are_send_sync() {
        fn send_sync<T: Send + Sync>() {}
        fn repository<T: CharacterRepository>() {}
        send_sync::<Pool>();
        send_sync::<AccountId>();
        send_sync::<CharacterId>();
        repository::<MemoryCharacterRepository>();
    }

    #[test]
    fn socket_only_options_can_be_built_without_connecting() {
        // 仅合成配置、没有真实 socket 或凭据；不能证明服务器端已安全配置。
        let handler = LocalInfileHandler::new(|_, _| {
            Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                "LOCAL INFILE is not supported",
            ))
        });
        let opts: Opts = OptsBuilder::new()
            .socket(Some("/synthetic/test-only/mysql.sock"))
            .prefer_socket(false)
            .db_name(Some("dof100_rust_test"))
            .pool_opts(PoolOpts::default().with_constraints(PoolConstraints::new(1, 4).unwrap()))
            .read_timeout(Some(Duration::from_secs(5)))
            .write_timeout(Some(Duration::from_secs(5)))
            .local_infile_handler(Some(handler.clone()))
            .into();
        assert_eq!(opts.get_socket(), Some("/synthetic/test-only/mysql.sock"));
        assert_eq!(opts.get_db_name(), Some("dof100_rust_test"));
        assert_eq!(opts.get_local_infile_handler(), Some(&handler));
        assert!(!opts.get_prefer_socket());
        assert_eq!(
            opts.get_pool_opts().constraints(),
            PoolConstraints::new(1, 4).unwrap()
        );
        assert_eq!(opts.get_read_timeout(), Some(&Duration::from_secs(5)));
        assert_eq!(opts.get_write_timeout(), Some(&Duration::from_secs(5)));
        assert!(opts.get_compress().is_none());
    }
}

#[cfg(unix)]
pub mod native_birth;

#[cfg(unix)]
pub mod pinned_native_birth;

#[cfg(unix)]
pub mod pinned_native_live;

#[cfg(unix)]
pub mod pinned_native_progression;

#[cfg(unix)]
pub mod pinned_native_skill;

#[cfg(unix)]
pub mod pinned_native_creation5;

#[cfg(unix)]
pub mod pinned_native_pending_entry;
