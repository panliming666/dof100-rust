# 独立 MySQL 适配器：依赖资格验证

**新增仅用于显式授权的独立合成 MySQL 8.4 Unix socket 单角色仓储；未接真实玩家、客户端、原版交易协议或 C# 存档。单角色 MySQL 8.4.13 已完成独立事务与实际停启验收；双角色切片待独立复验。**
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

驱动资格阶段的依赖曾放在 dev-dependencies；此切片提升为独立 adapter 的生产依赖，锁文件须保持由 Cargo 真实验证；核心仍不依赖该 crate。此锁文件实际通过 Rust 1.88.0 与 1.100.1 的 2/2 无连接测试，1.100.1 fmt/clippy（-D warnings）通过；核心 b90adaf 在空 registry 缓存、Rust 1.85.0 下原 133/133 测试通过，根 Cargo.lock 及 storage manifest 的 Git blob SHA 与基线一致。

原有两个资格测试仅验证 `Pool` 的线程安全类型约束、核心仓储 trait 与无连接的合成 options（明确 Unix socket、池容量、local infile 拒绝 handler），没有 `Pool::new`、MySQL 连接或 SQL 执行。未生成网络服务、未接入真实账号。本切片另有纯边界测试与明确 ignored 的真实 MySQL 8.4 合成集成测试，不能用普通测试成功替代数据库验收。

## 单角色存储合同（独立合成 MySQL 已验）

- 独立全新 Rust 测试 schema / 专用最小权限账号 / 独立运行目录，禁止连接 C# 的 `cn100_*` 表或真实玩家资料。显式初始化仅接受空专用 schema；适配器 open 不自动创建、迁移或修复表。检查 schema marker 版本及规则代数；运行账号只需显式 SELECT/INSERT/UPDATE。初版不支持远程连接或任意 DSN/URL。
- 使用 InnoDB，`character_id BIGINT UNSIGNED PRIMARY KEY`、`owner_id BIGINT UNSIGNED`、`revision BIGINT UNSIGNED` 及完整 V4 `LONGBLOB`。复用 `SnapshotCodec`（最大 16 MiB、CRC32 检查意外损坏，非认证）；SQL 索引及 revision 必须与解码的角色/账号/revision 一致；V1–V3 缺失数据保持未知，不隐式生成疲劳、背包或穿戴。不得清除已初始化原生状态或降低实例计数。禁止以 Rust 二进制快照代替 C# JSON 世界、账号共享余额、独立业务状态。
- 单角色读取按 owner+ID；重复建角拒绝。保存使用精确主键行 `FOR UPDATE`、确认版本与原生状态、checked_add、参数化单一 UPDATE、校验恰一行后提交，成功 COMMIT 后返回 receipt。错误归属与不存在统一 NotFound；锁等待/死锁/执行失败必须回滚，提交结果不明返回 CommitOutcomeUnknown，断开并核对后续状态，不自动重放、不退回内存。独立读快照不修改写入的 CAS revision。
- 在可信的专用 Unix socket 固定 options 上限制连接池、超时、权限及包长。驱动源码 `get_client_flags` 固定包含 CLIENT_LOCAL_FILES、CLIENT_MULTI_STATEMENTS，不能声称已禁用协议 flag；要求明确拒绝 LocalInfileHandler、服务器 local_infile=OFF、仅固定参数化单语句、无用户 SQL 入口或远程连接。任一要求无法验证则不启用持久化。
- 单角色已使用独立 MySQL 8.4.13 合成库验证 V1–V4 往返、损坏/归属/版本/规则不匹配拒绝、正常重启、重复建角、同版本两连接竞争仅一成功、实例防回拨、版本溢出、SQL 约束或故障回滚、错误库标记拒绝。未知提交与禁止误重试通过纯合成错误传播测试，不能冒充实际网络故障。双角色内部金币事务见下文；不提供真实存档导入器或性能结论。

## 显式合成 MySQL 8.4 集成验收（只允许隔离实验）

