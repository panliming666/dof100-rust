# 原版 4873 初期对话任务的只读资格合同

源：C# 100CN dev `30f2da79add3efad9f385814be0827d74a3b972e`，FreshRoot 同版。没有改写或推测旧版历史规则。

- `quest-catalog.json` f83c616e58d5e4420dc99a570ab70f9826e0999b：4873 min1/max10000, 职业all, Epic, Previous=[3145], no exclusions, Grow/Stage=-1, Chain=0, no targets/non-targets；`past-quests.json` 622432cf0a97ad399bd2f1d886b05739189b0034 同样标明 Lv1/all、parent0、Required=[[3145]]、无冲突、无职业限定。
- `npc-quests.json` 085ac5054c805870a726797ef4aae2e9bf46ce2c：原 [meet npc]，来源 NPC1247，目标 Data=[1]，没有材料对。
- `QuestCatalog.cs` 74291da6512baf9be7bfac9447f6a397a1b5280f：新 offer 要求 3145；3156 完成则隐藏 4873/4875。源码明确只限制新 offer，不能撤销已接或已就绪旧任务。`PastQuests.cs` e6a58ee958365b3d3f3c792035945f1fe0490893 为另一路原资格/旧任务逻辑，不用来伪造任务。
- `GameServer.NpcQuests.cs` 71ff64092a4747ad648d28fdb37937bdaf408019：现行 C33 native selected/current player、Town 38/0、末尾 0 才进入 MeetQuestNpc；实际 C33 并未传目标NPC ID。这里的目标 NPC1 是源目录的一致性观察，不是新客户端字段或自创距离限制。
- `NpcQuests.cs` dbb813e8766a0d71b7e3ac47e3475039a910821e：MeetQuestNpc 必须已接、未完成、当前原职业与 step/faction资格；原 ready 重放返回同一 row；新 ready 原源写 npc_quest_ready。这个路径不再次套用新 offer 的 previous/hidden 判断。真实原生接受必须由未来同角色事务证明，不能由本模块创建。
- 只读类型绑定角色/owner/revision；ordinary_eligible 和 selected 等只能由未来真实 owner 提供，不能取自客户端。EligibleNew/MayRecordReady 只是纯资格结论，非接受、真实 NPC 事件、提交/回执或奖励；AlreadyReady 不要求再写。未实现完成奖励、XP、角色 ledger、SQL、ACK、Stage12 或真实 host。源目录合同不等于已实际完成 C# job9 Lv2 接续流程；当前真实 oracle 另行执行。
- 测试：`cargo test -p dof100-domain --test native_early_quest4873 --locked`；提交时等待真实 CI。
