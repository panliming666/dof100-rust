# 原生副职业等级数值观察

固定 C# 同版 `panliming666/dof100` `c4a35ebba4338163410f9674959badeffecc1925`，`FreshRoot/ExpertJobs.cs` blob `fffdba6d8f36be8f398bf6949a42aef6f02ba9e9` 的 `RankLimit`、`RankFor`、`RefreshRank`。原四副职业id1..4共用固定经验阈值及人物等级门槛；人物Lv20..29可达rank2、上限经验133，此后每十级释放两个rank，70起rank11/1195。1195是最后经验阈值而非第12级。原 `RefreshRank` 对计算结果低于已有rank的观察直接返回false，不降旧rank；超本级经验上限的已有经验也不因纯计算被改动。

本薄片只针对明确完整的数值观察，限定人物Lv20..100、真实副职业id1..4、保存rank1..11、已得副职业EXP0..1195；给出计算上限、当前可获EXP上限、计算rank与保留rank的描述性区别。未知/越界拒绝。不是角色资格、实际获得经验、升级或任何保存计划；原 `RefreshRank` 后续机器与配方处理不在此范围。

测试采用独立源数值边界和81级×1196 EXP×4副职业枚举，另含旧rank不降/等级边界释放已得EXP rank。源推导纯测试，不宣称C#实际抓包或真实角色执行。
