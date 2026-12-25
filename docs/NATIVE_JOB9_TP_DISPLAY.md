# 原版黑暗武士TP纯显示

固定 C# 同版 `c4a35ebba4338163410f9674959badeffecc1925`，`FreshRoot/CharStore.SkillSeal.cs` blob195afc4d495d7ffda68b22238188b2b20caefbdc AvailableTp L9–28；`SkillCatalog.cs` blob7c0fa2490c3081eef0f38a444101d72245389623 Cost；`CharStore.Branch.cs` 1ee7c34 SkillBranches.Get；`all-job-skills.json` 88fc139f4d90a08f2ab40cfacc92f8d06305a315 的job9全部119行（91非TP、28 TP，Tp数组均单项1/2/3/4）。

纯数据展示显式完整GetSkills观察、已记录等级、原canonical成长和原始bonus，原有任务2674完成事实与solo_duel_tp记录值==2必须同时具备。Lv<50原值0；Lv50起自然TP每级1，已知实际面板bonus按原受支持0..200范围；原每项已学rank消耗由真实Tp数组决定，最后一个cost延用。因均为非负，完整总消耗与原循环<=0截断结果等价。本闭域主动拒未知、重复/空原观察、未知技能或不受支持旧bonus；不代入旧默认值或假造状态。

独立源表119行逐ID分类（其余全部拒）、完整等级范围及双事实测试、原成本顺序、错误/缺失值边界。源推导测试，不是实际角色/训练/觉醒/领取奖励；不发放或修改TP或技能、不发布完整消息、资格、任务收据或状态。
