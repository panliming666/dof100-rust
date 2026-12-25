# 原版3622普通C34共享材料交付候选（同等级/无经验药与契约）

只读原子候选，不是实际角色、真实C34事务、领奖回执或共享材料扣减。依赖原 NPC 材料观察模块、共享账户唯一权威和已核原版累积EXP规划。

## 真实源

100CN C# dev30f2da79add3efad9f385814be0827d74a3b972e 同版 source：

- `npc-quests.json` 085ac5054c805870a726797ef4aae2e9bf46ce2c 3622 [seek n meet npc] 3037×500, NPC126；`quest-catalog.json` f83c616e58d5e4420dc99a570ab70f9826e0999b all/epic/min75/prev3621，唯一直接后继3623同阶段min75/prev3622。它不是3763的自动 event 子步骤。
- `GameServer.NpcQuests.cs` 71ff64092a4747ad648d28fdb37937bdaf408019：真实新 C33 对话需要 Town11/0 + Lv75 + completed3616；C34 handIn:true 已保存对话后允许当前合法 Town，不能再次要求目标NPC126位置/新接取条件；真实 `GameServer.QuestRewards.cs` 1da3cff4755d1e1ee5e2d3bffed0614d966e4b7d 的 FinishRegularQuestAsync 独立当前角色与 C34 事务。
- `quest-rewards.json.gz` 4dedd8123891b01720a86eb464bfce81cffe6690 已实际解压 CRC8a7e27a9，decoded462645B：3622 Lv75 Exp505958 Diff30 Epic1 Ign0 Gold0 Fix[] Sel[]；GoldTable[75]=6048。原 `QuestRewards.cs` e184ba1d6ecb331aea3b97c583264d05bb008d99 在 level<100 且 epic Lv>10 时EXP×4，即2,023,832；Gold0取表值不是零。无原奖励物品。
- `CharStore.GrowthContract.cs` 6da7117df0348edb925c564eb4a0b2a4523332fd + `CharStore.AdventureShop.cs` 01c3497df5344d46104de007af08e0f8394cd6a3：实际 quest药/成长契约可能修改原EXP；本闭域必须由真实 owner 确认同源当前时刻两者 inactive，未知/激活不自行计算。原 `QuestCatalog.cs` 74291da6512baf9be7bfac9447f6a397a1b5280f NextStoryLevel 的唯一3623 min75不会使已有Lv>=75角色再提高等级下限。复用原 `native_level_progression` 9fdb5b8fe3bf2f58564497f2eafa0c77ff7fa1be，若经验会跨等级、Lv100账户冒险路径或其他上下文，明确 defer，不能无原技能/属性/账户经验规则保存。
- `CharStore.QuestCompletion.cs` b812c74f1558baefaf9cdee1e6679e78368ac9a0：读取 actual accepted/notcompleted/remaining0等原闸，材料金币奖励与完成同一原事务，C34 CommitWithPassFact type13/count1 也必须由实际账户 owner 依法验证同一交易；这里仅返回待真实 fact 元数据，不执行它。

## 范围

需要实际已选当前角色的完整 raw ledger、独立 NPC met、Town、原 C34 qualification、同一 realm/owner/role/selection generation/role revision/account pool revision、canonical fixed materials 无冲突/锁。使用唯一共享3037，500不足或未对话不产生候选；同账号B补料不会让B继承A对话，A旧pool revision拒绝。真实源正常 同等级75..99 且药/契约都已证未激活，才给纯 before/after pool +500成本扣减候选/角色金币+6048/同level EXP+2023832、已接移出3622/完成append并清原 ready、原下一子步骤helper；不自动接取3623，不扣另角色、不生成其他奖励。已完成观测只表示无需新候选，不是重复C34成功ACK。实际 owner 必须在同一个 role+pool+world CAS 处理完整原进度、pass facts 等所有原副作用再发真实回执；未接。现无合法真实高等级角色 oracle，测试以抽象已知metadata/经验对为输入，绝不伪造真实角色。

测试：`cargo test -p dof100-domain --test native_shared_handin3622 --locked`，等待实际 CI。