在独立、全新、可丢弃的 MySQL 8.4 进程上运行，绝不能使用已有服、C# 数据库、生产 root 或真实玩家。服务器应使用 `--skip-networking --local-infile=OFF --max-allowed-packet=64M`，socket 路径位于显式、规范化的绝对目录 `dof100-rust-mysql-<本次唯一标识>/mysql.sock`；该目录不可被其他用户写入（mode 不含 022），socket 不得为符号链接。保证服务器自己的进程有权在该目录创建 socket。固定库 `dof100_rust_test`、固定最小权限账号 `dof100_rust_test@localhost`、规则代数 1；测试 runner 每次用密码学安全随机数生成 32 位十六进制 marker 和至少 32 位十六进制密码。只允许将经过严格十六进制检查的值替换 `tests/fixture.sql` 的两个占位符，用隔离服务器的 root 经其 socket 一次性执行 SQL（不包含 DROP 或 IF NOT EXISTS）。禁止把密码写入仓库、报告或命令日志。运行环境提供：

- DOF100_MYSQL_TEST_SOCKET_DIR：上述明确授权的独立 socket 目录
- DOF100_MYSQL_TEST_MARKER：32 位十六进制本次 marker
- DOF100_MYSQL_TEST_PASSWORD：该合成用户密码

```sh
cargo +1.88.0 test --manifest-path adapters/mysql/Cargo.toml --locked --offline
cargo +1.88.0 test --manifest-path adapters/mysql/Cargo.toml --locked --offline mysql84_single_character_real_storage_contract -- --ignored --nocapture --test-threads=1
```

第二条必须真正运行并打印 `MYSQL84_SINGLE_CHARACTER_CONTRACT_PASS` 才可称这个数据库合同通过；没有正确隔离 fixture 时应失败，而不是静默跳过。测试用固定 ID，必须每次全新库。测试包含显式合成 raw insert（只在测试内部复用通过 marker 等校验的连接；生产仓储不提供 SQL 执行接口）。固定 trigger 拒绝 ID900（单角色）和 ID1900（双角色第二条 UPDATE）以验证真实 SQL 失败回滚。服务器正常停止、以同一独立 datadir/socket 重启后，单独运行 `cargo +1.88.0 test --manifest-path adapters/mysql/Cargo.toml --locked --offline mysql84_reopen_after_server_restart -- --ignored --nocapture --test-threads=1`，预期打印 `MYSQL84_RESTART_PERSISTENCE_PASS`。不能直接一次运行所有 ignored 测试冒充真实重启。双角色切片验收见下文；真实通信故障单独待验。当前未知 COMMIT 测试只是纯合成错误传播和一次调用验证，不是假称真实网络断开。

本次切片在实际 Rust 1.100.1 下 5/5 无数据库测试与 clippy（-D warnings）通过，2 项真实 MySQL 测试明确 ignored；核心 04be863 原 138/138 回归通过。两个 Cargo.lock Git blob SHA 与基线一致（核心 527c16c，adapter a1848c8）。综合 dev ab1eff8 的单角色切片经 Rust 1.88/1.100.1 与隔离 MySQL 8.4.13 真实事务、实际停启复验通过。

仓储每次操作创建、使用并丢弃独立 `Conn`，单仓储 Mutex 限制 1 个并行操作；两个仓储实例的竞争由 MySQL 行锁保证。无需连接池或未知连接回池语义，不是性能方案。明确配置后 `open` 只读检查 socket、库名、当前授权用户、MySQL 8.4、服务端 local_infile=OFF、skip_networking=ON、包长、InnoDB 表和 marker/version/generation/token；每次操作都重复验证。不能可靠携带未经认证或不同版本的持久状态时拒绝。实际存储依赖专用 fixture 管理者保持 marker 与 schema 不变，账号作用域依然由调用方提供，不能视作身份认证。

## 双角色合成金币事务（待真实 MySQL 独立复验）

实现核心已有 `CharacterGoldTransferRepository::transfer_gold`，仅为可信仓储调用者提供原子金钱转移。既有 core/storage 的合成不同 owner 记录契约保持；应用层仍单独验证调用者同时拥有请求中两角色的 owner，绝不新增跨账号交易或网络入口。不能把此内部存储能力视为身份验证或原版交易协议。

