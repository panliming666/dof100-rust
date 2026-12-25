# 原版 job8 第六分支四个零SP技能静态元数据

原 `all-job-skills.json` 88fc139f4 job8 88/89/91/132四项 Growth[0,0,0,0,0,1]、Max[1]、Cost[0]、Required[1]、Prereq[]、Tp[]；Interval分别空/3/1/空（`CharStore.Branch.cs` 1ee7c34b 原 Get 空取0），89唯一主动，其他三项被动。原 `initial-job-skills.json` ed772037 仅branch5四项都有[ID,1,1]，其他合法分支没有这四项初始floor。觉醒 profiles2a27044d/caps7e7fcd95 无职业8该四项额外floor/cap。原 `CharacterStats.Pvf.cs` d7c77aef 与 `CharacterStats.cs` 35076e88 确证job8六个合法分支0..5，第六分支不是残留非法数据。原 `SkillCatalog.cs` 7c0fa249 的自然等级cap仅branch5从Lv1起为1，其他合法分支为0。本组原数据的初始floor也仅branch5为1；独立核实，不能从raw增长上限泛化任何其他技能初始授予。

仅保存原静态元数据和未觉醒原分支自然等级上限，不判断实际学习/合同、当前角色或已学rank，不做学习、授予、实际扣费、技能状态、奖励、DB/网络/客户端，不是第三方63项清单。

测试 `cargo test -p dof100-domain --test native_job8_free_skill_metadata --locked`：四项源属性、全部六合法分支×Lv1..100、未知输入和觉醒拒绝。
