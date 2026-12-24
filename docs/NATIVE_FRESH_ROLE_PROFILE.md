# 原版新角色完整静态初始档案

本模块组合已经真实测试的职业初始技能、六件装备、原版累计经验及自然点数，形成单一纯创建候选。仅从 job / 原始分支和一个可信服务端 UTC Unix 秒计算全部确定性初始字段；不是 Character、不分配角色或装备实例、不改 V1–5、无登录、存档或网络。调用者不能传另一套技能证明、旧角色字段或任意初始余额。

原版 C# `panliming666/dof100@57de1c829bbfd0afaaf9f5be7b69d5b619ecd869`：

- CharStore.cs `a18d884c9a224753b3c6bc0590763603508033bf` 的 NewState（职业、等级、初始位置、原始任务与资产数组、疲劳、属性、技能、创建时间）、GetCargoCapacity（初始8格）和 CreateCharacter（继承已有账号点券镜像，并不额外增加账户余额）。
- CharStore.DailyFatigue.cs `a5b1a438c6b522631cdb4fa28a5f3b80df6bd6bc` 的 FatigueDay 以中国时间06:00分日，即 UTC22:00。
- CharStore.Branch.cs `1ee7c34bd017954ea3dd9687c9c6732c535151fe` 的职业规范化、技能初始化；CharStore.CreationEquipment.Pvf.cs `45b9727e8ea7f2afdbcab1c84364fdfafa5c66fb` 六件装备。原始数字和元数据由已经通过独立真实测试的 native_initial_career / native_starter_equipment / native_level_progression 提供，配置不重复。

初始值（普通、非活动创建）：Lv1、EXP0、自然SP/TP0、sp_spent0、角色金币0、Town38/Area0/X1677/Y222、fatigue156、tutorial_finished=false、raw accepted/completed/inventory/avatar_inventory空、背包与个人仓库扩展阶段0、仓库8格。创建时间和疲劳日期来自同一个 UTC 秒样本，支持非负 Unix 秒且不越过原 DateTimeOffset 转换界限；不读取系统时钟或以默认值替代无效输入。两件明确 light-weapon 特殊创建分支的技能证明直接取同一职业技能清单，在内部校验真rank1，不接受调用者代填。job9/10的branch1必须统一归一0，再计算装备。

明确不把 NewState 的 cera=0 当成账户余额；原创建会继承已有账户点券钱包，未来同一事务必须验证账号、钱包和角色分配，不创建或猜测账户钱包。纯空数组只描述这一次原生候选，未授予现存 V5/合成角色“完整原版账本”事实。六件装备尚无 RoleLocalInstanceId，真正创建需另行原子分配统一实例号与全原版角色模型、持久化、名册/全局名称/编号/钱包权限。缺失原版角色不能由这个计划直接补档。

专项：全77规范职业分支、两个原始别名、970条真实初始技能与六件装备计划的一致性、特殊技能证据、等级/金币/疲劳日/原始空数组/扩展容量、UTC22前后、错职业/分支/日期，以及现有合成样本不受影响；实际联合CI尚待执行。未验证真实客户端进入或真实角色创建。
