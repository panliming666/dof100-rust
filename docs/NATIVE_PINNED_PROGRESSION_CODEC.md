# NPL2 固定原版名称角色当前状态（封闭阶段）

独立版本 NPL2，旧 NPB1 出生和 NPL1 live codec 完全不改。支持原已核固定 profile（.NET10.0.16 Linux ICU78.2）下实际出生的 Lv1/XP0 或普通教程完成后唯一固定 Lv2/XP1000，原 live starter六件位置转移、教程flag、原始任务空列表和完整初始技能ledger。Lv1 live skill None 明确；Lv2 必须 Some complete original skill179 state rev0、paidSP0、可用自然SP30、全原始skill rows/slots，与同 birth profile/actual role scope exact；训练或退款后的 skill rev>0 即使 rank 回原也拒绝。不支持通用经验/技能、未知属性/任务、GM、旧schema7自动切换。

## 规范字节

Little-endian NPL2: magic4, version u16=2, generation u64, **完整实际角色** revision u64, level u8, total XP u64, skill present u8, skill revision u64, paid SP u16, natural SP u16, projection len u32, projection bytes, CRC32. 固定两组 progression/skill flags (1,0,0,0,0,0) / (2,1000,1,0,0,30)。最大长度旧NPL1上限+64 bytes；不接受 trailing/unbounded/unknown revision/field。外部期望完整身份、raw GB18030/profile/generation/revision必须匹配。

内含严格 NPL1 **内部位置/教程投影**，不是当前真实角色、旧格式保存、独立权威或可写 schema7。其 revision=fullRoleRev−bool(fixedLv2)。现 NPL1 decoder 原样验证历史 NPB1、原六件装备、原 scope/asset reachability、projected rev=asset rev+bool(tutorial)，NPL2 另验 Lv2 必须 tutorial true 并恢复 exact complete canonical Some skill state；于是完整 role rev=asset rev+tutorial+fixedLv2，不允许任意revision空洞。新 writer只为实际角色生成内投影字节，委托旧 decoder 校验并与完整 actual role 的 live starter/skills/progression比较；绝不伪造 NPL1 真实角色或修改旧 decoder。原NPL1 encode仍拒实际已Lv2角色；NPL2 decode/validate输出内部表示，不是导入、角色或SQL回执。

## 纯策略 API

`NativePinnedProgressionCodec` 支持已封闭 birth proposal 的 prepare（分别返回 immutable NPB1 birth_bytes 和 NPL2 live_bytes），实际 Memory state encode、严格 decode、纯 existing startup position move/tutor proposal 及 revalidate。借用 NPL1 原 starter/tutorial planner 验证 projected scope，完整外部 selection 使用真实角色 revision。固定 Lv2 proposal 必须当前验证 payload 精确等于先前 typed tutorial proposal.after、同真实 settled NativeTutorialRun/Origin/Candidate 验证、实际 Lv1XP0且已标完成、完整 current/revision；使用固定1000及自然SP30，无 caller amount。不提供实际 commit 或 restore；后续 SQL 必须另行保证同仓储/同session token、实际已提交 tutorial receipt、实际当前角色/世界守卫及事务锁（不能拿纯 proposal 当实际回执）。不接 wire、真实用户或真实余额。

专项实际 Memory 角色 CJK、非BMP、job9/10 branch0出生→普通教程→fixedLv2→初始装备move与同纯 proposal canonical bytes一致；旧 NPL1 仍拒实际升级，旧 NPB1保持出生；实际 skill179学/退后不支持。错误/变更 proof、当前revision/identity/profile/CRC/重算CRC的恶意结构、非法skills/XP或rev、Lv2无教程、尾部/长度/version/replay等严格拒。所有原 old codec/tests unchanged。
