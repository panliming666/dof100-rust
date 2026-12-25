# 原版普通材料分栈与收集任务显示位只读回归

源 C# `quest-collection-drops.json` blob 50134411c3027980f80a55c15a85668b60fb3239：156要求3034×1000、3035×1000、3155×100、3150×100。这里只验证3155/3150这两个普通材料目标，不创建角色、账号或任务状态，不判断实际接取/完成资格、不走C34。另两个共享晶块目标始终缺失，不读/造角色晶块镜像，也不声明账号材料余额。原 C# `QuestCollectionDrops.cs`69f7b112b0c950af71a4c917d670e82b950c1d8f L24–34 Required同item需求累计、Held所有相同模板未锁背包行累计、Remaining为每目标缺失bit（不是材料数量）。原 `CharStore.cs`471481eea6dc07d0ae2ad1fc5a8af8666cb53971 L1847–50 production material类别121–176；已知罗杰材料Rust cap i32::MAX，固定普通背包合法槽121–152。使用当前真实 `NativeBagState::restore` 检查合成观测的合法物理栈，再用已有纯 `native_collection_quests::collection_remaining`。单栈、分栈、换序、部分锁、无关材料、少1、跨错栏/重复槽均有否定/正例；不执行真实C19或保存。

原C#普通主包C19 `GameServer.cs`6b604b0d86baf13cfe3c87acf36f9ae4d06bd096 L1376–1384 在成功N13后仅零请求数量且正向合并的变化调用 `RefreshPlainMaterialMoveQuestsAsync`；显式正数量拆分并不进入该刷新条件。真实原版客户端显示问题的确切item/slot、C19请求与刷新轨迹未证，不能把这个纯逻辑回归称为客户端已修。锁栈与原掉落cap不同：cap仍包含锁栈，任务收集手持可用量排除锁栈，当前测试不改掉落或网络。
