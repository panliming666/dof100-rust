# 原版1999种宠物形态静态数据与经验原表

原同版C# PetProgress.Pvf.cs f2aaf065d23ae7d55f9a7366ce2f11b02a7e999d 完整numeric Source八元表：1999唯一模板、568 egg、36 raw maximum=0（源码明确未知）、9 quest flag。保留全部原模板、species、egg、start、maximum、output、evolution level、quest flag及原 source ordinal；只按模板排序供独立lookup，不将此排序当原runtime枚举顺序。由原表独立解析得 sorted原九字段U32 LE FNV1a 6f9c34e446d159ee，原ordinal顺序FNV1a 126b6ef3f58ac586；测试逐项查询、唯一性、两种全表指纹。

原 PetProgress.cs b4010bf04b8504c1b48d293338c4301d994e0f22 L29–43 加载表、ResolveNativeEggs之后才添加MOD宠物；原 PetProgress.Hatch.cs fd6081346cb915e1fc3e2a8cf4ff442309f750f0 明确四个仅修现存原种类/蛋/目标的条件。已逐项实查原表，这四条件都满足；静态元数据分开保留raw及source-resolved species/output：2681358→2681359 (87→88)，2747354→63291 (218→219)，100330807→100330806 (20001→20000)，100980071→100990088 (565→565)。不实现实际孵化、目标选择、物品消耗、资格或状态变更。其他原字段不变，不包括未指定的MOD数据。原“max unknown”保留None读法，不擅自给默认等级上限。

同一 PetProgress.Pvf 原Thresholds完整55个数值2…5579（全表FNV1a BA808BC692416B4E）。当前全部原form maximum<=50，前49项截至3294，额外6项3564/3879/4229/4629/5079/5579保留原raw而不宣称等级上限扩展；不执行升级算法、疲劳消耗或经验给付。GiftCatalog.cs85d27f65 L101–102 食品原模板24/25/26，只记录静态成员，不推断食物效果或消耗。

此模块独立，不改原装备236目录、mail、PetInventory、角色、账户、数据库、网络或实际权限，不接任何玩法写入/真实玩家/奖励，不声称原宠物成长/喂养功能已上线。
