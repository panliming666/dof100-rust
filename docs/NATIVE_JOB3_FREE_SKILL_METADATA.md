# 原版 job3 分支4五个零 SP 技能静态元数据

`all-job-skills.json` 88fc139f4 原 job3 的91/93/102/167/199均 Growth[0,0,0,0,1,0]、Cost[0]、Tp[]。91被动 req15 interval1 Max1 无前置；93被动 req15 interval2 **Max60 但所选分支 Growth为1**，前置43 rank1；102被动 req1 interval空 Max1 无前置；167被动 req30 interval1 Max1 前置95 rank1；199主动 req40 interval空 Max1 无前置。原 `initial-job-skills.json` ed772037 的 job3 branch4 91/93/102 都是[原ID,1,1]，167/199无初始授予；其他分支无这五项初始floor。原 `AwakeningProfiles.cs` 69b03b3f，觉醒 profiles2a27044d/caps7e7fcd95 不含此职业的五个ID额外floor/cap。

原 `CharStore.Branch.cs` 1ee7c34b 使用 Growth 按branch取cap，而非通用Max；`SkillCatalog.cs` 7c0fa249 的自然等级计算因cap≤1，达到各自阈值即1（只有分支4），否则0。原 floor 和自然cap独立，例如93 Lv1初始floor1、自然cap0，Lv15 cap1，Lv100仍cap1而不是60。前置仅保存原始数字描述，不判断实际角色的可学习性。仅原未觉醒合法分支0..5，不接成长合同、技能学习、角色状态、扣费/退款、账号、协议或真实游戏，不声称第三方63项清单已还原。

测试 `cargo test -p dof100-domain --test native_job3_free_skill_metadata --locked`：五项完整原表、各分支和自然级别1..100、原floor与cap区别、未知拒绝。
