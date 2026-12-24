# 独立 MySQL 原生背包 / 固定称号服务集成

原版依据见 [原生背包](NATIVE_BAG_MOVE.md)、[称号资格](ORIGINAL_TITLE_ELIGIBILITY.md)、[原版称号路由](LOCAL_ORIGINAL_TITLE_ROUTE.md)。MySQL 现支持核心已有 CharacterNativeBagRepository / CharacterNativeWearRepository 默认实现：可信调用、实际同版本完整角色 load、领域候选、save CAS。无 schema/快照版本、原领域规则、权限、依赖、客户端网络或 ACK 改动；原版固定称号属性与换装记录仍必须由独立可信来源证明确无，此处仅用自建合成测试角色的已知资料，不从快照缺字段推断。

测试专用 v1 fixture 增加角色 6900、7900 的 UPDATE 拒写钩子，其余角色及权限不变。选择另一个全新隔离可丢弃的 MySQL 8.4 数据目录、Unix socket、marker/password（本测试的规则目录与其他测试不同），使用 tests/fixture.sql 初始化，不操作生产或其他测试库。单独运行：

```sh
cargo +1.88.0 test --manifest-path adapters/mysql/Cargo.toml --locked --offline mysql84_v1_native_services_atomic_contract -- --ignored --nocapture --test-threads=1
```

验证同模板独立实例换槽、分栈、原版固定称号交换、自动脱下、真实角色 CAS、拒绝错误 caller/实例/版本/锁/未知装备记录、两个独立仓储实例竞态状态守恒、SQL触发拒写不修改、旧缺失原生状态不假定已知空。期望 MYSQL84_V1_NATIVE_SERVICES_CONTRACT_PASS。

正常停止并重启同一隔离测试服务器，再运行：

```sh
cargo +1.88.0 test --manifest-path adapters/mysql/Cargo.toml --locked --offline mysql84_v1_native_services_restart_persistence -- --ignored --nocapture --test-threads=1
```

期望 MYSQL84_V1_NATIVE_SERVICES_RESTART_PASS，只有实际停启并观察标记才称持久化通过。当前尚未运行真正 MySQL 或真实客户端，不代表实际 C19 联机可用。

Dot 云官方 Rust 1.100.1 实际按原锁编译 adapter，普通测试9/9（含新增合成 fixture 对领域规则和自动脱下位置的真实 Memory 自检），11 项真实 MySQL 测试明确 ignored；严格 Clippy -D warnings 及 fmt --check 通过。所有61个恢复编译源/锁逐个 Git SHA 核验，仅本次明确两个源码格式/测试更新，两个 Cargo.lock 保持字节不变。
