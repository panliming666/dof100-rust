# 原版副本通关任务次数规划（待验证）

固定 C# 57de1c829bbfd0afaaf9f5be7b69d5b619ecd869：QuestObjectives.cs abf06410、epic-quests-meta.json f082f9c5、PetProgress.cs b4010bf0。192条原始 DungeonClears 数值规则，副本/最低难度对、次数、151条 Percent、2条每日一次、5条团本类型/混沌下限。动态8886及全部宠物特殊步骤不在本表。仅使用原资源明确数字，不要求外部客户端或数据文件。

原 PlanQuestAndTitleClear 遍历 active.Distinct()、未完成、匹配副本/难度、角色资格、父任务步骤，合法计数增加一次，已满不变；次数剩余按原 clamp；每日一次按可信 FatigueDay，已记录日期等于或晚于当前日不得增加。团本需原同局最终结算结果及真实资格，8743 对应8736。原表 Percent 在此生产计数函数没有单独随机判断；本纯边界保守地仅保留数字，不模拟概率、也不假定命中；含 Percent 项必须由之后可信原系统提供实际 outcome，否则明确拒绝。

Rust 当前纯规划不生成认证、合法结算或扣票证明。调用方须从原本真实结算状态生成角色/本局/副本/难度/最终团本阶段结果、可信 active/completed/资格/计数/日历史和已计入局凭证；未知不得表现为可信空。按 active 原顺序去重，每个已知通关任务一个结果；其他任务不参与。返回 proposed count/remaining/day；未来实际写入必须与本局事件凭证原子提交，禁止重复计入。无存档、ACK、自动任务完成、奖励、宠物成长、自动接任务、实际网络或原客户端。

专项：`cargo test -p dof100-domain --test native_clear_quests --locked`。六个具名测试，含全192条结构、难度/范围、日回拨、角色/本局发放资格、真实 outcome、团本模式/chaos/8743资格及 active 去重。初稿未实际fmt/编译/执行；等待统一CI。