- 形状校验同角色/零金额先于访问。MySQL 两条 `SELECT … FOR UPDATE` 始终按全局 `character_id` 升序，角色归属、索引与已解码快照必须一致。共享核心纯 `GoldTransfer::prepare_locked` 按原始源→目标逻辑顺序检查角色/账号/版本与版本上限，两个版本各提升一，余额先扣后加（不足或溢出全部失败）；不改变 Memory/File 原有业务语义。两份完整快照先成功编解码，才按 ID 升序发两个同事务 CAS UPDATE；各必须影响一行。一次成功 COMMIT 才返回双方 receipt。读/写错误时 rollback，COMMIT 应答异常时返回 CommitOutcomeUnknown 并丢弃连接，不自动重试、不默认内存回退。无需改变 schema、账号权限、依赖或 lock。
- 单、双角色真实测试用不同固定 ID，在同一次初始化的全新合成 fixture 上先分别运行；不要在普通测试中自动连接。双角色测试名称与输出：
  ```sh
  cargo +1.88.0 test --manifest-path adapters/mysql/Cargo.toml --locked --offline mysql84_double_character_transfer_contract -- --ignored --nocapture --test-threads=1
  ```
  必须观察 `MYSQL84_DOUBLE_CHARACTER_TRANSFER_PASS`。其中包含错误归属、同角色、零金额、余额/版本溢出、旧版本重放、源优先错误、共享源与相反方向的真实双连接竞争、完整原生状态保持、第二行损坏无部分更新、ID1800 第一条 UPDATE 后 ID1900 触发拒写，确认双方持久记录均不变。
- 实际停止并重启同一合成服务器（单、双角色测试均完成后只重启一次），分别调用单角色重启项与：
  ```sh
  cargo +1.88.0 test --manifest-path adapters/mysql/Cargo.toml --locked --offline mysql84_double_transfer_restart_persistence -- --ignored --nocapture --test-threads=1
  ```
  观察 `MYSQL84_DOUBLE_TRANSFER_RESTART_PASS` 后才可称双角色实际重启持久化通过。未知提交额外是纯合成回执测试，尚非真实网络断开。禁止自动重放。

本次双角色独立切片在真实 Rust 1.100.1、原锁文件、离线环境下核心 214/214、适配器 6/6 普通测试通过；4 项真实 MySQL 单/双角色实际事务与停启测试明确 ignored，等待同一隔离 CI 实际执行。两 workspace fmt、clippy -D warnings 均通过；两个 Cargo.lock 与 ab1eff8 字节一致。

## 独立 schema v2：C305 账号金库开通（待真实 MySQL 独立验收）

原 `SyntheticMysqlConfig::new` 仍只允许 schema v1。隔离 v2 需显式选择 `new_with_account_cargo`，固定库/用户名、独立授权 Unix socket、规则代数及每次 fixture 的随机 marker，专门验证版本2及三张 InnoDB 表；v1/v2互拒，v1账号金库接口直接Unavailable。没有运行时 DDL、自动初始化、自动探测/迁移、真实账号注册或导入。**不得对已有 v1 或 C# 库运行 v2 fixture**。

新表 `dof100_rust_account_cargo` 以非零 account_id 主键、独立 revision、capacity 0/1 保存共享账号头，缺失为NotFound；运行账号仅SELECT/UPDATE该表，已知合成账号由隔离fixture root初始化。角色 V4 编解码、原单/双角色接口及 v1 fixture 不变。共享 `prepare_locked` 以实际两实体 owner、版本、容量及原版角色条件（60级、100000金币、signed Int32金币域）计算候选；SQL 先账号主键 FOR UPDATE、再角色主键 FOR UPDATE。完整两份候选及角色快照验证后，依次账号 CAS UPDATE、角色 CAS UPDATE，各恰一行受影响。单一实际 COMMIT 成功才返回完整回执。非提交错误 rollback，提交结果不明丢弃短连接、不自动重试。现有角色事务不请求账号锁；后续账号事务不得逆序。

### 显式测试，两套不同的全新隔离服务器

1. 原 v1 fixture `tests/fixture.sql`、原单角色/双角色事务与实际停启测试按上文。另运行（独立 ID3999，不覆盖其他测试）：
   ```sh
   cargo +1.88.0 test --manifest-path adapters/mysql/Cargo.toml --locked --offline mysql84_v1_rejects_cargo_v2_without_migration -- --ignored --nocapture --test-threads=1
   ```
   预期 `MYSQL84_V1_CARGO_VERSION_GUARD_PASS`。v1保留且仓库接口拒绝，不创建v2表。
