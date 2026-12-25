# 原生职业基础属性薄片

固定同版 C# `panliming666/dof100` dev `c4a35ebba4338163410f9674959badeffecc1925`：
- `FreshRoot/CharacterStats.cs` blob `35076e88badbcaa62a0d497a89e759bd8aec2a5e` 的 ComputeBase / BuildStatsBlock；
- `FreshRoot/CharacterStats.Pvf.cs` blob `d7c77aef3302c7f4e5e81188a7141dd1a1c46ea4` 的 job9（黑暗武士）和 job10（缔造者）branch0；
- `FreshRoot/Packets.cs` blob `95d9ca89daff35a5d07bf647985a7ee5d35be17d` L11505–35 的基础属性与装备分离注释。

只计算独立92字节基础属性数据：原始 Hp/Mp 奖励9800/10500、十分位等比例、原始无符号与有符号夹限、原始空状态抗性/保留区、负光抗保留二补码。上述两种职业的初值及成长最多一位小数，Lv1..100 全程不存在半值舍入；整型十分位避免浮点误差，绝不外推其它职业/分支的舍入。

测试 golden 为固定源码数值独立计算，不是实际客户端抓包。严格拒绝其它职业、非0 raw grow及异常等级；不把原版通用fallback用于未知个体。装备、强化、耐久、附魔、技能、伤害及完整N2均不在此纯数据切片；不生成角色入场响应、不发布消息、不写入角色、不声称真实游戏联调。

补充同一固定源码的 job0（男鬼剑士）与 job11（女鬼剑士）raw grow0 完整原始初值/成长：二者全100级同样可使用精确整数十分位；攻击/施放速度分别 8500/7000、9000/8000，不沿用黑暗武士/缔造者的10000/10000。保留原8项 golden，另加8项源码独立计算的 golden，遍历四职业全部400合法等级。其它转职、觉醒与伤害属性仍未覆盖。
