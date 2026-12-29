# Windows 本地金币契约专项

`gold-contract.ps1` 默认只列计划。显式 `-Execute` 才编译、创建本轮隔离数据库并执行。脚本从目标仓库专用 workflow 读取五个 exact target，并核对全部必选函数、固定源 pin 和通过标记。Source33、parser19、SQL33及并发胜者1、晚期通知前缀1、真实TCP9均须执行，缺任一项即结束失败。

```powershell
# 文件系统计划：不读管理员凭据，不连接数据库，也不构建 FreshRoot。
./tools/local-parity/gold-contract.ps1 -RepoRoot D:/dnf/目标Rust树

# 由主控在共享 FreshRoot 与 MySQL 空闲时执行。
./tools/local-parity/gold-contract.ps1 -Execute `
  -RepoRoot D:/dnf/目标Rust树 `
  -ToolRoot D:/dnf/rust-parity-audit/local-env `
  -MysqlBin D:/dnf/rust-parity-audit/local-env/mysql/mysql-8.4.13.1-winx64/bin `
  -AdminDefaultsFile D:/dnf/独立五键管理员.cnf
```

目标 Rust 树须已包含金币契约实际宿主与 TCP 候选，并且 tracked/untracked 工作区干净。C# 固定 `c1a8d2be81b08db83ca07f8595bc9188253f1f09`，默认 checkout 为 `D:/dnf/rust-parity-audit/csharp-dev-20261229`。Rust 固定1.88.0 Windows；默认 `ToolRoot/cargo` 为完整离线 Cargo 缓存，输出独占 `ToolRoot/targets/gold-contract-parity`。可用 `CargoHome`、`CargoTargetDir` 显式指定其它项目内缓存和独立输出目录。

默认公开 NuGet 目录是固定 C# 树的 `100CN/构建支持/离线包`。`-PublicNugetFeed`（别名 `-NugetFeed`）可另指定本地公开四包目录；全部 SHA512 逐项核对后复制进本轮私有 feed，restore/build/run 均全局固定 NuGet 配置及私有包缓存，始终离线。复用共享 `ToolRoot/locks/freshroot-c1-build.lock`，同时持有专属 `gold-contract-parity.lock`。每个子进程默认900秒上限；`MaxStageSeconds` 可指定30..3600秒，超时只终止该脚本亲自启动的进程树。

管理员 defaults 仅允许 `[client]` 下 user/password/host/port/protocol 五键。数据库仅连接 `127.0.0.1:33360`，核对端口、loopback bind、本地文件导入关闭和实例UUID；本轮自建 `dnf100_gold_source_数字`、`dnf100_gold_rust_数字` 两库与随机隔离用户，SQL通过标准输入、密码通过私有defaults或子进程环境传入。清理前重新核同一实例UUID，仅清理内存及私有清单中已确认CREATE成功的本轮资源。

公开输出限固定摘要、编译错误号和受限源码位置。原始日志、source.json、NuGet缓存与所有权清单保存在 `ToolRoot/private-gold-contract-runs/本轮目录`，DACL仅当前Windows用户和SYSTEM；私有摘要记录具体Rust提交、workflow摘要与清理结果。脚本不变更服务启动配置，不连接其它实例，也不输出密码、账号、UUID或原始状态。

本脚本交付时仅执行PowerShell语法分析、默认Plan及显式Plan；Source、SQL和TCP实际运行交由主控统一安排。

## 普通背包扩容专项

同一runner增加 `-Suite bag-cash-expansion`，原默认Gold五项合同保持。背包合同强制原Source33、原Core完整SQL33/79帧/并发胜者1、真实HTTP/C4/C64网络10（4成功6拒绝）三项exact和两个Source通过标记。它使用独立 `dnf100_bagcash_source_数字`、`dnf100_bagcash_rust_数字`，独立 `targets/bag-cash-expansion-parity`、`bag-cash-expansion-parity.lock` 和 `private-bag-cash-expansion-runs`，仍共用FreshRoot源锁及四包离线策略。实例UUID和本轮已成功CREATE的清单校验规则相同。

```powershell
./tools/local-parity/gold-contract.ps1 -Suite bag-cash-expansion -RepoRoot D:/dnf/背包宿主候选树
# 主控安排后，按相同连接/私有defaults参数再加 -Execute。
```

