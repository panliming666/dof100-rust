# 原版缔造者TP纯显示

固定 C# `a6910295c0fdd63409f79b209a406d5dac3eb010` 实证文件仍同原公式：`FreshRoot/CharStore.SkillSeal.cs` 195afc4d495d7ffda68b22238188b2b20caefbdc AvailableTp，`SkillCatalog.cs`7c0fa2490c3081eef0f38a444101d72245389623 Cost，`CharStore.Branch.cs`1ee7c34 SkillBranches.Get。实际 `all-job-skills.json`88fc139f4d90a08f2ab40cfacc92f8d06305a315 中job10共86行，75非TP、11 TP（34/70/71/72每级1，94/139/256/269/278/279/280每级2）；原同技能ID139在job9为4，此处2，不能借用其他职业分类。 `initial-job-skills.json` ed772037 中job10的branch0只有10个初始技能且均非TP。

独立纯显示只接明确job10 canonical growth、等级、完整已学技能观察、已观察原panel bonus0..200、completed2674与独立已记录solo_duel_tp值。Lv<50原显示0；Lv50起自然每级1、原双事实满足2、已学TP按真实原价扣至0。不隐式恢复空技能列表，不猜未知bonus或任务记录，拒未知技能、重复行、无效增长表示/等级。声明完整观察不是实际角色或训练资格，不发放任何点数、技能或凭证，未连接真实角色、消息、状态、网络、存储。未动已通过的黑暗武士源函数或用其数据。

四项纯回归覆盖真实源分类全u16空间、100等级及原双事实、每级成本与过支、未知/重复和canonical边界；源推导非实机回包或训练。
