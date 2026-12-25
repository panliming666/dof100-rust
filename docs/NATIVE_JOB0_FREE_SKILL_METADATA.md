# 原版 job0 多分支五个零SP技能静态元数据

`all-job-skills.json` 88fc139f4 职业0 10/37/56/94/248：全部为被动、Max1、Cost[0]、Prereq[]、Tp[]。10/56/248 Growth[0,0,0,1,0,1]，Required15/1/15，Interval3/空/1；37/94 Growth[0,1,0,0,0,1]，Required1，Interval空。原 `CharStore.Branch.cs` 1ee7c34b 及 `SkillCatalog.cs` 7c0fa249 取各分支 Growth 后按自然等级处理。全五项只在达到阈值的非零分支有cap1。

原 `CharacterStats.Pvf.cs` d7c77aef 职业0实际认可全部0..5六个分支。与原job4残留非法branch5不同，job0 branch5是真实合法分支：这五项有Growth1，但原 `initial-job-skills.json` ed772037 和 SkillCatalog.cs job0七个基础种子并未给branch5这五项初始floor。原初始只有branch1 37/94、branch3 56（全部[ID,1,1]）。原 awakening profiles2a27044d/caps7e7fcd95 无职业0此五个ID额外floor/cap。原 floor 不由自然cap推断。

只读源元数据及未觉醒合法career范围。不计算实际学习决定、合同、SP/TP余额、实际扣费或技能状态，不执行任何角色操作、持久化、奖励、客户端或网络，不证明第三方63项清单。

测试 `cargo test -p dof100-domain --test native_job0_free_skill_metadata --locked`：完整五项元数据、六个合法分支×自然1..100级、初始floor与cap区别、合法第六分支及其他未知输入。
