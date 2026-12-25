# 原职业9教程10001耐久事件范围

独立第一击事件候选，未实现装备损耗、随机、真实事件授权或角色持久化。原版 `CharStore.CombatWear.cs`9cd6a6fe 仅排除 dungeon 0/7115（另需真实当前Dungeon存活、合法地图，非加速、未结算）；job9 原教程10001并非7115。`GameServer.cs`6b604b0d L5418–5426 只有同房间第一个真正新击杀，且非 sceneRemoval，才尝试两次耐久抽取。

现有闭域 job9 J9T1 原路由七房61007..61013，有效敌人数量0/2/2/3/4/4/1合计16；已验证XP事件记录含完整 killed mask/实际当前 loaded map、真实 scope、revision 和唯一原actor编号。新候选不用客户端自报“首击”或额外数组，将实际已有角色XP和当前run/role/local revision交给原 J9T1 plan_observed_death，只有真的新击杀（progression Some）且本房先前零击杀时给下一阶段耐久评估的范围证明。敌人402先于401也正确：不把actor序号当首击。重复、后续、错scope/role/assets revision/XP、未知状态及非原范围拒绝或不产生候选。测试只操作纯 J9T1 及合成 scope，不修改角色或仓储。

实际 C# 158 PASS [run51739917156](https://github.com/panliming666/dof100/actions/runs/51739917156/job/159948199035) 的 trace seq282，普通job9 tutorial map61012 actor401触发 `combat-wear14`，早于C42/C31；同原实际七房顺序。此证据证明旧 NPT1 无耐久变化的闭域只是未覆盖所有原版随机副作用，不意味着旧数据应被改写。真实日志没有给出完整独立随机采样值，不能由耐久最终数推导真实抽样；测试只验证真实这张地图/actor位于首击范围。未来应由独立可信宿主观察当前角色完整真实装备与原随机样本，复用原确定性的weapon/armor wear候选，与真实XP/战斗事件同一权威事务。既有初始装备实例、历史记录、锁、未知状态与旧格式都不因本候选而改变。这一提交本身不发放耐久修改，也不当作原生客户端确认。
