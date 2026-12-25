# 用户增量反馈重点覆盖对照

固定读取 C# `panliming666/dof100` `dcaab226c56547d6a92a24e7bd163aa97c2d15fb`、
Rust `a4254a8eeeb4ab28e3164533a1d63d83d6081fb6`。本次核查按用户 v5 与 1.2
关注的普通材料、仓库数量、剧情列车、多目标任务、NPC 生产五个主题组织，不是对未随本次
读取提供的原 v5 附件的逐字转录或逐项销号。C# 测试源、历史实际隔离测试记录、Rust
纯模型和真实数据库回归分别列示；没有原版图形客户端验收，不从测试数量推断整体完成度。

## 一、五个重点主题

| 关注点 | C# 固定源及既有回归 | Rust 当前覆盖与尚缺证据 |
| --- | --- | --- |
| 普通材料分堆、合堆与排序 | `tests/NativeMaterialMoveMySqlRegression/Program.cs` blob `156af32375a71590a4b84b0811806c074c1d18dc`；`tests/NativeMaterialSortMySqlRegression/Program.cs` blob `e5cc453cebdc0eecb6b53bade5f6ff7759090161`。原主包合并总量30、上限余量、锁、未知属性、失败后保持及重开，均为该测试的独立断言。 | `native_material_drag.rs` `5693cb6704d1c279f10f2cdbdd61ee3168604cf6`、`native_material_sort.rs` `eb1bc1c46d689a58c3542bf69ebea48c4a9f8277`；`adapters/mysql/tests/native_services.rs` 中 `mysql84_v1_native_services_atomic_contract`、`mysql84_v1_native_services_restart_persistence` 既有实际隔离回归。仅明确四种普通模板的原上限1000有对应狭义合堆对照，不涵盖全部模板、属性或实机显示。 |
| 个人/账号仓库数量与任务联动 | 上述材料移动、排序两测试；`NativePickupCargoMySqlRegression` blob `ad27673ba9eb186909e53383787d6b1f111f8bc4`；`NativeFixedMaterialQuestCargoMySqlRegression` blob `61d0b5dfb6cb07b4020d8bdbdf47f980b4e706ec`、`NativeFixedMaterialAccountQuestCargoMySqlRegression` blob `f258b6a6b7a71b5928fd1b0ded82d5ccf263a08f`。测试说明明确区分相关与无关材料、手持数量变化、拒绝保持及重开。 | 既有账号仓库初开/第一次扩容真实隔离测试仅验证容量头，不含真实内容模型；`native_personal_cargo_layout` 只人工排列，`native_collection_material_stack_projection` 只普通材料手持读数，不能代表跨仓库内容或任务实时联动。此缺口记录为待证，不提供实际操作、重定向或转移实现。 |
| 幽灵列车剧情结算 | `tests/StoryTrainSettlementRegression/Program.cs` `09704480c2d57f334592c9fdfe59d49ccd473688`、`StoryTrainContracts.cs` `b6b3b71a7a4073d7e2cb29bf37ce19b9faa0f197`、`StoryTrainMySql.cs` `163ac2f048ec99279403a48913976b7749b43871`。源明确区分原任务3581/DGN91的同格开场70077和末层70078、末层实际战斗对象与场景对象；纯测试和可选隔离测试不同。本次未重复运行二者，不能据源码宣称新实测结果。 | `native_ghost_train_metadata.rs` `f8e4583c35f04a24a0e0565868461d24bd43571e` 与 [幽灵列车元数据](NATIVE_GHOST_TRAIN_METADATA.md) 已记录真实原对象目录和七格；不是实际列车剧情、结算或客户端镜头验证。普通其他副本的回归不证明此剧情已完成。保留原已有测试证据需求，不复刻任何结算流程。 |
| 多目标任务 | `tests/QuestEventRegression/Program.cs` `b76527d584b1712a105dc212c683aa61c5e93d1b`，明确3763四种材料、前置步骤、会话与父子任务语义；测试源分别覆盖少一种、缺会话、重复触发和父任务独立。本次只读，不作新实际运行声明。 | `native_collection_quest_catalog.rs` `97336a520f28f7922690df5ee6b3b30dc44d1a4f`、`native_collection_quests.rs` `45335020a570476cdae8d4c8c4cd14321907ce7f`、`native_shared_collection.rs` `7430bf93b9ad036f26f63a6e8b2f2eff4e0732fe`，已有只读目录和限定纯观测；82条场景物件原表不表示任务已完成。现有七类收集只读服务和通用合成任务测试不足以证明3763等真实原版多目标交付已实现。 |
| NPC 普通材料生产 | `tests/NativeProductionMySqlRegression/Program.cs` `944ea5255b147d76a60049d99d3ac56a869b744e`、`RogerProductionRegression/Program.cs` `52f74fd5d05a2257660be0884c867b13cdaa1da4`；31个配方、43种材料的来源与罗杰、梅尔文各自范围及普通数值测试有明确源证据。 | [既有服务验证记录](ROGER_PRODUCTION_SERVICE.md) 明载真实隔离 MySQL 8.4 [run 51627200481/job 159577334845](https://github.com/panliming666/dof100-rust/actions/runs/51627200481/job/159577334845) 的合成合同/重启均绿，覆盖一个已证5057配方；31个配方另有纯领域证据。不得将一个实库配方泛化为31个全部实库验证，也不等于原客户端联调。无需重复开发已有模型。 |

## 二、1.2关键反馈的边界

原 C# [1.2 核验台账](https://github.com/panliming666/dof100/blob/dcaab226c56547d6a92a24e7bd163aa97c2d15fb/docs/典藏端1.2原版BUG核验.md)
blob `7d20ed184bb880df54cf5f62ea227bf31bfdedc5` 记录12类原反馈，应作为具体问题入口，而非认定所有现象均存在：

- **宠物装备换装/消失**：C# [68cf6a5](https://github.com/panliming666/dof100/commit/68cf6a568211de0ad52fe55f995f48acd0c07ee0)
  的 `NativePetArtifactMoveMySqlRegression` 源覆盖原七步同色/异色、卸下、快照以及重开。
  Rust 236原资料、[宠物装备静态布局比较](NATIVE_PET_ARTIFACT_LAYOUT.md) 只覆盖人工完整布局；
  未形成真实宠物存档、实际通知或图形客户端的对应证据。原宠物其他任务、宝珠和形态目录不是替代验证。
- **角色技能、快捷栏和成长**：原 C# 有具体原命令、技能与保存测试；Rust 部分字段/资料和
  已证的窄进度模型不能声明所有快捷键、双套技能或成长反馈已解决。需要同版原具体项目与
  已有测试的对应记录。
- **材料、邮件、仓库**：除上表之外，C#台账记录旧原型礼盒10302653期限丢失的真实红绿
  修复 [2726e684](https://github.com/panliming666/dof100/commit/2726e6841ca1042d242b64e427a8b2266e06da5a)
  及当时完整隔离55套专项、普通3018项通过；不等于所有跨容器/多附件问题均已闭环。
- **普通副本及攻坚**：台账明确智慧引导重复疲劳修复 `30f2da7`、专项11项通过，不能泛化
  到其他副本或模式；宠物、装备属性、伤害、装扮、外观的真实显示仍需要合法同版具体观察。
- **装备、副职业、商城、成就**：原 C# 有各自已命名专项；Rust新补原静态目录与显示
  数值，未证部分不按猜测的道具条件、数值或图片推断实际可用性，不把原源元数据当作
  实际使用、计数、解锁或发放完成。

## 三、证据优先级

1. 优先保存列车原测试现有实际结果与对应版本、上述多目标原测试的现有完整结果；
   只做已有合法记录之间的只读对应，不产生新操作或替代实施。
2. 将已有宠物专项与Rust人工七步对照区分为两类验证；对材料反馈先确认原使用的模板及
   已有有限回归是否涵盖，不重复统计已覆盖的静态资料。
3. 仓库联动仅保留未证记录，不推进前已明确不开展的范围；NPC生产先引用既有实际
   隔离合同，不把纯配方清单当作额外真实运行。

不运行任何测试、生产流程、真实角色、账号、数据库、网络或客户端，本文件仅为已保存的
源/测试证据索引。原始用户反馈截图和个人资料不复制。任一缺失的数据、原行为、实际日志与
版本匹配关系保持未知。

## 四、暂缓：旧觉醒券历史任务记录缺失

用户此前明确要求暂缓。仅记录已核证据，不纳入当前修复或自动处理。
固定 C# `fd6623c` 的 `CharStore.EnlightenmentScroll.cs` blob
`a730f44b56b00cbdb5e9f7259d07e65004ba8cfe` 明确正常原12313路径已有6413任务记录联动。
`tests/FullFeatureRegression/ThirdAwakeningTrialAuditCases.cs` blob
`d23267270e47766e85610b4b89db047575041da8` 覆盖原12313场景及后续正常任务路线；
`AwakeningAuditCases.cs` blob `06e52f3c58dd8208bbdf4bffbf1e8d94b238dadc`
则是独立合成6413记录的对照，不能证明未知旧券历史已修复。
`NativeAwakeningDiscountTableReadRegression` 仅原静态数值资料测试，不是历史缺链回归。

目前没有本反馈所指非明确旧觉醒券的同版准确原模板身份与独立实际专项证据。
正常合法路径已有明确源记载，不能据此认定旧历史记录已补齐或此前余额变化安全。
后续仅在用户恢复该项且有同版原券定义、合法已有测试及可核对的原行为记录时再评估；
本 TODO 不实施历史记录补清、退款、资格推导、实际角色修改或任何真实存档操作，
也不收录个人角色及档案。当前状态：**暂缓、专项未证**。
