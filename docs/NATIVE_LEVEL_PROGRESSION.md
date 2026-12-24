# 原版等级与自然技能点规划

仅还原原版角色累计 EXP、等级和自然 SP/TP 点数。无需账号、数据库或网络；不创建、升级真实角色，不修改 Character、V1–5 快照或现有任务/副本规则。调用方必须另外证明奖励来源；此计划不产生奖励，也不是在线可用的角色成长服务。

原版 C# 证据 `panliming666/dof100@57de1c829bbfd0afaaf9f5be7b69d5b619ecd869`：

- CharStore.cs `a18d884c9a224753b3c6bc0590763603508033bf`：NewState、ExpThresholds、TotalExpForLevel、LevelForTotalExp、AddExpToState、SpAwards、TotalSpForLevel。
- CharStore.SkillSeal.cs `df1c84f9707291aea83eb0bd67a2a56179f93fd9`：自然 TP 50–100 每级一点；本模块不计算 solo_duel_tp 任务回执、gm_tp 或实际已消耗 TP。
- CharStore.GmPanelRole.cs `32b845b826fefbb5cf22165f747af3325cea6115`：实际可用 SP 另外依赖 gm_sp、已消耗 sp_spent。
- CharStore.Growth.cs `66274254eadbd47197c703d024c72f4aee168337`：真正升级必须保留免费技能、原 slot、重叠已付 SP 退款和职业等级规则；本阶段不修改技能。
- CharStore.Adventure.cs `0401b34151fa296c4ea684fe28107cf349c3e588`：满级独立的账号贡献另属账号事务，本计划不计算、不授予。

精确100项原版累计 EXP 表，100项 SP 逐级奖项。Lv1 EXP/SP/TP 均0；Lv100 EXP阈值5317313722、自然SP14670、自然TP51。表的最后一项5717879547不是升级101的许可。与原规则一致，从未满级跨越100仍保留超阈值的累计 EXP，u64饱和；已满级的入参明确标记为未处理，不能解释为冒险贡献。严格恢复拒绝 level/EXP 不一致或未知等级，不把原版旧档的补齐行为自动迁移到Rust。等级自然点数仅是额度，不是可消费余额。

专项覆盖99次跨级边界及100级邻域、100组自然点数、初始值、任意多级跨越、饱和、已满级未处理、非法/历史不一致值；真实 Rust CI 尚待验证。后续需要完整原版角色模型、技能训练/升阶/技能退款、账户态、授权奖励事件和原子仓储事务。