此扩展已做语法分析及两family Plan对照，未运行数据库或FreshRoot。名称为Gold的旧脚本位置保留，以免既有命令改变路径。

## 复活币专项

`-Suite coin-cash` 强制Source48/五商品（37成功）、SQL48/463帧/并发胜者1和完整Dispatch/NativeTCP10（6成功4拒绝）三项exact；另从同一CI合同执行coin writer独立纯门禁，验证两入口均拒非币重复槽，旧币聚合后仍过唯一槽检查。Source实际非币重复槽拒绝用例保留，该纯门禁不替代任何Source、SQL或TCP断言。

使用独立 `dnf100_coincash_source_数字` / `dnf100_coincash_rust_数字`、`targets/coin-cash-parity`、`coin-cash-parity.lock`、`private-coin-cash-runs`。仍默认Plan、显式Execute，同一实例UUID和本轮确认CREATE清理，仍只离线四包与共享FreshRoot锁。扩展交付仅做语法检查、三个family Plan；数据库与Source统一由主控执行。

## 普通物品14/15叠堆购买专项

`-Suite stack-cash` 强制Source76/八商品、SQL76/741帧/并发胜者1以及完整Dispatch/NativeTCP10（6成功4拒绝）三项exact和两个Source标记。使用默认严格收货接口，保留快捷栏优先、getter原顺序合并、锁位、满堆另开、满包与非法重复槽拒绝、正材料池与旧凭据全部断言。

独立资源为 `dnf100_stackcash_source_数字` / `dnf100_stackcash_rust_数字`、`targets/stack-cash-parity`、`stack-cash-parity.lock`、`private-stack-cash-runs`。默认Plan，显式Execute，共享FreshRoot锁与同一离线包完整性和实例身份校验；既有Gold/背包/coin必选合同保持。新增阶段实际是否通过以对应执行摘要为准。

## 时装背包45档扩容

`-Suite avatar-cash-expansion` 强制固定c1 Source114/45商品、SQL114/166帧/并发胜者1和完整Dispatch/NativeTCP10（5成功5拒绝）三项exact。资源前缀 `dnf100_avatarcash_*`，其余私有日志、独立target、默认Plan和实例清理保持同一规则。覆盖单次购买成功无C64 ACK、拒绝无钱包通知、旧时装容量推导、损坏档位、当前ID缓存和正池凭据；不把普通背包扩容的回包合同套用于时装购买。

## C44 原时装扩容券

`-Suite avatar-expansion-coupon` 强制固定c1 Source120/45券、SQL120/236帧/并发胜者1和完整Dispatch/NativeTCP10（5成功5拒绝）三项exact。独立两库前缀 `dnf100_avatarcoupon_*`，共享FreshRoot锁、四包离线、原始私有日志和实例UUID确认后仅清理本轮资源。保留12字节带请求信息的失败回执、短请求/零码差异、原slot唯一性、锁定和剩余份数，不用C64点券购买合同代替C44消费。

## C1 个人仓库扩容凭据与缓存

`-Suite personal-cargo-cash` 强制c1 Source64/16商品、SQL64/152完整帧/并发胜者1、FullDispatch与NativeTCP11（6成功5拒绝）三项exact。独立前缀`dnf100_personalcash_*`，保留旧68专项pin、旧raw/hidden、原Level旧头保存、缺失切装清理与旁角色缓存全断言。仍默认Plan、固定离线包和实例确认清理；所有子进程显式`CARGO_INCREMENTAL=0`，同family复用明确指定的target。

FD72 独立套件：使用 -Suite account-cargo-box-fd72，自动选择固定 fd72e69992bcdf9cf46257469944832420df8a28 源树，完整执行绑定策略54、三箱存取原始60、SQL60（含两类回滚及并发）和真实TCP12。其它套件继续保持各自 c1 pin。默认Plan，只有 -Execute 建立独立临时schema/user；共享Source锁沿用原有有界保护，日志保持私有。

FD72神话之光套件：-Suite myth-light-fd72，三项exact覆盖原目录/分类、43条真实持久存取及并发、12条实际TCP。Source成功后在本轮私有suite目录写synthetic-replay.json，仅保留合成登录证明、MAC、账号和Source fixture路径/完整SHA256及pin，不保留管理或数据库凭据；文件继承current SID+SYSTEM DACL，禁止提交或公开内容。可供主控复用同一Source输入，仅为Native测试创建新的隔离schema/user，无需重建Source。
