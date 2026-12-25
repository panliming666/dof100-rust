# 原版 job12 五个零 SP 技能静态元数据

`all-job-skills.json` 88fc139f4 原职业12的 45、46、47、48、49 技能记录完全相同：Growth[0,30,0,0,0,0]、Max[40]、Cost[0]、Required[15]、Interval[5]、Prereq[]、Active=true、Tp[]。原 `CharStore.Branch.cs` 1ee7c34b 按实际 branch 的 Growth 取上限，不用通用 Max 40 覆盖；`SkillCatalog.cs` 7c0fa249 按角色自然等级的上限为15级1、20级2、100级18。该技能组不在原 `initial-job-skills.json` ed772037 中的职业12任意基础分支授予表，`awakening-profiles.json` 2a27044d 和 `awakening-skill-caps.json` 7e7fcd95 也无这些编号对职业12的觉醒floor或cap改写。

本只读描述仅含合法未觉醒 job12 branch0..4，非1分支原 Growth 为0；未知职业、分支、技能拒绝。自然等级函数不含成长合同+5、折扣、SP/TP余额、角色权威、技能当前等级或训练计划，不进行实际学习或技能状态修改。不是第三方63技能清单的证明。

测试：`cargo test -p dof100-domain --test native_job12_free_skill_metadata --locked`，对照五项相同原数据、等级边界、各合法分支及未知输入。无真实角色、游戏客户端或技能训练验证。
