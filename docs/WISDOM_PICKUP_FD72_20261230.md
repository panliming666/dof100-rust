# 智慧付费柱实例 C43 候选

固定 C# 为 `fd72e69992bcdf9cf46257469944832420df8a28`。本树在公会冻结 `880cb20804b4952f75bfe69ab6913be0901b453f` 上独立开发，公会原树不再修改。业务主干为 `7fcfe4bdfa`；`2617e6dfdc` 明确源模式参数，`832a792567` 加真实 TCP；`55f77c5522` 加实际 SQL/字面 CAS/发送故障，`15f4bf8bb8` 加旧默认 writer 的当前源回归。旧入口、携宠、公会及显式46/直接42的既有断言保留。

## 生产边界

- `game.rs` 只加 C43 的智慧专用分发。`game_wisdom.rs` 与已有 C39 共用装配和当前角色缓存采用；保存后的 Selected、物理 owner snapshot 和唯一当前 ID 的 roster authority 在首包之前采用，兄弟角色不刷新。失败发布保留已提交状态再关闭连接。
- `ordinary3_session` 复用原 pickup 的 receipt、字面 StateJson CAS、已记账凭据 fresh-return、独立 Journey 文档及发布边界。智慧没有替换为 Dungeon3，也没有另一套地面或卡牌权威。生产使用系统随机，观察入口只接收原样本的结构化神话随机选项。
- `ordinary3_pickup` 新分支只读取真实智慧 run 的 Granted、boss map、已发布 loot plan/ground instance；原普通分支保持 `None`。短包按原固定教程回退拒绝22，未知键22，已知旧地图/阶段拒绝22；重复已拾实例仍按原 ACK43/移除39/钱包53发布，不再写资产或重掷。
- 原246种物品规则中242种装备（207普通史诗、35神话）及4种材料全部由原 DLL 导出。保留原分类栏位、容量、锁、耐久、数量和实例属性。`tutorial_flags` 唯一新副本 writer 仅增加 ClearBagPosition/耐久之后、周期戳之前的可选 craft hook；原调用的空 hook 不变。神话新副本计数必须1，按原1..5个独立池生成5字节大写十六进制；保留副本不重掷，未知原属性保持。最终智慧保存使用共享 `source_state_json::state`，旧 CAS 输入不重编码。
- 资产与 pickup receipt 是一次原角色/世界事务。Picked/Slot 在 Journey 前采用，Journey 仍为独立文档阶段；其后原 ACK43→Ground39→各N14→钱包53，再按原条件调用公共 mail/205/adventure。当前真实 Source 工厂配置 `JourneyVisible=false`、`PickupRules=[]`；未外推其它活动、动态运营邮件/公告或新的资格。

## 已实际验证

1. 原元数据246/神话35：字节资源 SHA256 `e849cc1f4cacd2ac61fd83bf3ed5c557a725ca35adf400c8f192967c7d8bf548`。原 WriteReceivedItems 773组包含新副本、保留副本、重复位置、错误神话数量，Native完整原 StateJson 比较；所有246新副本完整原 N14 工艺投影也逐字节比较。额外普通测试覆盖35神话池的两端（70结果）、原严格/现金写入分界。
2. 实际 Source 两家族从原 C4/1715、城镇78门、付费 C16、37/45、所有敌人、一次携奖柱报告取得真实地面实例。全部 C43（短/未知、每个实际实例、重复、清场后原45拒绝、实际42回城后旧实例）完整分包与 SQL 对照通过。未手设地图资格或强制原 Random。
3. Native真实 TCP 两家族：同连接 C4→付费入口→清房/柱→从实际 N38 解码服务器地面键→拾取/重复→显式46或直接42→旧实例拒绝。验证原池/数量范围、精确资产 delta、真实 receipt、神话选项池、包和真实存档一致、重复零 revision。Source/Native各自随机独立；完整初始 C4 随机 Arad 逐帧不属于该专项声明。
4. 两个实际 SQL 触发器分别在角色 UPDATE 前和世界 UPDATE 后失败，资产/receipt 均回滚，原 Fail22、地面未拾；移除故障后原重试成功。第三组用原 SaveRosterRow 仅改变当前 StateJson 缩进，保留旧 Selected，证明 JSON语义相等仍按原字面 CAS 拒绝；重复仍零保存。Source3 / Native6 的每包状态和 SQL 全比通过。
5. 四个真实 Source IOException 分别发生在 ACK43、Ground39、N14、钱包53写入前；资产/receipt/Selected/地面已提交前缀保留，无后续合成包。Source4 / Native4 每包前缀、最终完整角色/世界/文档及关闭信号全比通过。
6. Rust1.88 `cargo check --tests`、受影响 lib/三个 integration targets strict Clippy、affected rustfmt、专用CI `bash -n` 实际通过。

## 私有原输入

以下均位于 `D:/dnf/rust-parity-audit/local-env/private-wisdom-runs`，各 summary 均 `ResourcesCleaned=true`，原日志不上传：

