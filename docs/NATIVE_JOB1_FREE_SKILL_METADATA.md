# 原版 job1 分支3三个零SP技能静态元数据

原 `all-job-skills.json` 88fc139f4 职业1技能32/33/73：Growth[0,0,0,1,0,0]、Max[1]、Cost[0]、Interval[]、Prereq[]、Tp[]、被动。32 原 Required[] 空字段，33/73 原 Required[1]；`CharStore.Branch.cs` 1ee7c34b 源 Get 以 Required.FirstOrDefault(1) 得有效level1，不能把空字段改写成原始显式1，也不能误为有效0。 `SkillCatalog.cs` 7c0fa249 的自然等级上限在1..100仅branch3为1，其他合法分支0。原 `initial-job-skills.json` ed772037 仅branch3三项都[ID,1,1]，其他合法分支无初始floor；原觉醒 profiles2a27044d/caps7e7fcd95 无职业1此三项额外floor/cap。 `CharacterStats.Pvf.cs` d7c77aef 的原合法职业1分支为0..4。

只描述原静态raw和有效Level阈值，绝不进行技能学习、角色授权、状态修改、实际扣费或授予，不检查成长合同，不操作真实账号/客户端/网络/DB。不是第三方63项完整清单。

测试 `cargo test -p dof100-domain --test native_job1_free_skill_metadata --locked` 两例：原Required空与显式值区分、全合法分支×自然1..100、错误职业/未知技能/非法或觉醒分支拒绝。
