# 原版 job4 分支3六个零SP技能静态元数据

原 `all-job-skills.json` 88fc139f4 职业4 skills67/68/92/96/136/257：全部 Max1、Cost[0]、Interval空（原 Get 取0）、Prereq[]、Tp[]。67/68/92/96是被动 Growth[0,0,0,1,0,1]，67 Required15，其余三项 Required1；136/257是主动 Growth[0,0,0,1,0,0] Required30。原 `initial-job-skills.json` ed772037 的分支3与残留分支5数据中四个被动均[ID,1,1]，后两项没有初始授予。原 `CharacterStats.Pvf.cs` d7c77aef career job4只有五个分支0..4；`CharacterStats.cs` 35076e88 的 HasBranch 与 `CharStore.Branch.cs` 1ee7c34b 先决认定不允许分支5，即使原数字表存在非零 Growth 与初始条目。保留原六字段但不开放残留职业。原觉醒 profiles 2a27044d/caps7e7fcd95 无职业4这六项额外条目。

按照 `SkillCatalog.cs` 7c0fa249 自然等级cap，合法branch3达到各自门槛为1，其余0；原67 Lv1初始floor1并非自然cap1。仅描述未觉醒合法分支原数据，不检查学技能许可、初始发放、现有等级、技能状态、成长合同、实际SP/TP或费用，不执行任何游戏事务或客户端，不证明第三方63项清单。

测试 `cargo test -p dof100-domain --test native_job4_free_skill_metadata --locked`：六项完整数字、自然等级1..100×合法分支、非零非法分支拒绝。
