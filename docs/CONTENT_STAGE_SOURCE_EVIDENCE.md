# 86 / 90 / 95 / 100 阶段玩法：原始资料及证据边界

本页记录源证据与实现前提，不是内容白名单、完整历史版本复刻声明或玩家导入流程。阶段策略中的 86/90/95 上限目前属于 **100CN 规则上的阶段封顶**；只有在获得相应版本的完整原始规则、经过比对和测试后，才能将其称为历史版本玩法。默认 100CN 行为不能因早期版本资料而被替换。

## 证据等级

- **A：** 固定版本的直接服务端源码或同版资源字段。能证明该实现的明确规则，不自动等于官方同年代服务器。
- **B：** 对固定版本执行的隔离合成端到端或数据库测试，记录真实输入、输出与提交读回。测试覆盖范围之外仍未知。
- **C：** README、目录名、测试名称、社区说明；只作发现线索，不代表功能已实现/测试通过。
- **待证：** 缺少可合法取得的匹配资源、明确出处、完整规则或实测。不得生成虚构 ID、地图、奖励、购买费用或经验值。

## 86：S4 A21 参考源（不是所有 86 版本）

用户提供的 [rewio/ServerS4A21](https://gitgud.io/rewio/ServerS4A21)，公开项目 ID 49895，固定 master 提交 [5ea893b6056426d3e0167963d229a2a7efb7376c](https://gitgud.io/rewio/ServerS4A21/-/tree/5ea893b6056426d3e0167963d229a2a7efb7376c)。已通过 [GitLab API 项目元数据](https://gitgud.io/api/v4/projects/49895) 及固定提交的公开 raw 源码只读核对。源码 [MIT LICENSE](https://gitgud.io/rewio/ServerS4A21/-/blob/5ea893b6056426d3e0167963d229a2a7efb7376c/LICENSE)；这不代表第三方客户端、PVF、资源等另行授权。

[README](https://gitgud.io/rewio/ServerS4A21/-/blob/5ea893b6056426d3e0167963d229a2a7efb7376c/README.md) 说明 .NET 10 服务端、独立 SQLite 基线 `86jp-database-v1` 及需提供匹配 `Script.pvf`。未下载该资源，未执行发行包、客户端或仓库测试；以下为 A 级静态源码证据，不是 B 级运行验证。

| 领域 | 固定源码证据（路径位于 `Server/DfoServer/`） | 直接结论与边界 |
|---|---|---|
| 经验/等级 | [Game/Dungeon/ExpTableProvider.cs](https://gitgud.io/rewio/ServerS4A21/-/blob/5ea893b6056426d3e0167963d229a2a7efb7376c/Server/DfoServer/Game/Dungeon/ExpTableProvider.cs) L9–10、72–120 | 最大 86；阈值取 PVF `character/ExpTable.tbl`，任务经验及金币另由同版资源读取，实际 A21 阈值未取得。 |
| 满级处理 | [Game/Progression/CharacterExperienceService.cs](https://gitgud.io/rewio/ServerS4A21/-/blob/5ea893b6056426d3e0167963d229a2a7efb7376c/Server/DfoServer/Game/Progression/CharacterExperienceService.cs) L297–347 | 荣誉经验与普通经验分开；未满使用无符号 32 位饱和累积；已满且指定归一化时才钉在入满级阈值。不能将其冒充当前 100CN 的累计经验及满级规则，也不能将跨级行为推及所有授予来源。 |
| 真实提交边界 | [Game/Progression/CharacterExperienceCommitService.cs](https://gitgud.io/rewio/ServerS4A21/-/blob/5ea893b6056426d3e0167963d229a2a7efb7376c/Server/DfoServer/Game/Progression/CharacterExperienceCommitService.cs) L31–68 | 该锦标赛经验实现先提交库存/经验事务，再更新内存角色，不证明完整其他玩法。 |
| 入场 | [GameWorld/TownAreaPermissionPolicy.cs](https://gitgud.io/rewio/ServerS4A21/-/blob/5ea893b6056426d3e0167963d229a2a7efb7376c/Server/DfoServer/GameWorld/TownAreaPermissionPolicy.cs) L6–35、[GameWorld/DungeonAdmissionDefinition.cs](https://gitgud.io/rewio/ServerS4A21/-/blob/5ea893b6056426d3e0167963d229a2a7efb7376c/Server/DfoServer/GameWorld/DungeonAdmissionDefinition.cs) L34–75 | 城镇区域门槛来自 `town/*.twn` 的等级/任务条件；外传职业例外未验证。副本有明确已知/任务门槛/活动任务/未知分类。 |
| 次数及票据 | [Game/Dungeon/DungeonEntryLimitService.cs](https://gitgud.io/rewio/ServerS4A21/-/blob/5ea893b6056426d3e0167963d229a2a7efb7376c/Server/DfoServer/Game/Dungeon/DungeonEntryLimitService.cs) L36–63、757–762；[Game/Dungeon/DungeonEntryAdmissionApplicationService.cs](https://gitgud.io/rewio/ServerS4A21/-/blob/5ea893b6056426d3e0167963d229a2a7efb7376c/Server/DfoServer/Game/Dungeon/DungeonEntryAdmissionApplicationService.cs) L129–160、164–206 | 可见 26 项服务端次数默认及账号/角色不同作用域；准入预备后才提交成本。须先匹配同版副本、票据及默认覆盖来源，不把数字直接搬作 100CN 门槛。 |
| 装备掉落 | [Game/Dungeon/EquipmentDropLevelRule.cs](https://gitgud.io/rewio/ServerS4A21/-/blob/5ea893b6056426d3e0167963d229a2a7efb7376c/Server/DfoServer/Game/Dungeon/EquipmentDropLevelRule.cs) L7–29 | 图鉴等级相交选池规则可证，不能证明任一具体装备真实掉率或当前版本适用。 |
| 龙跃、升级奖励 | [GameWorld/EquipmentGrowDefinition.cs](https://gitgud.io/rewio/ServerS4A21/-/blob/5ea893b6056426d3e0167963d229a2a7efb7376c/Server/DfoServer/GameWorld/EquipmentGrowDefinition.cs) L9、82；[GameWorld/CharacterLevelUpRewardCatalog.cs](https://gitgud.io/rewio/ServerS4A21/-/blob/5ea893b6056426d3e0167963d229a2a7efb7376c/Server/DfoServer/GameWorld/CharacterLevelUpRewardCatalog.cs) L14–42 | 成长来自 `etc/equipment_grow.etc`；升级奖励来自 `etc/serverparameter_chn.etc`，严格五字段及唯一等级。未知两个文本字段不应猜为职业/活动限制。未取同版数据。 |
| 团本 | [Game/Raid/AntonRaidTimerConfiguration.cs](https://gitgud.io/rewio/ServerS4A21/-/blob/5ea893b6056426d3e0167963d229a2a7efb7376c/Server/DfoServer/Game/Raid/AntonRaidTimerConfiguration.cs) L11、167–182；[Game/Raid/RaidContentGateway.cs](https://gitgud.io/rewio/ServerS4A21/-/blob/5ea893b6056426d3e0167963d229a2a7efb7376c/Server/DfoServer/Game/Raid/RaidContentGateway.cs) L5–7、62–86 | 安徒恩计时及两段配置缺失 fallback 2400s；未来团本 seam 默认关闭，不是玩法已实现证明。 |

实际源码目录还包含异界、地狱派对、次元掉落相关机制、死亡塔、特殊及连续副本、团本、装备用途、技能、副职业、NPC、任务等领域；具体名称、可用性和数值须逐项由同版源证据和测试确认。

## 90 与 95：历史规则分开核验

### 90：S5A3 的明确版本配置（含后来移植内容）

固定 [Cec1c/ServerS5A3 c4c91677afb1db3d76f88026a76fd83689c7ec3f](https://github.com/Cec1c/ServerS5A3/tree/c4c91677afb1db3d76f88026a76fd83689c7ec3f)。[README](https://github.com/Cec1c/ServerS5A3/blob/c4c91677afb1db3d76f88026a76fd83689c7ec3f/README.md) L7–18 明确 GitHub 权威入口而 GitGud 异步镜像、`official-24.9` 客户端、Go/MariaDB11.8。L44、95、106 列出 V221 累计修复与剑影、名望、活动等后续兼容内容。因此这是现代 90 客户端规则工程，绝非未经改造的历史90快照。README 声明 GPL-3.0，不能直接复制其实现；只读规则证据如下。

- [adventure_runtime.go](https://github.com/Cec1c/ServerS5A3/blob/c4c91677afb1db3d76f88026a76fd83689c7ec3f/go-server/internal/services/dnfbridge/adventure_runtime.go) L23–26 实码明定 NoPack DNF90 profile 上限90，尽管 PVF 含后续等级兼容行。不能从表长猜等级上限。
- [experience.go](https://github.com/Cec1c/ServerS5A3/blob/c4c91677afb1db3d76f88026a76fd83689c7ec3f/go-server/internal/modules/dnf/progression/experience.go) L19–71 对已证明的 max level 使用加载后的 PVF 阈值，保留原始 gain/previous 以供荣誉专家记账与乐观提交，封顶只限角色累计值，不抬高短旧 ledger。其 uint32 与当前100CN uint64/封顶行为不同，不能直接套用。历史90阈值数值待同版合法资源。
- [anton_program.go](https://github.com/Cec1c/ServerS5A3/blob/c4c91677afb1db3d76f88026a76fd83689c7ec3f/go-server/internal/modules/dnf/raid/anton_program.go) L12–17、69–104 真正编译普通安徒恩独立 PVF 指令；[luke_program.go](https://github.com/Cec1c/ServerS5A3/blob/c4c91677afb1db3d76f88026a76fd83689c7ec3f/go-server/internal/modules/dnf/raid/luke_program.go) L12–38、127–159 真正独立卢克两阶段图，只共享低级符号和时钟执行器，不混用安徒恩规则；[luke_entry.go](https://github.com/Cec1c/ServerS5A3/blob/c4c91677afb1db3d76f88026a76fd83689c7ec3f/go-server/internal/modules/dnf/quest/luke_entry.go) L11–57 将频道准入所需任务/道具与入团消耗票据分开，并从 PVF 定义加载、拒绝不完整条件。能证明该项目有分离的团本规则，不等于所有历史90的准入已证。
- [fiendwar_program.go](https://github.com/Cec1c/ServerS5A3/blob/c4c91677afb1db3d76f88026a76fd83689c7ec3f/go-server/internal/modules/dnf/raid/fiendwar_program.go) L10–35 另读取 `etc/raid/fiendwar/fiendwar.etc`。配合同项目较新兼容内容，这是防止误把仓库全部玩法标为原始90的反例。

100CN 的同名安徒恩/卢克与此不是同版，必须按源规则独立建模。没有已核实的全阶段历史玩法白名单。

### 95：S5A9 次要设计参考

用户已批准参考 [Cec1c/ServerS5A9](https://github.com/Cec1c/ServerS5A9)，固定提交 [48bed22004d8e8f5744936f1fab364c52f3e24c4](https://github.com/Cec1c/ServerS5A9/tree/48bed22004d8e8f5744936f1fab364c52f3e24c4)。已只读核实 [README](https://github.com/Cec1c/ServerS5A9/blob/48bed22004d8e8f5744936f1fab364c52f3e24c4/README.md) L9、16、18–24：项目描述为 95 级，.NET10 / CP936，MariaDB10.11+ 主线及 Rust UDP 边车，并列举 95 内容。此处仅 C 级项目描述，不是每项内容的历史规则、准入或运行证明；仓库声明没有实际游戏客户端、PVF 或玩家存档。许可证为 [GPL-3.0](https://github.com/Cec1c/ServerS5A9/blob/48bed22004d8e8f5744936f1fab364c52f3e24c4/LICENSE)，不能直接混入未核许可证相容性的 Rust 实现。

[VALIDATION.md](https://github.com/Cec1c/ServerS5A9/blob/48bed22004d8e8f5744936f1fab364c52f3e24c4/docs/VALIDATION.md) L3–29 的 2026-12-19 无 PVF 诊断自报 RunCoreAsync 518/543 顶层调用未抛异常，其中 2 项 SKIP、25 项失败；真实 PVF、MariaDB 实库与完整 Boss 流程未运行。它的独立战斗/任务/事务设计可供评估，但没有已经核实的 95 专属历史经验曲线、准入或奖励映射可直接进入当前 100CN 规则。

## 100：保留当前 100CN 源及行为

固定 C# 当前整合版本 [375259ed58931bf68ed36d4b0079e44ec336194e](https://github.com/panliming666/dof100/tree/375259ed58931bf68ed36d4b0079e44ec336194e)，[CharStore.cs](https://github.com/panliming666/dof100/blob/375259ed58931bf68ed36d4b0079e44ec336194e/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/CharStore.cs) blob `a18d884c9a224753b3c6bc0590763603508033bf` L2976–3016及3152–3165，[CharStore.Growth.cs](https://github.com/panliming666/dof100/blob/375259ed58931bf68ed36d4b0079e44ec336194e/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/CharStore.Growth.cs) blob `66274254eadbd47197c703d024c72f4aee168337` L41–73：等级上限100，当前累计经验表及饱和处理，跨级需包含技能免费等级、槽位、SP重价/退款及副职业等级的原版副作用。实际 100CN 累计阈值：

| 阶段等级 | 100CN 当版累计阈值 |
|---|---:|
| 86 | 821159015 |
| 90 | 1732686583 |
| 95 | 3320457250 |
| 100 | 5317313722 |

数字是 100CN 当前版本，而非历史86/90/95各版经验表。当前 C# [AntonRaidCatalog.cs](https://github.com/panliming666/dof100/blob/375259ed58931bf68ed36d4b0079e44ec336194e/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/AntonRaidCatalog.cs) blob `06fa8b4118534e0394a17bfa171dcaf14dd39c5a` L13、22 直接规定票据及 100 级门槛。即使早期版本也有安徒恩，仍不得删减或降低该现有 100CN 准入。

已验证 Rust 现有原生持久角色只支持严格的已证低等级成长闭域（旧 NPL1/2/3 不支持任意高等级角色）；阶段策略测试与真正角色经验写入属于不同验收。不存在由已提交教程自动证明实际角色已经能升至86/90/95级的结论。

## 后续实现原则

- 版本 profile 的稳定身份应包含来源版本/适用客户端、资源身份及规则集合版本，独立于阶段的 max level。默认 100 的当前原版业务不可被早期 override。
- 同一名称或数值 ID 不证明规则等价。副本准入需同时满足真实版本可用性、原版等级/任务/票据/次数等门槛；未知历史阶段不默认开放，也不编造映射。
- 每版先核验可合法访问的同版 PVF/配置、路径及哈希，再进行受限解析和交叉比对；只记录必要事实和自产测试，不提交受保护客户端/PVF或其他原始资产。
- 真实阶段升级应由同一服务器权威在角色、资产、阶段版本和实际提交证据下处理；不降级，不把已丢弃经验存为可追领的银行余额，不将不完整旧角色伪造为当前角色。
- 实施后以同版真实规则和隔离角色的正反例验证普通等级、地图/任务准入、次数票据、掉落/养成及持久化。高等级幅度的测试合成经验必须明确不是实际刷图所得，不授予真实玩家，不是生产导入权限。
