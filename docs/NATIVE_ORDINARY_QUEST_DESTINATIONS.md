# 原版普通任务地点元数据

独立只读目录对应原 `EpicQuests.Range` 表：C# `epic-quests-meta.json` f082f9c5 的36个地点记录全部与 `past-quest-texts.json` 831b9408 原任务 `[reach the range]` 六个整数逐项一致。保存 town/area、原矩形、原 `[npc index]` 与 `[complete npc index]`；源 -1 表示未指定，源0保留为实际原索引，不缩窄 u32（例8759原400001176→400001174）。NPC索引是任务元数据，不代表已解析到地点的实际NPC实体，不能作为数组偏移使用。

独立于现有 ExileRange 16项（12217恰为两表重叠且矩形一致）。不推断普通NPC范围7项或其它任务的地点，不证明任何世界树名称映射、客户端导航或崩溃修复，不处理任务接取、计数、完成、奖励、实际移动或传输。

测试：`cargo test -p dof100-domain --test native_ordinary_quest_destinations --locked`，全36项原数值与矩形边界、原始NPC完整宽度、未知查询和独立来源。
