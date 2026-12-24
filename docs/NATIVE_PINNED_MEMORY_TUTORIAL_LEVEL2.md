# 固定 Unicode 名称原生 Memory 角色：原版普通教程固定Lv2下限

在已实际提交的 pinned Native Memory 角色中复用 ASCII 已真绿的固定下限（d83254dc）。C# 原证据：GameServer.cs 62bf6bad0c0500c3354dd251cd8bff5bb9597e6d L2833–2857 case475 当前教程且Lv<2补至 TotalExpForLevel(2)=1000；CharStore.cs a18d884 L3005–3015/L3152–3165、CharStore.Growth.cs66274254 成长同时应用技能/专家；已核 initial-job-skills ed772037、branch-grants dc210a53 在全77职业阶段0中 Lv1→2 不增加免费技能等级；专家职业在 fresh 未初始化，ExpertJobs.cs fffdba6d RefreshRank 不运行；自然SP increase30/TP0只代表应有额度，不消费/自动发放新技能。参见 docs/NATIVE_MEMORY_TUTORIAL_LEVEL2.md 原有完整证据。

只支持一个明确固定 profile 的封闭 synthetic pinned realm 内，实际已完成普通教程尚未返城的 same repository、session token、run、receipt、当前完整角色与 world revision。没有客户端指定 amount，没有普通杀怪经验、C475 wire、GM或真实用户。新 `live_progression` 在原 pinned birth transaction 从 immutable history 初始Lv1XP0派生，首次真正 level transition 到Lv2XP1000，在唯一 writer lock 下 revalidate/clone/check replacement/atomic publish，独立角色和世界版本各+1，原角色身份、raw 名字、技能初始化历史/消耗SP0、live tutorial、raw quests、live starter、钱包及账号名单/角色ID/其他角色保持。之后旧 receipt 不可重用，错误 owner/profile/repo/world/role/已返回/并发/溢出均拒绝。仍允许原匹配 receipt 单次返回规划，但不宣称真实客户端返城。

NPB1 既有出生快照格式不动：真实初始角色可 encode，已完成教程/升级不可。NPL1 当前仅 birth+tutorial+starter 的闭合版本，要求 role revision = asset revision + tutorial bool，因此实际已增加独立 live progression 后必拒 RevisionMismatch（包括随后实际装备移动，差额仍在）；初始及普通教程单次状态仍可 encode。未增加持久字段或新codec版本、没有把 Lv2 写入旧快照/迁移。下一持久扩展必须明确版本和 live progression 新合同，另行批准。

专项：77实际 pinned birth/ordinary tutorial/固定下限与970原技能记录守恒、CJK和非BMP角色、全字段和其他账号保留、错误session/owner/profile/realm/repo/模式、interleaving/重复/并发/溢出、前后真实 NPB1/NPL1 encode 验证与后续 move 仍拒旧格式。不动 ASCII/NRB1/NPB1/NPL1 生产源码。
