# 原版 job6 分支2四个零 SP 技能元数据

源 `all-job-skills.json` 88fc139f4 job6 的261/262/263/273四项：Growth[0,0,1,0,0,0]、Max[1]、Cost[0]、Tp[]；261 Required15、Interval空（原 Get 为0）、被动、Prereq[]；262/263/273 Required35、Interval2、主动、Prereq[37,1]。源 `initial-job-skills.json` ed772037 job6 branch2 只提前授261 rank1 at Lv1，另外三项无初始授予。原 `CharStore.Branch.cs` 1ee7c34b 及 `SkillCatalog.cs` 7c0fa249 分别计算 initial floor 与自然level cap：261 在Lv1已有floor1但自然cap0，Lv15自然cap才1；不能混同或自动降级授予rank。觉醒 profiles 2a27044d 与 caps7e7fcd95 无职业6这四项额外条目。本模块仅未觉醒0..4合法职业分支的静态记录，只有2的源 Growth=1，保留原 prerequisite 描述但不判断角色是否满足。

不检查当前角色、SP/TP余额、成长合同、技能状态或授权，不执行学习、退款、状态修改、奖励、客户端或网络，不是第三方63项完整清单。

测试 `cargo test -p dof100-domain --test native_job6_free_skill_metadata --locked`：原floor/cap分离，各1..100等级、合法分支和未知输入、完整raw prerequisite。仅源数据纯回归。
