# 独立 MySQL 适配器：依赖资格验证

**尚无数据库连接、SQL 读写、角色仓储实现、迁移或客户端接入。**
本目录是独立 Cargo workspace，主动进入才会构建；主 workspace 不依赖它，原 Cargo.lock 和 Rust 1.85 无缓存离线构建不变。此处绑定已有 `dof100-storage::CharacterRepository`、`dof100-domain` 路径依赖，不复制领域模型。

## 为什么隔离

- `mysql = 28.0.4`（精确锁定、`default-features=false`、仅 `minimal-rust`）是同步、纯 Rust MySQL 客户端，适配现有同步仓储接口。不引入异步运行时或数据库 C 客户端依赖。
- 驱动 28.0.4 的 `mysql_common` 0.37.3 和 0.37.0 均在实测 Rust 1.85.0 出现 E0658（let-chain、unsigned_is_multiple_of）。26.0.1 虽能编译，但强制依赖旧 LRU；27.0.0 的 LRU 约束同样不满足 0.18.2 修复版本，故不选用，参见 [RUSTSEC-2026-0002](https://rustsec.org/advisories/RUSTSEC-2026-0002) 和 [RUSTSEC-2026-0253](https://rustsec.org/advisories/RUSTSEC-2026-0253)。独立适配器的最低工具链声明为实际验证的 Rust 1.88.0；核心保持 1.85。
- 实测即使将 mysql 标记为核心可选依赖且默认关闭、生成锁文件，空 registry 缓存运行 `--locked --offline` 仍报找不到 mysql。故不把任何第三方依赖加入根 workspace，不改变既有离线 CI。

## 构建与依赖审计

从仓库根目录显式运行：

```sh
cargo +1.88.0 fetch --locked --manifest-path adapters/mysql/Cargo.toml
cargo +1.88.0 test --locked --offline --manifest-path adapters/mysql/Cargo.toml
cargo +1.100.1 test --locked --offline --manifest-path adapters/mysql/Cargo.toml
cargo +1.100.1 clippy --locked --offline --manifest-path adapters/mysql/Cargo.toml --all-targets -- -D warnings
```

首次 fetch 使用官方 crates.io；单独保存并审查本目录自动生成的 Cargo.lock，后续离线构建必须已有其缓存。主 workspace 的原命令不需要执行此 fetch。暂不增设私有仓库每次 push 的 CI 作业；实际数据库测试另行安排。

2026-12-24：完整 lock 有 108 个独立 registry 包，实际 fetch 后从 cargo metadata 导出全部目标清单 [DEPENDENCIES.tsv](DEPENDENCIES.tsv)。许可标签均提供可用的允许选择（MIT、Apache-2.0、Unicode-3.0 等；r-efi 可选择 MIT 或 Apache-2.0）；未下载游戏资源或复制外部源码。OSV querybatch 按最终锁文件的 108 个公开 crates.io 包名、版本查询，返回 108 项、0 匹配 advisory；此为时点核验，不证明没有未知隐患，也不代替日后发布时的许可通知及完整安全审计。项目 crate 自身未更改许可证。

依赖当前明确放在 dev-dependencies，无生产适配器代码。此锁文件实际通过 Rust 1.88.0 与 1.100.1 的 2/2 无连接测试，1.100.1 fmt/clippy（-D warnings）通过；核心 b90adaf 在空 registry 缓存、Rust 1.85.0 下原 133/133 测试通过，根 Cargo.lock 及 storage manifest 的 Git blob SHA 与基线一致。

两个测试仅验证 `Pool` 的线程安全类型约束、核心仓储 trait 与无连接的合成 options（明确 Unix socket、池容量、local infile 拒绝 handler），没有 `Pool::new`、MySQL 连接或 SQL 执行。未生成网络服务、未接入真实账号。

## 下一阶段：单角色存储合同（待实现、待验）

- 独立全新 Rust 测试 schema / 专用最小权限账号 / 独立运行目录，禁止连接 C# 的 `cn100_*` 表或真实玩家资料。显式初始化仅接受空专用 schema；适配器 open 不自动创建、迁移或修复表。检查 schema marker 版本及规则代数；运行账号只需显式 SELECT/INSERT/UPDATE。初版不支持远程连接或任意 DSN/URL。
- 使用 InnoDB，`character_id BIGINT UNSIGNED PRIMARY KEY`、`owner_id BIGINT UNSIGNED`、`revision BIGINT UNSIGNED` 及完整 V4 `LONGBLOB`。复用 `SnapshotCodec`（最大 16 MiB、CRC32 检查意外损坏，非认证）；SQL 索引及 revision 必须与解码的角色/账号/revision 一致；V1–V3 缺失数据保持未知，不隐式生成疲劳、背包或穿戴。不得清除已初始化原生状态或降低实例计数。禁止以 Rust 二进制快照代替 C# JSON 世界、账号共享余额、独立业务状态。
- 单角色读取按 owner+ID；重复建角拒绝。保存使用精确主键行 `FOR UPDATE`、确认版本与原生状态、checked_add、参数化单一 UPDATE、校验恰一行后提交，成功 COMMIT 后返回 receipt。错误归属与不存在统一 NotFound；锁等待/死锁/执行失败必须回滚，提交结果不明返回 CommitOutcomeUnknown，断开并核对后续状态，不自动重放、不退回内存。独立读快照不修改写入的 CAS revision。
- 在可信的专用 Unix socket 固定 options 上限制连接池、超时、权限及包长。驱动源码 `get_client_flags` 固定包含 CLIENT_LOCAL_FILES、CLIENT_MULTI_STATEMENTS，不能声称已禁用协议 flag；要求明确拒绝 LocalInfileHandler、服务器 local_infile=OFF、仅固定参数化单语句、无用户 SQL 入口或远程连接。任一要求无法验证则不启用持久化。
- 待使用独立 MySQL 8.4 合成库验证 V1–V4 往返、损坏/归属/版本/规则不匹配拒绝、正常重启、重复建角、同版本两连接竞争仅一成功、实例防回拨、版本溢出、SQL 约束或故障回滚、未知提交与禁止误重试、拒绝 C# schema。模拟未知提交须标明模拟，不能冒充实际网络故障。跨角色交易后续按稳定 ID 顺序锁定两行于同一事务，暂不实现；不提供真实存档导入器或性能结论。
