# 3145 / DGN3 原版击杀与通关经验候选

只计算此条普通原版主线路线的 source-proven 经验**候选观察**，不分配怪物掉落、不授予经验、不完成任务、不写角色、不开启客户端协议。没有现成完整九号职业任务流程最终经验实测可宣称。当前活动与账号/角色条件必须真实已知，缺失拒绝。该模块依赖固定实际 [5d96f20d5d7e98c2ba0c4f6b9da87d7862c8b602](https://github.com/panliming666/dof100-rust/commit/5d96f20d5d7e98c2ba0c4f6b9da87d7862c8b602) 的 `native_early_story3145` 源目录及 hostile membership，不建第二份逐怪数据。

## 真实原版源

C# 当前固定 [89c2ae96840ac2fd2b6a8e8f2e356e137809f520](https://github.com/panliming666/dof100/tree/89c2ae96840ac2fd2b6a8e8f2e356e137809f520)，各文件位于 FreshRoot：

- 实际运行 `Packets.ExtendedRooms.cs` blob `d499f43c000c5d13c95f9083f28553d12b333321` 先读 gzip，再由 `extended-quest-rooms.json` blob `304a7bcd1aeab55d93a287a1dd484249ff85e083` 覆盖相同 map。3145 六房共28敌，27个实际 Lv3，仅76125/427为 Lv5；76126/429是Lv3 boss，430非敌。**不能将旧 gzip 的 Lv5 当真实最终数据。**
- `Packets.cs` blob `95d9ca89daff35a5d07bf647985a7ee5d35be17d` L12562–12624：原普通当前规则使用 MonsterExpTable[Lv3]=72、[Lv5]=95，normal index0=1.3，按 stage trunc 再乘等级差惩罚。实际 `GameServer.cs` blob `6b604b0d86baf13cfe3c87acf36f9ae4d06bd096` L5240–5292 再×2，朋友/场景退场等排除；不是后来 GiteeNamedExperience 纯公式测试所代表的替代生产行为，boss type3 在这个实际 C39 路径不另外×4。
- 原当前等级必须在每次真实事件之前重新取得，不能固定一个倍率乘28。Lv3 怪：原角色Lv1–2单击杀未加额外 modifier 的 source amount 208、Lv3–6为186；Lv5 角色Lv2–4为274。整数百分比仅对这两个固定小数值与原 staged trunc 等价，不泛化全表。前4怪若从实际教程1248并且没有额外modifier，数学预测2080/Lv3；这不是实测原版结果，也不计算整图固定总经验。
- `GameServer.ElfBonuses.cs` blob `5cb3ffc416fec6cafa829d606ed13fcc94cf8940` L60–91：实际当前选角/账号、合法活动、有效 ring recipe 的 Opal gem2 才×2，C39 在此后调用 `CharStore.GrowthContract.cs` blob `6da7117df0348edb925c564eb4a0b2a4523332fd` L21–27 的成长契约20%（仅原角色<100），基础是当前已改后的金额。击杀不使用任务经验药。已经100只保留原 amount 的观察，不授予角色或账号经验。
- 原通关 `Packets.cs` L12628–12704：DGN3 basis Lv5，ClearExpByLevel[4]=293，normal floor380；`GameServer.StorySettlement.cs` blob `e6d43ae1b26e020cb5b0e312c74bdda2bc0ca4b4` L34–66：普通结算先×3为1140，只在真实最后目标通关结算，不是每房间给予。先 Opal，再 adventure-level 加成（`AdventureRules.Pvf.cs` `888630d4af06f85e1b0a6051d6a6e1cf19864995` L28，Lv1=0%、Lv2–40=10%），premium reward-grade20% 与黑钻5%相加，随后实际SummerFruit clear elixir×3、Assault×3/2、Joann×2。原 `SoloPerks.cs` 的 Legacy 是房间2/无黑钻，但不默认调用方具该档；`GameServer.JoannPotions.cs` `bb468732a344dc0c3e0fb73296754366d638ccca` L30–35 需要真实剩余次及适用副本等级。各项必须由真实当前观察提供。
- 原 C16 DGN3 normal0，固定启动疲劳消耗1（`StoryEntry.Pvf.cs` `df76fc0d9c82dff7f16a06a0737f209ff1eca3b2` L58）；C39 和普通 C45 房间移动无此处单独疲劳倍率。实际疲劳是否扣除、合法进入、房间和结算全流程仍是角色事务的实际 proof，不在此处假定完成。

## 边界

`observe_native_dgn3_kill_xp`、`observe_native_dgn3_clear_xp` 只接收已有源目录真实成员观察和 explicit job9/raw-grow0、当前 entry/XP、普通 normal difficulty、该时点的真实 modifier 状态。未知、非敌、错 entry/难度/场景、没有观察 first death 或 clear started/confirmed、已发布结算等均拒绝。通关仅接受末图原 boss 成员。输入观察的真假仍必须由未来独立实际权威证明，`Some(true)` 本身不授予资格。不能重复计奖或实际发回包，因为此处没有任何授予功能。

现行 C# C39 同时有任务、战斗磨损、掉落、活动和账号副作用，C46 有真实结算/卡牌/进度/事务及消耗次数；不可仅凭这个 prospective amount 声称完整实现。Rust 阶段等级 cap、实际事件去重、角色与完整资产/任务/账户状态同次原子提交由后续真实 owner 持久化层负责；这里不修改现有 NPT1/Stage12。
