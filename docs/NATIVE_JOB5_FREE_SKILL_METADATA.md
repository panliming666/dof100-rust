# 原版 job5 分支1两个零SP可达等级技能元数据

原 `all-job-skills.json` 88fc139f4 职业5 skill55/100：Growth[0,1,0,0,0,0]、Max[1]、Required[1]、被动、无前置、无TP。55原Cost[0]、Interval空（原 Get 取0）；100原Cost[0,15]、Interval2。原 `SkillCatalog.cs` 7c0fa249 的自然等级计算仅在该分支达到rank1（各合法等级都是1），因此可达rank1的原SP是0，但原牌价向量后一个15保留，不将未允许的更高rank误称免费。原 `initial-job-skills.json` ed772037 job5 branch1含[55,1,1]和[100,1,1]，其他合法分支无此初始floor。原 awakening profiles2a27044d/caps7e7fcd95 无此职业这两项的额外觉醒floor/cap。 `CharacterStats.Pvf.cs` d7c77aef 与 `CharacterStats.cs` 35076e88 和 `CharStore.Branch.cs` 1ee7c34b 只认可job5的0..4五个分支，即使 initial 表残留第5分支也不开放。

只保存原成本数组及静态自然cap/floor，未觉醒合法career范围，不计算实际报价，不判断学习或角色、SP/TP、合同、技能状态，不修改技能、授予、奖励、真实账号或客户端。不是第三方63项完整清单。

测试 `cargo test -p dof100-domain --test native_job5_free_skill_metadata --locked` 两例：原成本向量、全部合法分支×自然级别1..100、未知和额外分支拒绝。
