# 原版 Lv1 职业与初始技能

本模块只提供角色创建所需的**初始技能纯规划**，不创建角色，不生成网络回应，也不改变现有 Character 数据、快照、仓储或技能学习逻辑。

原版 C# 基线 `panliming666/dof100@57de1c829bbfd0afaaf9f5be7b69d5b619ecd869`：

- CharStore.Branch.cs `1ee7c34bd017954ea3dd9687c9c6732c535151fe`：NormalizeCareer / HasBranch / BasicGrants / Grant / Initial。
- CharacterStats.cs `35076e88badbcaa62a0d497a89e759bd8aec2a5e`，CharacterStats.Pvf.cs `d7c77aef3302c7f4e5e81188a7141dd1a1c46ea4`：职业对应合法分支。
- SkillCatalog.cs `7c0fa2490c3081eef0f38a444101d72245389623`：job0 种子与 AllocateSlot。
- initial-job-skills.json `ed772037e0d71df76f68483c576096b0c4b3df98`：初始技能顺序、最低等级、rank 0 覆盖。
- all-job-skills.json `88fc139f4d90a08f2ab40cfacc92f8d06305a315`：有效技能元数据、Active 标记。
- awakening-profiles.json `2a27044d3a4052caf2a779ac3ae98c149afa40a5`：觉醒层级至少 1，不进入 Lv1 stage0。

精确 77 种规范化职业/分支与 job9、10 branch1 的两个原版别名。表只保留 Lv1 eligible 的 550 行原版数字规则与 Active 标记，包含 job11 branch5 的取消项。不含更高等级技能、资源、美术、SP、TP、未知字段。保留原始添加顺序，已有技能仅升高 rank 且不改 slot；主动技能优先 0–13 空格，其他及主动溢出使用 102–254，无空格明确拒绝。无觉醒技能补授。

校验计划：独立读取原始 C# 算法及数据重新计算 77 个有序列表（970 条 ID/rank/slot），与 Rust 表绎算一致。Rust 专项测试覆盖全部 77 组合有序列表摘要、全部 U8 job/branch 输入、别名、取消、原种子、高 rank/slot 保留、槽位边界；实际 CI 尚待执行，不代表原客户端已经完成角色创建。

后续真实建角仍需独立完成原版经验、六件初始装备、角色职业与持久化、真实账户与角色槽位/名称原子约束、疲劳日及初始世界坐标等，不能把本模块当成 C5 创建或全量任务账本初始化。
