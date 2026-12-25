# 原版分解活动关闭见证（纯规则）

原 C# 当前 `ActivityControl.cs` blob03635e0bed54fd94c31d9f9b844a432aa7f30cf9：实际 `Enabled(id)` 为 MasterEnabled && 明确活动项 Enabled；旧起止日只作轮换起点/显示，不以日期推断关闭。新文件不存在时原配置默认 master=false、2520=false、389=false，但**当前Rust缺记录不能当成已有该真实配置**。

原 `BattlePassLedger.cs`deb45cc0...：C26原有总件数事实17，普通分解一件count1/param−1；2520关闭时直执行原装备事务，不读或写战令。开启时原账号战令可能刷新日、周、当天登录与17任务，原未领取匹配任务封顶，只在有变化时持久化，原角色事务失败回滚。原 `CharStore.Disassembly.cs`49b3df33...：389开启且角色Lv>=1原账号JourneyDismantled+1与原材料/实例同事务；`GameServer.JourneyWindow.cs`f0a80fb8...后续从持久总数幂等同步 Progress[11]/DismantledApplied，并不第二次发奖励。

本见证仅支持已知 100CN 真实完整realm配置，显式2520及389两行，总开关与各自有效flag的原真值表都关闭才产生候选；完整、非0/去重/≤256事件ID、受原signed revision上限、同realm/stage/rev；未知/缺行、活动仍开、非法/旧版本/同版本内容不一致全拒。顺序不重要，完整内容一致需要在真实事务中重新验证。即使master=false，也不能拿部分配置、缺文件或猜测默认代替真实权威。不存在授权C26、改变活动设置、发放材料、调用实际账户、发ACK的功能；未来仍必须实际同一realm/account/role/material revision锁、真实当前登录角色唯一owner lease与generation，且活动配置变化也参与同一authority，不以本纯见证冒充身份认证。

`cargo test -p dof100-domain --test native_disassembly_activity`。
