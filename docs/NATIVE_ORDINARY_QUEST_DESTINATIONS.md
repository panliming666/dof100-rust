# 原版普通任务地点元数据

独立只读目录对应原 `EpicQuests.Range` 表：C# `epic-quests-meta.json` f082f9c5 的36个地点记录全部与 `past-quest-texts.json` 831b9408 原任务 `[reach the range]` 六个整数逐项一致。保存 town/area、原矩形、原 `[npc index]` 与 `[complete npc index]`；源 -1 表示未指定，源0保留为实际原索引，不缩窄 u32（例8759原400001176→400001174）。NPC索引是任务元数据，不代表已解析到地点的实际NPC实体，不能作为数组偏移使用。

独立于现有 ExileRange 16项（12217恰为两表重叠且矩形一致）。不推断普通NPC范围7项或其它任务的地点，不证明任何世界树名称映射、客户端导航或崩溃修复，不处理任务接取、计数、完成、奖励、实际移动或传输。

测试：`cargo test -p dof100-domain --test native_ordinary_quest_destinations --locked`，全36项原数值与矩形边界、原始NPC完整宽度、未知查询和独立来源。

## NPC 任务独立来源的末项展示

固定 C# `246b876`，`NpcQuests.cs` blob
`dbb813e8766a0d71b7e3ac47e3475039a910821e` L17–19，原 `Destination`
明确取 meet 两种格式 Data 数组末项，未知或空数组返回 -1。原
`npc-quests.json` blob `085ac5054c805870a726797ef4aae2e9bf46ce2c`
包含 634 项唯一原任务（607 meet、27 seek n meet），均有非空 Data。
此查询只保留 ID 与原末项，不复制其他字段。

新增 `npc_quest_destination` 仅查询该原静态表，保留源明示 -1
（6218、6315、6380）与未知 None 的区别，不为不在该原表的项生成目标。
例如 3173 的原末项为 29 而非 Data 首项；任务 9758、9759 分别为
500000173、500000175，保留全宽数字。C# 的运行时目录另有扩展，
本切片不推断、不补充 Neo 行，也不从现有36项矩形目标回退。
不涉及实际 NPC 位置、路线许可、任务、角色、存档或消息，更不表示
世界树提示闪退已通过原客户端验收。无独立实际 C# Destination 回执可据；
这是源码中的只读映射对照。

完整固定表按 quest u32 LE 与 destination i32 LE 的排序数值指纹：
`1ebc60247bd4fff7`。单元测试覆盖 634 行逐查询与指纹，独立测试覆盖原例、
宽值、3 个 -1、未知以及旧矩形目标不变。
