# 原版3145终局、结算与任务交付的独立前置合同

源：C# 100CN dev30f2da79add3efad9f385814be0827d74a3b972e，已实际验证的指定 job9 真实教程后同角色原版流程，隔离 MySQL/server in-process，不代表发行客户端实机。

- 真实 C# oracle run51739917156/job159948199035：158/158。普通目标 76126 终敌后 XP6604/Lv5/fatigue155，N31仅1，SettlementStarted=true，Published=false，教程 Op31Sent=false，3145 rawReady=true/Remaining=0。C46 XP7972（+1368）但原已接3145/背包不变，重放0；C42随机翻牌实际见 gold1132/item35903 slot9，不视为固定奖励；C34独立3145 +1668 XP / 7 items，completed=[3145] accepted=[]，重放0。4873对话在正确38/0后才ready、交付 +618/+101。此处仅证明独立边界，绝不把这些观察的数值作为通用固定奖池。
- `GameServer.SirocoQuestChain.cs` 5adc907314eac9d05567153d87181796042cbcda 的 RecordStoryRoomAsync：当前选择/副本一致、未开始结算、原目标图清怪、已接任务3145，调用实际 SetWisdomReady，成功再N561。不自动完成任务。
- `GameServer.cs` 632e62c48e27666dd98dda260954061579959c91 普通 C39 clear 路径：原 EndRoom、QuestObjects.AllowsClear、StoryFullClear.CanSettle、当前房清怪，设置 SettlementStarted 与N31。普通3145无额外全副本清怪规则，也不要求已保存 readiness 的标志才开 N31；未知保存结果必须由原事务权威解决，不在本模块推断或恢复。
- `GameServer.StoryScene.cs` f06883b3ec396a762224758dc9e0e2e5c4f84650 的 EndConfirmed 原实际非场景清图检查。 `GameServer.StorySettlement.cs` e6d43ae1b26e020cb5b0e312c74bdda2bc0ca4b4 的 CommitStoryClear：当前实际角色、Dungeon、ordinary、started&&!published、真正入场时标、同一剧情 layout.End、EndConfirmed；对应 source story_clear_entry=entered.UtcTicks 的独立 clear receipt；真实事务包含经验/物品/卡牌/进度，成功才 published，无独立ACK46。纯候选只读同 entry receipt，既有不能重复。
- `CharStore.QuestCompletion.cs` b812c74f1558baefaf9cdee1e6679e78368ac9a0 的 QuestRemaining 对3145使用 WisdomReady；普通C34 requires active/not completed/original eligibility/remaining0/材料容量及选择等真实原条件，独立于C46。 `GameServer.QuestRewards.cs` 1da3cff4755d1e1ee5e2d3bffed0614d966e4b7d 的 FinishRegularQuestAsync 仅当前角色与实际成功事务；之后才能通知。
- Rust依赖已有 3145 group room observer 的当前 loaded target + enemy-set observed，并且要求 actual owner 独立提供真实 end/admission/live role/ledger/receipt，不能将数据目录或合成观察提升为权威。候选不写状态、不生成ACK、XP、金钱、物品、卡牌或任务提交，也不解锁阶段。C34允许退出后同 role/version 的真实 ready 记录，不强依赖当前 run/C46。
- 测试命令 `cargo test -p dof100-domain --test native_early_story3145_terminal --locked`，仅纯前置条件/先后/重放/错误 scope 检验，CI实际执行由集成协调。
