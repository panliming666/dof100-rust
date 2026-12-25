# 原版固定名称角色 NPL3 技能179闭合状态

只覆盖已验证的原版初始角色、普通教程固定Lv2/XP1000及单独技能179的购买和返还。原有 NPB1、NPL1、NPL2 的外部格式和验证语义完全不变。NPL3 的内部 NPL2 是仅非技能变化的投影，不是旧版本实际角色或写入凭证。

二进制小端：NPL3 magic 4B；版本3 u16；规则代数 u64；完整角色 revision u64；技能 revision u64；当前179 rank u8（Lv1未初始化为0）；已花 SP u16；内部投影长度 u32；严格 NPL2 字节；CRC32。大小上限为原 NPL2 上限+64。实际完整 revision = 内部 revision + skill revision，内部已校验为装备 revision + 教程完成 + 固定Lv2。所有加减有界，外部真实角色ID、账号、realm、固定名称 profile 和 revision 必须匹配。CRC并不认证来源。

Lv2完整初始技能表、自然SP30，job9/10 的floor0可在首个空被动槽102..254增加179，返还到0删除；其余77组合范围内floor7保留原技能槽位。合法目标为 floor..floor+3，paidSP=10*(rank-floor)，其它全部原始技能行及顺序不变。一次原版规划允许非零多rank变化，因而四个顶点之间任意不同顶点有合法边。revision=0要求floor，revision=1要求非floor，revision>=2四点均可达：偶数闭合前缀可采用两边回环，仅用最多三次真正纯 `NativeSkill179State.apply` 的后缀见证验证当前状态，并不重建/虚构历史交易、日志或实际回执。实际 Memory encode 对完整当前技能状态逐项比较，不仅检查rank和SP。返还到初始rank但较新技能revision仍不能通过旧 NPL2。

准备新角色、教程、固定Lv2、装备移动及技能179规划均只返回封闭未提交候选，重验证要求相同身份/当前完整role revision/原请求及完整前态。纯技能规划不拥有真实Town、会话或账户授权；上层仍须独立核对真实同存储会话的教程/固定等级回执、原版返回和可信当前Town，以及锁内当前角色及世界版本，实际事务成功后才可发实际提交回执。本次不添加SQL/schema/迁移/网络/C29/其他技能/SP契约/TP/GM能力。