| 内容 | 子目录/source.json | SHA256 |
|---|---|---|
|246/35输入元数据|20261229233012247-bd89b4ff|e849cc1f4cacd2ac61fd83bf3ed5c557a725ca35adf400c8f192967c7d8bf548|
|773及246完整N14|20261229234908953-6bccfc78|ef902354bf4064f206f0f3b83d5fab6008ef09c77236b160641136b50b016efc|
|全Source C43/SQL两家族|20261229234711701-ffd3e532|e3e7d67b5d4660f754aa1cb69b9b27900cf8f3c03d41fafc0e197e46bbcb0806|
|真实TCP两家族的源输入|20261229235152649-6d6bed41|49d1f129215b923bfd0e9b292c98687ee9a2f68860dd0c47f94b612bb49882d2|
|SQL及字面CAS3/重试6|20261229235827073-a23512ac|e96c81f4d8ea6595b2927932955e49e314353d6b0aa95531c226df9a91baf12f|
|发送前缀4|20261229235923147-79093f6e|ecfe523d2919654e50efb778417fc38decbd3f14d03d0e9033e15df46476b8e5|

不可复用 `dd6f1b0cda` 的早期拾取文件：当时模式参数误同时选了公会三家族，已由 `2617e6dfdc` 修正为显式 named arguments，并为每种模式强断言实际家族数。上表正常链全部是修正后的两家族；原公会 `880cb` 不受该新模式注册影响。

## 精确复跑

`tools/local-parity/wisdom-source.ps1` 默认 Plan。显式传同一隔离33360实例的 `-MysqlBin`、`-AdminDefaultsFile`、固定 `-CSharpReferenceAssembly` 和独立 `-TargetDirectory`，再分别执行：

```powershell
./tools/local-parity/wisdom-source.ps1 -Execute -Native -PickupReceipts @localInputs
./tools/local-parity/wisdom-source.ps1 -Execute -Native -PickupFlow @localInputs
./tools/local-parity/wisdom-source.ps1 -Execute -Native -PickupFlow -Tcp @localInputs
./tools/local-parity/wisdom-source.ps1 -Execute -Native -PickupFaults @localInputs
./tools/local-parity/wisdom-source.ps1 -Execute -Native -PickupPublication @localInputs
```

本轮 target 是 `local-env/target-wisdom-loot`。固定原 DLL SHA256 `fd27c3c166af4068ee899009ab6e31ba0c367eacc70bfc1cdc70fa79e881e806`，本地路径同既有智慧 runner。Source 仅经共享构建锁读取该原程序集，私有随机双库/用户精确清理；脚本自身不放宽边界。

独立 Actions `.github/workflows/rust-native-wisdom-pickup-fd72.yml`，精确分支 `feat/prd-wisdom-loot-fd72-20261230` / `feat/prd-wisdom-pickup-candidate-20261230`，脚本 `ci-pickup.sh`，固定 fd72/.NET10/Rust1.88/MySQL映像；新Source元数据逐字节比较、773+246投影、旧默认703、普通2、Source2+SQL/TCP2、SQL/CAS6、IO4。仅输出静态 PASS/错误类别，fixture及日志私有。

## 旧默认路径回归

当前 fd72 原773输入中，排除旧调用从不准入的新神话/错误神话数量，只通过原 `write_received_items` 空 hook 跑703组，完整状态经共享源编码器比较，实际通过。最小命令（同一773输入的 `CSHARP_WISDOM_RECEIPTS_JSON`）：

```text
cargo test --manifest-path apps/native-host/Cargo.toml --lib --locked --offline tutorial_flags::received_writer_source_tests::actual_fd72_default_hook_preserves_nonmyth_and_retained_copy_writer -- --ignored --exact --nocapture
cargo test --manifest-path apps/native-host/Cargo.toml --lib --locked --offline tutorial_flags::cash_coin_writer_tests::strict_received_items_stays_strict_while_cash_coin_scope_preserves_legacy_rows -- --exact
```

历史 `native-host-9161c7e/source.json`（SHA256 `efc2a0e560e8561b1de9d64ab8e29459a26b0134b555206c735e4ce888ba6c38`）仍保留原断言。`tutorial_flags` 原 Source16/52/5 专项在当前候选实际通过。旧 `ordinary3_pickup` 28家族在候选与未改C43的 `880cb` 基线均在同一 `ordinary-pickup-1-first` 失败：该例角色状态和所有帧字节在两树都与原输入完全相等，历史 world 缺当前 `UniqueGauge` 默认字段（原Runtime原始序列化也没有当前Cards形状）。未删除字段、未放宽旧断言、未把该历史旧形状输入报为通过，也未为本候选重跑全Auth Source。已有结果/私有日志位于上表IO目录的 `legacy-*` 文件；主控可独立决定历史模型兼容回归后续，不能据此把新版完整普通副本记为已验。
