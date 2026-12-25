# 完整原版技能非TP静态源字段目录

固定授权 C# `panliming666/dof100` `71493a591de50bbee3a6897eb9521ab3b64082ce` 实际读取的 `FreshRoot/all-job-skills.json` blob `88fc139f4d90a08f2ab40cfacc92f8d06305a315`。同版 `CharStore.Branch.cs` 的 Metadata 声明包含 Growth/Max/Cost/Required/Interval/Prereq/Active/Tp；本薄片仅返回前七个**原始字段**，Tp已有独立已证目录；源不存在技能名称，不补造名称。

覆盖全部16职业3755个实际技能ID、Active=true 1625。原向量保留顺序、长度、每个数字及空数组：Growth117种、Max19、Cost28（含空和[0]以及完整20项重复值）、Required28（含空）、Interval12（含空）、Prereq295（含空及原始最多6值）、Active bool。向量按每字段独立intern去除重复存储，u64行保存六个原始向量索引、布尔和原 skill ID；不解释这些字段为实际上限、费用、前置资格、可用技能或奖励。无角色、成长/职业状态、训练、点数、技能学习、授权、登录或网络/DB。

测试独立源JSON按职业计算完整字段顺序/长度/数值的FNV-1a64回归摘要（不用于安全认证），遍历所有16×u16技能ID并校验已证行数与Active计数；源空与零、多项原Cost、Prereq原顺序、未知职业/ID等精确例子。来源推导静态测试，不声称真实客户端或实际人物行为。
