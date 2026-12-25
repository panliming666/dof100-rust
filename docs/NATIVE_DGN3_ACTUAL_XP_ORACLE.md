# 九号职业三号副本原版经验真实观察回归

C# 源码测试固定 [8935358fba338e12dd0054a9570432cea14a8132](https://github.com/panliming666/dof100/commit/8935358fba338e12dd0054a9570432cea14a8132)（`tests/NativeJob9EarlyStoryOracle/Program.cs`）；真实隔离 MySQL 运行 [51739917156/job159948199035](https://github.com/panliming666/dof100/actions/runs/51739917156/job/159948199035) **158/158 PASS**。通过实际 server dispatch、合成客户端传入的地图/战斗事件、真实数据库读回验证；不是图形客户端实际游玩或完整作弊防护测试。

准备后原角色 tutorial XP1248/Lv2、疲劳156，C16 原入口消耗1，实际 28 次唯一敌人击杀的 OBS 均保持155。第一次4个原怪各实际+208（Lv2→3），之后真正的Lv3怪各+186，唯一 Lv5 actor427 从5986到6232（+246），最终 boss429从6418到6604（+186），终局 N31一次，原任务 ready 已持久化，未提前 hand-in。测试逐行固化全部28 OBS（map/actor/before+after level/EXP），对照原生候选公式。

真实各层独立观察：

| 事件 | 实际角色 EXP 变化 | 观察边界 |
|---|---|---|
| C39全28敌末次 | 1248 → 6604 | 当前实际等级逐次使用；最后才原 N31/ready。 |
| C46普通story clear | 6604 → 7972 (+1368) | Lv5不变，gold0、bag空、completed空、accepted3145、疲劳155，raw pending_story_cards/story_clear_entry 已保存；重复 C46 无第二次写入。 |
| 后续卡牌实际领取 | 7972不变 | 此次随机 item35903/gold1132，仅本次实际样本，不能写固定掉落。 |
| C34原3145 hand-in | 7972 → 9640 (+1668) | Lv5→6，七条原任务奖励入包，completed=[3145]，金币不变。 |
| C34原4873手动对话后hand-in | 9640 → 10258 (+618) | Lv6不变，金币+101，物品不变，前置真实完成；错误地点或未对话不得领取。 |

此 run 的 actual output **没有单独打印** Adventure.Level、PC reward-grade/blackDiamond、Opal/growth contract、clear elixir/Assault/Joann 每一项实际 modifier flag。因此回归显式使用源假设：击杀无 Opal/成长契约；通关 Adventure Lv1、reward-grade true、BlackDiamond false、其他 modifier false。现有原公式在这些明确假设下与实际每次经验完全相符（clear basis1140×120%=1368）；不能把经验相符当成独立读取了这些 flags。先前另一轮 C4 oracle 已实际验证 Legacy PC2/no diamond，不足以证明本次所有实时设置。实际角色事务仍须独立取得同次已验证 modifier 证据，未知拒绝。

原 C46 执行 actual story clear commit（`GameServer.StorySettlement.cs` e6d43ae；`GameServer.cs` 6b604b0 L5868–87、5968–95）：以同一入场/run当前角色和末图原结算事实、唯一 `story_clear_entry`、pending card 与实际事务为前提；已走 storyClear 则不会再走通用第二笔 AddExp。C34 原任务完成在另一事务（`CharStore.QuestCompletion.cs` b812c74 L129–230、290–327）处理任务、支出、奖励、经验/成长、补级及其它副作用。此次实际安全路径 C46→C42/领取→C34；原非NPC3145 通用 C34 源并没有另行通用 Town gate，因此不声称所有原版路径都必须按此顺序。未来闭域必须由独立的真实完整事件/角色/状态证明，不接受 C39/C46/C34 原始客户端字节作为授权。

本提交只新增测试与说明，原 source 候选函数、等级阶段、角色存档、资产、数据库、NPT1/Stage12 均不改。
