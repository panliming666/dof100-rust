# c1 四件光环职业资格

基线 `45b5aa035995c66621aaa0a594bb7f0041554c95`，固定客户端联调源 `c1a8d2be81b08db83ca07f8595bc9188253f1f09`。PRD 叶 F-141「时装穿戴和预览」。

## 真实差异及生产路径

`AvatarOptionRules.cs` 的 `Rules` 初始化明确将 401590160、401590161、401590162、401590163 四件光环设为 `Jobs=["all"], Options=[]`，源注释说明资源文件所在职业目录与其实际全职业声明不同。`CharStore.AvatarMoves.cs:78` 的真实 C19 穿戴路径调用 `AvatarOptionRules.CanWear`。Rust `avatar_moves::plan` 已经沿生产 C19 调用 `SkillSwitchCatalog::avatar_allowed`，而历史目录四件均为 `Slot=9, Jobs=513, Options=null`，错误拒绝另外 14 个合法职业。

本提交只在 `avatar_allowed` 为上述四件覆盖职业掩码为 65535；保留历史 68 目录原字节与来源标签、原槽位和属性规则、角色有效职业前置，以及全部其他物品规则。C19 授权、当前实例、期限、染色、槽位、现有 CAS 和发布过程复用原生产实现。没有新增授予、商城商品、道具或资源解析逻辑。此修复不等同所有时装、全部 C19 或 BUFF 切装整体交付。

此前调查的 42 件神器腰带原 C451 属性表已经有 0..7，本提交没有为它们重复增加规则。C451 是属性调整箱入口；C13 是容器响应，光环穿脱请求是 C19。

## 新验收

`tools/csharp-aurora-rules-oracle` 自行注册 CodePages，使用真实源公共资格方法及反射调用完整 `DispatchTestSerializedAsync`；不修改源或其随机数。输出私有 `source.json`：

- `Qualification`：4 件 ×16 职业 ×6 个整数属性边界 =384 条。每条源实际返回的 `Allowed` 与部位，逐条对比 Native；历史空属性表允许的旧属性值保持原语义。
- `Network.Families`：16 个实际职业，每户主角和同职业旁角色。原 `CommitCharacterState` 创建合法夹具，实际预热 C4→C7 后保存整份物理输入；预热生成的 Arad 状态作为后续输入，避免复制随机响应充当输入。
- 每职业对 4 件分别执行错误部位、真实 world UPDATE 触发器失败、重试穿戴、重复请求、脱下，再穿上最后一件，实际 C7/C4 重选后脱下。共352个真实 C19、160次成功保存；每个步骤比较整份角色、账号、world revision/globals、所有文档 revision/payload 和完整有序响应正文。旁角色物理状态也处在每次整表断言内。
- 重选验证持久物理 authority 和原 N13 装扮容器。未宣称 C4 所有无关随机及会话响应已作逐包比较。

无 DB 普通测试两项：四件所有有效职业/属性边界及错误部位；对历史目录全部其他装扮逐职业与旧规则严格等价。没有通过降低已有断言适配新规则。

## 执行入口与证据范围

```powershell
pwsh -NoProfile -File tools/local-parity/aurora-rules.ps1
```

默认 Plan。执行时由主控提供原本地实例的显式 MySQL bin/admin defaults 输入：

```powershell
pwsh -NoProfile -File tools/local-parity/aurora-rules.ps1 -Execute `
  -MysqlBin D:/dnf/rust-parity-audit/local-env/mysql/mysql-8.4.13.1-winx64/bin `
  -AdminDefaultsFile <本机显式管理员defaults文件>
```

复用已审查 runner 的 localhost:33360、实例 UUID、私有 ACL、离线四包 SHA512、全局 RestoreConfigFile/RestorePackagesPath、共享 FreshRoot c1 锁、唯一 Source/Rust schema 和专用用户清理边界。只清理本轮确认创建的 `dnf100_aurora_{source,rust}_<23位时间戳>` 与 `cn100_aurora_<12位hex>`；独立 Rust target `local-env/target-aurora-rules`，不启动数据库。

直接 exact：

```text
cargo test --manifest-path apps/native-host/Cargo.toml --lib --locked --offline skill_switch_projection::c1_aurora_tests::actual_csharp_c1_aurora_qualification -- --ignored --exact --nocapture
cargo test --manifest-path apps/native-host/Cargo.toml --test aurora_rules --locked --offline actual_csharp_c1_aurora_moves_tcp -- --ignored --exact --nocapture --test-threads=1
```

环境：`SOURCE_COMMIT` 固定 c1；`RUST_COMMIT` 是待验 head；`CSHARP_AURORA_SOURCE_JSON` 是该 head 实际源输出；Native schema 用 `RUST_AURORA_DATABASE`，用户用 `RUST_AURORA_SQL_USER`，口令沿 `RUST_AUTH_TEST_PASSWORD`。原使用 `cn100_audit` 的隔离工作流账号仍兼容，新本地 runner 只创建唯一用户。全部证据文件留私有目录。

独立离线 `cargo check --tests`、严格 Clippy（lib 与专用 TCP test）、两个普通纯测试及默认 Plan 均通过；其他旧目录规则的纯回归遍历目录中全部非本次四件的条目。

已用 `export-local.ps1` 在共享锁下、私有离线输出执行一次纯 Source：新 C# 工程（包括352场景夹具）编译通过，384 条实际资格导出及 Native exact 全部通过。输出 SHA256 `c67974a8117c99a1de5abc29d6efeb499fceb4f18fb659a9b585aef95fb5bfe1`，producerRust `eb78d80fe65a51128002c1151a176d5ff4fb6d0d`；共享锁已释放，无 DB 调用。脚本只抽取冻结 runner 的工具函数，以 helper SHA256 核验，锁忙即退出，不读取或执行其 SQL runner 主体。

实际 Source352/SQL/TCP 尚待主控执行，候选状态不当作真实全绿或已合 dev。

## 完整派发发现的既有 C19 后置缺口

首轮完整源在创建夹具时暴露 `CreateCharacter(account,name,job,slot)` 的参数位置错误；已用具名参数和真实 Job/Slot 强断言修正。第二轮源实际走完职业0..8，职业9首件穿戴成功后，原 `SyncAdventureAfterCommandAsync` 依据 `AradRoster.HeroChanged` 调用 `RefreshAradHeroesAsync`，独立保存冒险团并发送 N1880/N1879。此前“一次成功即总 revision+1”的夹具强断言拒绝了该真实后置。

保留完整源 Dispatch：新增发送 ACK19 时的真实 SQL snapshot/revision 观察，严格断言 core 保存恰为+1；再依据原 `HeroChanged` 断言额外独立保存及两张原通知，完整世界、所有帧仍严格比较。总数仍352请求、160次core保存，另20次原温态hero同步保存。

生产仅为已有 avatar_moves 成功结果附上原 before snapshot，在原 core 帧成功发布后复用已交付的 `post_ordinary_gear_hero`。该 helper 保留温态账号、唯一在线所有者、稳定队员/挑战/无到期运行等原适用前置；不扩活动、随机、多人同步或异步并发范围，不合并 core 与后置事务。原 ordinary_gear 分支行为不变。后置失败前已提交 core 的专项仍作为追加验收项保留，未以这一成功链宣称故障边界全部通过。
