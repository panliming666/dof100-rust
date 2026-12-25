# 原版3622/3763共享材料 NPC 对话前置观察

独立只读闭域。不是通用新NPC任务模块，不接真实角色、C33帧/N561、任务完成、奖励或扣料。原 C# 固定来源 dev30f2da79add3efad9f385814be0827d74a3b972e，Rust base cad7f443998c6e3da5709b62d8c9657a26c20621 已有共享唯一池及 ordered child helper。

- `quest-catalog.json` f83c616e58d5e4420dc99a570ab70f9826e0999b：3622 min75 all epic prev3621；3729 min81 all epic prev3710，3762/3763 min81 all sub。 `npc-quests.json` 085ac5054c805870a726797ef4aae2e9bf46ce2c：[seek n meet npc] 3622 Data[3037,500,126]；3763 Data[3033,200,3034,200,3035,200,3036,200,79]。
- `GameServer.NpcQuests.cs` 71ff64092a4747ad648d28fdb37937bdaf408019：3622 NPC126 的真实 C33 location Town11/0，Lv>=75且已完成3616。3763 NPC79 Town14/0。原接取前置与原已有 active 任务进度检查是两回事，不通过本模块伪造或改变；已有3763仍需实际当前 accepted parent3729、先子3762已完成、父及子未完成。复用 `native_quest_steps::child_eligibility`。
- `NpcQuests.cs` dbb813e8766a0d71b7e3ac47e3475039a910821e：实际 MeetQuestNpc 验证原 current character eligibility、有效 active/step、未完成等；对话可先记 ready 即使材料缺，重复已 ready 返回原 row。Remaining 对这些 [seek n meet npc] 是缺料数量**求和，封顶511**，未保存对话另 OR 512；与收集任务 pair-mask 不同。本模块只读取可信已保存 met；MayRecordMeeting 不创建 met，不返回假 post-write progress。
- `LevelStory.Pvf.cs` 87065e5867906eb12d6e4a7b93bafabe7e0fb6f0 明确3763 EventStep 无交付NPC；`LevelStory.cs` e05bf6fe8353b5cdad77d71b0a6fd3fe970a42a1 C33实际 ready且材料充足后原 FinishStoryEventAsync 检查 active parent+child 并实际提交，回城续交另有当前原前置检查。这里仅给 persisted objective_ready 和原完成路径 enum；没有自动完成、C34替代、重复奖励或实际能力。
- C33 原 GameServer.cs632e62c48e27666dd98dda260954061579959c91 6/7B prefix33,0; NPC handler实际末字节0；目标NPC由原任务和场景推得，不是新的客户端字段，无自创距离规则。
- 唯一材料值只取 `SharedMaterialBalances`；原锁已知才可读，锁定视为不足，不合计角色镜像，不授权任何写。真实共享模式中异常固定槽 metadata 须拒绝参与实际消费，原材料账户权威和角色/版本/选择 scope 必须由真实持久化 owner 验明。实际 C34/event commit 必须原资格+库存/奖励/角色+pool CAS完整原子，未在此实现。高等级测试只是抽象 source metadata 观察，不伪造真正玩家或已验证原对话。
- 测试命令 `cargo test -p dof100-domain --test native_shared_npc_materials --locked`，提交时等待实际 CI。
