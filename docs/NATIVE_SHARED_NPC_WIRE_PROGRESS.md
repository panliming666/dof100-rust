# 原版共享材料 NPC 任务 C33/N561 进度 wire 交叉证据

C# dev89c2ae9 真实源码 npc-quests.json blob085ac5054c805870a726797ef4aae2e9bf46ce2c：3622需3037×500、NPC126；3763需3033–3036各200、NPC79。原 NpcQuests.cs dbb813e8766a0d71b7e3ac47e3475039a910821e Remaining：缺少数量加总最多511；有物品要求且未实际见面时另OR bit9 (512)，不是第二个数量字段。纯会面无物品要求则用bit0，本次不扩充。分支身份/路线及实际材料持有由原领域处理，wire不推导状态。

原 GameServer.NpcQuests.cs 71ff64092a4747ad648d28fdb37937bdaf408019 HandleQuestNpcAsync：实际当前角色合法会面保存后 C33 success [1,id u16,remaining u32]，仍可有缺料，FinishStoryEventAsync 后才发送当前实际有效 N561；原 Packets.cs 95d9ca89 L11131 N561 排序后 u32 count + 每条id u16/progress u32。见面前空料3622=N561 1012、3763=1023；见面后缺料500/511，满足物品但未见面仍512，两者满足才0且不等于C34交付。原3763可能在事件成功保存后移出有效列表，不发送旧的ready行；0只在此row仍真实有效时可投影。

Rust现 QuestTrigger33Reply 与 ActiveQuest561 已保留原始u32完整位，无需新增协议。本文件只证明上述有限源码推导golden字节，非实际 C# handler抓包、真实同时接取列表或真实库存；不改原领域、授权、付款、任务完成、奖励或发送。真实共享材料费用/会面/任务状态由独立实际领域与存储事务处理。
