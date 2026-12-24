# DOF100 Rust 重写工程

私有、独立的 Rust 服务端开发线，面向合法授权的本地测试。与现有 C# 功能融合线分开维护，以可重复测试验证行为与性能。

初始阶段只做合成领域模型、角色存储与最小测试入口；不是可玩版本，不包含实际客户端、游戏资源、真实玩家数据或登录绕过。

开发分支使用中文 Conventional Commits，功能、修复、测试和文档按实际变更划分。主线保持稳定。

## 当前状态（合并基线 71dedae）

- 核心角色、库存、金币、任务、普通疲劳及 V1–V4 快照兼容读取、内存和 Unix 文件仓库均有实测回归；限定原版赛丽亚商店、原生槽、称号/纹章实例、C19 及 N13/N14 离线同步和普通搜集任务 C33/N561 已合入。尚不代表完整装备系统或客户端联通。
- 独立 MySQL 适配器已实测隔离 MySQL 的存储事务与真实重启持久化，包括 v1–v3、版本冲突、限定业务服务；最近联合验收包含28次数据库相关回归执行。它不等价于所有业务已接真实数据库，不兼容导入 C# 存档。核心 workspace 基线 Rust 1.85，适配器另有较高最低工具链及独立依赖。
- 原版 C25 31 条材料制作配方/43 个模板的纯资产计划、可信制作服务及离线协议投影已合入（协议合入 `0138bd44`）。隔离 MySQL 8.4 真实 C25 测试证明梅尔文配方5057×2、原材料与100金币原子扣除、成品×2、CAS冲突拒绝及重启保持；并非31配方均做过真实数据库逐项验收。[真实 CI 记录](https://github.com/panliming666/dof100-rust/actions/runs/51627200481/job/159577334845)，[原版 C25 服务](docs/ROGER_PRODUCTION_SERVICE.md)。
- C305 账号金库开通及 C306 首次扩容的限定可信应用/存储事务已合入；团本入场/计时、普通战令仅有已证领域、限定服务和存储切片，非整个玩法完成。
- 目前没有真实网络监听、完整游戏会话/认证、实际原版客户端端到端游玩或生产部署验收；未实现玩法不能据以上测试数推算完成率。

以下为历次里程碑历史记录，早期“无 MySQL”“无原生槽”“无校验计算”等描述仅指当时切片，不代表目前全仓库现状。

## 最初可运行内容（历史）

- `dof100-domain`：非零账号/角色 ID、合成角色状态输入边界、余额溢出与余额不足检查。
- `dof100-storage`：账号作用域、内存仓储参考实现、版本比较写入、并发覆盖冲突保护。
- `dof100-server`：只提供命令行自检，无网络监听或客户端接口。

## 核心 workspace 构建与测试

需要 Rust 1.85 或更新版本（实际验证工具链：Rust 1.100.1）；核心 workspace 无第三方 crate 依赖；独立 MySQL 适配器不在这一构建命令内。

```sh
cargo fmt --all --check
cargo test --workspace --locked --offline
cargo clippy --workspace --all-targets --locked --offline -- -D warnings
cargo build --workspace --release --locked --offline
cargo run -p dof100-server --release --locked --offline -- --self-test
```

预期自检输出：

```text
SELF_TEST_PASS revision=1 gold=75 backend=memory network=disabled
```

合成测试不读取真实客户端或现有玩家数据库。早期里程碑当时尚无 MySQL 持久化及游戏协议；当前进展以顶部为准，客户端端到端验收仍待实现。详细路线见 [架构与里程碑](docs/ARCHITECTURE.md)。

当前已增加合成跨角色金币事务契约（内存参考实现）：检查两侧账号与版本，资产扣减和增加必须一起提交，溢出、余额不足或并发冲突时均不改动存储。它不是原版交易功能验收。

合成背包数量事务已独立提供可配置容量与单栈上限、重复行合并、整批扣除/发放及版本冲突保护；同一批次失败不会产生部分物品变更，也不会改变余额。未连接 PVF、实际槽位布局、装备实例或原版购物/领取协议。

独立运行背包事务入口（合成规则）：

```sh
cargo run -p dof100-server --release --locked --offline -- --inventory-self-test
```

输出：

```text
INVENTORY_SELF_TEST_PASS revision=1 slots=2 items=7 gold=0 backend=memory network=disabled
```

合成金币购物篮：可信目录配置商品、金币单价和每件产出；购买者只提交商品 ID 和件数。金币与物品共用一次角色版本提交；价格、数量、余额或容量不合法时整批回滚，同一旧版本重放不能重复扣款或发放。

```sh
cargo run -p dof100-server --release --locked --offline -- --purchase-self-test
```

预期输出：

```text
PURCHASE_SELF_TEST_PASS revision=1 spent=35 gold=65 items=7 backend=memory network=disabled
```

这是合成规则自检，未接入真实商城 SKU、点券、支付、原版购物协议或 MySQL；版本冲突保护不等于持久化请求 ID 去重。

类型化合成应用服务组合角色查询、金币购买和同一账号角色间转账。调用者账号单独提供，普通命令不能任意发放金币或物品；跨账号角色请求统一返回角色不可用，不返回他人快照。可信内部物品批处理单独入口，不可直接映射用户输入。响应错误使用合成枚举，版本冲突不自动重试。

```sh
cargo run -p dof100-server --release --locked --offline -- --service-self-test
```

预期输出：

```text
SERVICE_SELF_TEST_PASS revision=1 gold=30 items=4 backend=memory network=disabled
```

未实现身份认证、网络监听或真实 DNF 协议；调用方须独立校验身份和内部业务许可。

合成任务流程：可信目录配置前置任务、有序步骤、NPC/对象事件、材料与奖励。必须先激活任务，匹配活动步骤及可信事件后才能推进；成功消费事件 ID、角色进度、材料与奖励共用一次角色版本提交。普通命令不开放任务推进，实际 NPC/对象事件来源必须由后续业务层独立核验。

```sh
cargo run -p dof100-server --release --locked --offline -- --quest-self-test
```

预期输出：

```text
QUEST_SELF_TEST_PASS revision=2 gold=5 items=2 backend=memory network=disabled
```

仅为固定合成目录及内存任务日志验证，非真实 DNF 任务、NPC 对话协议、事件认证或 MySQL 存档。

Rust 角色快照 V1 已提供独立字节编码/恢复接口 `SnapshotCodec`：包含账号/角色标识、角色 revision、基本属性、全部背包数量、任务进度及成功消费事件 ID。格式版本、规则代数、长度、CRC32 与领域约束不符均拒绝；CRC32 仅检测意外损坏，不提供认证。当前只是可供后续持久化层使用的编码，不是实际数据库、原版 C# 存档格式或兼容导入器。

Unix 合成文件仓储 `SnapshotFileRepository` 可在独立测试目录真实创建、提交和重新打开 V1 完整快照；采用同目录临时文件写入/同步/原子重命名/目录同步，单目录独占标记及已有角色版本校验。失败路径与并发测试使用可丢弃合成目录。仅适合小规模持久化正确性验收，不是生产 MySQL、跨进程并发或数据库性能替代。

`dof100-wire` 已按固定 C# 源码基线建立独立通用帧范围解析，以及普通疲劳通知、接受/放弃任务成功消息体的限定布局测试。只读未验证帧、无校验计算、完整帧生成、登录、网络或游戏操作；真实客户端兼容未验收。详见 [协议证据和界限](docs/WIRE_BASELINE.md)。

首个基于真实 C# 生产规则的玩法子集：普通单人副本一点评估及每日疲劳（默认156，中国06:00日界），独立可信入口、角色版本 CAS、事件重复保护和已提交后 N36 消息体。规则仅适用于可信目录显式允许的普通一点评估，不内置真实副本ID，不代表实际客户端入场或特殊规则。角色快照升级至 V2，兼容读取 V1 且疲劳缺失不隐式补满。

```sh
cargo run -p dof100-server --release --locked --offline -- --fatigue-self-test
```

```text
FATIGUE_SELF_TEST_PASS revision=1 remaining=155 used=1 limit=156 backend=memory network=disabled
```

详见 [固定 C# 疲劳规则及边界](docs/FATIGUE_BASELINE.md)。


原版原生背包 V3 第一切片：赛丽亚15商品及3037的原生槽、锁、扩展和独立称号实例同角色CAS持久化；V1/V2缺失保持None，不自动迁移。仅显式可信初始化的测试角色启用，通用未适配物品路径拒绝而不是造成双状态漂移。详见 [原生背包限定范围及验收](docs/NATIVE_BAG_STATE.md)。真实客户端/MySQL及其他装备类别未验，MOD暂缓。


原版同背包移动第一切片：固定 C# 82ec3bf 的 C19 行为证据，已初始化 V3 限定物品支持具体槽/独立实例校验、整栈移位互换、拆分叠放、锁/扩展及快栏，与同版本角色CAS原子提交，聚合资产不变。真实原版C19网络/其他装备属性与MySQL未验。详见 [同背包移动合同](docs/NATIVE_BAG_MOVE.md)。


原版限定称号穿戴第一切片：400330062 可在已知穿戴位与原生背包之间按独立实例、槽锁、双侧期待状态及可信资格批准进行原子交换。V4 保存明确穿戴状态，V1–V3 缺失保持未知；携带及穿戴总资产守恒。完整装备资格、属性、真实C19客户端及MySQL未验。详见 [原版称号穿戴交换](docs/NATIVE_TITLE_WEAR.md)。


原版C19已知28B请求与11B成功/9B普通失败消息体，离线连接已验证原生背包与限定称号事务。可信完整位置实例、版本、资格不能从客户端模板推断；仅实际已提交 receipt 生成成功ACK。未接真实客户端及后续同步消息。详见 [C19离线协议合同](docs/C19_ITEMSPACE.md)。


原版N13主背包及限定N14普通/称号行的严格离线合同，附同次已提交C19快照的可信属性与钱包投影同步计划。完整穿戴N13、N2人物刷新、真实属性来源及客户端仍未实现，不伪造属性或发送不完整快照。详见 [N13/N14同步合同](docs/N13_N14_SYNC.md)。


已核实固定称号400330062原版等级/部位/稀有度，新增服务器由已保存角色及固定模板独立判断资格的限定可信入口。未知真实装备记录/换装引用时拒绝，不默认空属性；V4与原手动可信批准接口兼容。详见 [原版称号资格合同](docs/ORIGINAL_TITLE_ELIGIBILITY.md)。
