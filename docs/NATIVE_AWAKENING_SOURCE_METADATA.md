# 原版觉醒静态资料（未解释原字段）

固定授权 C# `panliming666/dof100` `c0c76691b79f62b469f481fa672797bdefd9dcea` 实际源：
- `FreshRoot/awakening-profiles.json` blob `2a27044d3a4052caf2a779ac3ae98c149afa40a5`，195个raw profile、264个原skill三元组、Selectable/Quests/MinLevel及Routes完整原字段；
- `FreshRoot/awakening-skill-caps.json` blob `7e7fcd95eabf65edea6a08b174f19c22f5e686a9`，全16职业932条，原18值数组（0..50，44个不同原序列）；
- `FreshRoot/AwakeningProfiles.cs` blob `69b03b3f6cbdfb4c133c9aefc400f4af79ce8db0` 声明原始字段。

独立raw目录按原key读取记录，不评估职业/转职/觉醒资格、阶段开放、实际技能上限或任务条件；源中126个Routes字段存在、69个字段缺失，缺失保持None，不从Quests推导。保留男圣职/女枪/暗夜各branch5的stage1/2共6个原空记录作为资料，绝不将存在的key推为有效职业分支。原profile MinLevel100与其技能三元组95等值照录，不赋予、不修正或解释。原始18值向量顺序和零值完整保留，不按真实角色求最终cap。

三项纯数据回归：独立原JSON每职业FNV-1a64（字段顺序/长度/LE值/Routes缺失标记；不是安全认证），穷举全部16×u8 branch×u8 stage及16×u16 skill ID，原始数据总数/孤立空记录/缺值、未知key与原向量对照。不等同历史86/90/95内容开放；当前100CN原资料，不改技能、任务、角色、三觉MOD、登录、网络、DB，不宣称客户端或真实角色执行。
