# NAA1：原版冒险团完整普通账号观察字段

本编码只接受完整、已由原来源归一化的普通账号42字段（AdventureAccount）。它不是 C# 原始数据库 JSON 的解码器、账号初始化或存档迁移器。既有账号没有此完整观测时拒绝；无法表示的非空集合也拒绝，不能清空。原始42字段之外没有新账户权威。既不复制角色 roster，也不保存第二份账号余额。NAC1 作为嵌套唯一挑战字段，必须与 NAA1 共用账号 scope、revision、rules generation。

原源：CharStore.Adventure.cs 0401b34151fa296c4ea684fe28107cf349c3e588，12–27行完整字段，73–99行归一化/投影，181–188普通任务角色保存。AdventureRules.cs a77864b8ce95659759b058b833e16c32ec586e88。CharStore.ChallengeEvents.cs c42ca9aac98eda36959d472df3f41f56c43da3d8 98–125行原角色金币与挑战变更事务。已合 native_adventure_progress 和 NAC1 复用对应精确字段及算法。

字段：9个投影输入字段（包含完整30材料标量）、NAC1完整9挑战字段；10个原已观测 explicit Null 集合/对象值（Display/Purchases/MasteryByCharacter/WeeklyDungeons/PalacePurchases/Expedition/Emotes/FestivalRaidWins/RecommendedWins/EpicPieces），16个原i32标量，原 JourneyDismantled i64，Record五个i32，AradState/EliteState/SongWeek/HopeAlbumWeek四原字符串。字符串有界 UTF8 原样保留，不解析、不执行其中其他系统状态或历史登录行为。固定字段顺序与长度、每字符串及 nested NAC1 64KiB、全编码128KiB、CRC32、canonical reencode；CRC不是权限或真实来源证明。未发现完整原字段、未知/不支持集合、scope不一致或未归一化拒绝。

实际隔离 C# run51776314820/job160065171839 158项已通过。普通已观测8个归一化账号快照：C46 world54→55，42字段不变；重放55不变；C42 world56、随机免费牌金币975，只有ChallengeState变化，58/59/60各975；C34 3145 world57、4873 world60，其余41字段都未变化，即使普通任务金币增加101。旧独立实际翻牌样本893/1038/1132证明不是固定结果。测试将该普通前置归一化观测作为明确 fixture，身份scope示例是独立合成标识，不构成真实账号、原raw SQL或持久化回归。

仅准备 ordinary C42 已证同entry原金币候选的挑战变更，需完整旧账本、同actor/entry、已观测receipt未消费、独立已证普通其他effect未激活，复用原NAC1规划并生成未提交新NAA1 bytes，其他41字段原值保留。挑战无变化时版本也不变。C46/C34不能凭角色XP变化增加此账户字段版本；应从完整同账号角色列表直接计算进度。真实未来writer必须在唯一 realm→account→role 锁/版本事务下，重新检查全部旧bytes、原已付入口与唯一未消费receipt、角色钱包和背包，再原子写入真实账号字段。此codec不持久化、不领取、不发奖、不发送任何帧。