2. **另一个全新独立、可丢弃的 MySQL 8.4 process/datadir/socket**，使用 `tests/fixture_v2.sql`（只替换经检查的随机十六进制marker/password），同前述安全环境变量和服务器选项。不能把它用于旧 v1 datadir，也不能复用原服务连接。该fixture预置合成账号100–109；ID2900触发器拒绝角色UPDATE，用于证明第二条SQL失败时账号UPDATE一同回滚。
   ```sh
   cargo +1.88.0 test --manifest-path adapters/mysql/Cargo.toml --locked --offline mysql84_v2_account_cargo_atomic_contract -- --ignored --nocapture --test-threads=1
   ```
   预期 `MYSQL84_V2_ACCOUNT_CARGO_CONTRACT_PASS`：验证v1/v2互拒、错误marker/generation、无INSERT权限、未知/错账号、等级/金币阈值、双CAS及revisionMAX、同账号双连接竞争、普通角色save竞争、原生状态、v2仍能使用单/双角色事务、第二SQL拒写后重开读取原两状态。
3. 正常停止并重启**同一隔离 v2 datadir/socket**，另按名运行：
   ```sh
   cargo +1.88.0 test --manifest-path adapters/mysql/Cargo.toml --locked --offline mysql84_v2_account_cargo_restart_persistence -- --ignored --nocapture --test-threads=1
   ```
   必须实际重启并观察 `MYSQL84_V2_ACCOUNT_CARGO_RESTART_PASS` 才能认为本切片完成真实停启验收。不能执行全部ignored冒充真实重启。普通测试只验证严格版本与解码、未知提交一次性类型映射，不连接任何数据库，不构成真实 COMMIT 故障测试。

已获证的原 v1 单/双角色事务及实际重启来自 6fd33c2 前一批隔离 MySQL 8.4.13 真实验证；当前 v2 新实现仍需明确独立真实验收。未实现 C305 wire、原版完整金库、账号点券、迁移或真实玩家资料。

本次 v2 源码经真实 Rust 1.100.1、原锁文件、官方 crates.io fetch 后离线测试：核心241/241、adapter8/8，无失败，7项实际MySQL测试明确 ignored，双workspace fmt/Clippy -D warnings通过。云端未有Docker/mysqld，未连接真实数据库；现有 v1 真库历史证据不能替代新v2验收。


## 第三套独立 v2：C305/C25 可信 typed 应用服务集成

仅测试依赖 `dof100-server`，通过实际公开服务和 MySQL 仓储接口验证。此项不增生产依赖、网络、客户端报文/ACK或鉴权能力。原 v1/v2 fixture 的权限与运行时 SQL 不变；v2 合成 fixture 增加110–114账号头及3900/4900拒写角色。必须为本测试另初始化**第三套全新独立可丢弃的 v2 server/datadir/socket/随机 marker/password**，不可复用此前 repository 测试实例（此处使用不同的合成材料与任务规则目录，代数1只属于当前隔离世界）。禁止对真实存档使用。

先运行：
```sh
cargo +1.88.0 test --manifest-path adapters/mysql/Cargo.toml --locked --offline mysql84_v2_typed_services_atomic_contract -- --ignored --nocapture --test-threads=1
```
预期 `MYSQL84_V2_TYPED_SERVICES_CONTRACT_PASS`。测试覆盖可信 C305 当前选角/区域/账号及两边CAS、扣100000金币、头部容量1/版本、同账号双实例争用、第二条SQL触发器拒绝后头和完整角色不变；C25 验证完成3515、材料槽实际扣发、扣金币及持久版本、错误上下文、同角色双实例争用、合法新版本重制、不足材料、SQL失败后完整快照不变。更进一步，两种不同业务并发同角色CAS仅一个成功，C305失败时账号头保持未开通，重新取版本后顺序完成另一操作。

实际正常停止并重启同一第三套隔离服务器，另按名运行：
```sh
cargo +1.88.0 test --manifest-path adapters/mysql/Cargo.toml --locked --offline mysql84_v2_typed_services_restart_persistence -- --ignored --nocapture --test-threads=1
```
预期 `MYSQL84_V2_TYPED_SERVICES_RESTART_PASS`；未实际停启和观察标记不得声称验收。未知 COMMIT/no retry 仍是独立合成探针，不是假称真实断连试验。
