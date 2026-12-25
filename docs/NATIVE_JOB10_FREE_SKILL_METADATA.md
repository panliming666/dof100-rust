# 原版 job10 五个零 SP 技能静态元数据

独立于 job12 技能组。`all-job-skills.json` 88fc139f4 职业10的 250、251、252、253、255 记录 Growth[1,0,0,0,0,0]、Max[1]、Cost[0]、Interval[3]、Prereq[]、Active=true、Tp[]，Required分别为1、10、20、30、40。初始表 `initial-job-skills.json` ed772037 只有250的 [250,1,1]（初始 rank1，等级1），其余四项未自动授予，不能混为初始floor。原 `CharStore.Branch.cs` 1ee7c34b NormalizeCareer 明确 job10 raw branch1是canonical0别名，SkillBranches.Get 使用规范化后的 raw growth。原 `SkillCatalog.cs` 7c0fa249 自然等级上限计算在所列阈值后固定1。原 `awakening-profiles.json` 2a27044d / `awakening-skill-caps.json` 7e7fcd95 没有这五项的职业10floor或cap改写；257/259等存在额外觉醒cap，不纳入本基础组。

这里只提供未觉醒 raw0/raw1 的静态属性及自然等级上限，不是当前角色权威或实际训练判断。不处理成长合同、实际学习、角色技能rank、槽位、SP/TP余额、扣费、状态、真实账号或客户端；第三方63项完整修复清单仍未证。

测试：`cargo test -p dof100-domain --test native_job10_free_skill_metadata --locked`。全部五项逐等级1..100门槛，初始floor/别名，未知职业、grow、技能及独立觉醒技能排除。
