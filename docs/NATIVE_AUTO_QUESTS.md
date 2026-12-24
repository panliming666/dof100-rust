# 原版副本入场自动任务候选（待验证）

固定 C# 57de1c829bbfd0afaaf9f5be7b69d5b619ecd869：QuestObjectives.cs abf06410 的 OnEntry/DailyAvailable，epic-quests-meta.json f082f9c5 的 AutoAccept 19组、DailyGroups唯一一组，以及 quest-catalog.json f83c616e 的真实 grade。已将全部192条通关定义与原任务目录2926行逐ID交叉：恰好151条 [automission]（9000–9144、5612–5617），所有目标最低难度 -1；未基于 Percent 或推测任务编号分类。

原顺序：先匹配清图自动任务和最低难度，再19组定向任务，最后仅 dungeon7322 的6051–6060日组。去重、已有/已完成不再候选，必须来自真实原版 CanAccept(...dungeonEntry:true) 和 BladeSongRestrictions.CanAcceptQuest 资格。日组任一有效已接/完结均不再抽取；未激活时仅输出全部合法候选，不代选、不随机。缺候选资格证据或冲突拒绝，而非猜测通过。普通未知副本明确不支持；Ekern 5097/5098 的特殊原版2942流程（Ekern.Pvf.cs）独立未实现。

纯领域接口只接可信原角色/本次合法进图及付款核验、任务快照与已处理入场凭证；不执行付款、入场、疲劳或实际任务接受，不产生 ACK/奖励。原C#在扣款与自动任务同一事务提交，后续 Rust 集成同样应验证原本状态并原子提交，不把该候选计划作为额外独立事务。这里没有真实网络或客户端路径。

专项 `cargo test -p dof100-domain --test native_auto_quests --locked` 六具名测试：确切目录计数与顺序、每条明确直达副本、每条自动通关、日组及限制、资格与未重复、真实入场证明及未知范围。初稿未实际执行，等待统一CI。
