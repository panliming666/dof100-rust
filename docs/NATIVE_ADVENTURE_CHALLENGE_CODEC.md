# NAC1 唯一账号挑战字段规范编码（纯候选）

当前真实 v17 fixture7af7116e 的唯一 realm+owner 账号字段尚无冒险团 ChallengeState。原 C# `AdventureChallenges.cs` 118321e3da55402c7cbf10a419cae9db6460ea29 及 partial `AdventureChallenges.Gathering.cs` 1c46884637b6b27c4cef5e16315ca429db0a94ac 定义9字段：Counts/Finished/Claimed/Distinct/DailyDay/DailyStreak/GatheringTeams/GatheringWeek/GatheringStreak。复用已验 `native_adventure_gain_gold::ObservedChallengeLedger`，所有观察字段原样保留（包括其他未知任务ID值、时间与非金币记录），不实现其行为、旧状态迁移或缺字段恢复。

NAC1 是未来在**同一真实账号权威内部**使用的 Rust 自有字段格式，不是原C# JSON、真实SQL记录或客户端协议。固定LE header42B: magic4/version u16/generation u64/realm u64/owner u64/challenge field revision u64/body len u32。body固定九字段源顺序：两个map、set、nested map、两个i32、nested map、两个i32；各map/set以u32计数，signed i32键、成员、值按规范键顺序（值原样），无省略/默认。末尾CRC32复用已有birth codec（仅错误检测，不认证）；严格验证长度、版本、预期scope/generation、重复/乱序、CRC、完整body、逐字段reencode一致。最大64KiB（含header/CRC）、单map/set最多4096行；checked cursor/长度且编码过程逐步限界。这是本实现资源边界，不是原版玩法上限。超过范围拒绝整字段，不截断/默认为空。

`encode_observed`只接收真实同scope完整观察Some(ledger)，明确已观察空字段可编码但无创建/加载新账号或C#导入接口；`decode`只返回structurally validated observation，不代表数据库已存或权限；`prepare_gain_gold`将已验金币纯候选与完整before scope+逐字段相等校验，变化时 checked next revision + canonical successor bytes，不变无新版本。准备结果仍未提交、不消费receipt、不保存、未授奖。真实账号+角色+receipt未来必须由唯一实际writer同一事务验证CAS，此次不加数据库表、账号存储、网络或权限。

实际隔离原 C# run51772274579/job160052237480 158PASS normalized ledger before/after C46及replay仅54/55/56、61..65各1，九字段均出现；C42当次随机牌1038金币后58/59/60各1038，其余字段不变；C34两次不改变账本。Rust测试只做来源观测的规范字段编码、纯候选前后检查，不构造实际账户，不从随机金额推导固定报酬。

专项：`cargo test -p dof100-storage --test native_adventure_challenge_codec --locked`
