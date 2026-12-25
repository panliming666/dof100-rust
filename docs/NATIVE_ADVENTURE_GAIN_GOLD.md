# 原版冒险团获得金币挑战（纯候选）

实际 C# `AdventureChallenges.Pvf.cs` f78e8c2eacd7e884808f3bdbf6a767449da03c70 L92–94：58/59/60 同类别3005，gain gold独立累计上限100万/300万/500万，Requires=[]，60情绪奖励本次不发。原 `AdventureChallenges.cs` 118321e3da55402c7cbf10a419cae9db6460ea29 L25–66 基础字段 Counts/Finished/Claimed/Distinct/DailyDay/DailyStreak，加上原 partial `AdventureChallenges.Gathering.cs` 1c46884637b6b27c4cef5e16315ca429db0a94ac 的 GatheringTeams/GatheringWeek/GatheringStreak（全部语义原样观察），已Finished不再增加，未完成正金额有上限，达标真实UTC秒记录Finished；不改Claimed。本候选保留所有原其他字段/其他任务原值，不实现登录或其它挑战。坏目标计数拒绝，不推测修复旧存档。

`CharStore.ChallengeEvents.cs` c42ca9aac98eda36959d472df3f41f56c43da3d8 L98–125 `CommitDungeonGold` 正金币给三条逐一Add，账本与角色同 `CommitTeamAndCharacter`，金币不为正且没有歌曲不计；`DungeonRewards.cs` 2b0835a23a24d98125c6ce0df2354534e54bca5d L49–120 原实际地面/卡片receipt、背包/金币、消耗待领数据与账户一起保存；`GameServer.StoryCards.cs` f6f25f6d8531043d5238991c0c240b94e4ba2476 L16–32 普通冻结牌gold许可170..23000。C34普通任务奖励（如4873的101）走不同原事务，不是该金币事实。

实际 C# 两次独立隔离158 PASS，C42卡片角色金币分别1132（run51739917156）和893（run51766762222），证明观察到的金币随机、不可固定；另实际隔离 run51772274579/job160052237480 158 PASS 首次输出完整 normalized ChallengeState：before C46 world55/after C46 world56/replay56 均仅54/55/56与61..65各1，其余字段空或0；after C42 world57 真实卡片1038金币写58/59/60各1038；after C34 3145 world58/4873 world61 其三条及其余字段完全不变，虽4873角色钱包变1139。其他 normalized account field 在这6个观测间不变。此为原服务端 normalized 观察，不是原始SQL记录，也不是固定卡片报酬。本测试用独立完整账本观察及这三次观察的金额做纯计算，不模拟实际在线账号或真实掉落/派奖。原首次Town `NoteAdventureLogin` 已有可能建立或改变账号挑战，因此不把未知或缺失账本默认空；只能观察真正同一账户完整字段。

Rust 当前真实 schema17（既有独立04d7096实测）没有challenge字段。这一观察模型只给未来真实唯一账号authority提供纯计划：完整realm/account/revision+当前角色scope、待实际验证且尚未消费的原receipt；不创建新账号、第二账本、实际保存或发送，不予授权，不证明C42已经提交。若达标需未来真实server时间；未达标不合成时间。任一失败丢弃完整候选，绝不从旧scope推断当前状态；重放必须由未来实际 same account+role+receipt CAS确认，纯函数本身不消费receipt。不修改其他存储或任何真实账号。

专项 `cargo test -p dof100-domain --test native_adventure_gain_gold --locked`
