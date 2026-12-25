# 阶段玩法：冒险团收藏90级、精锐角色100级的区别

核验基线 Rust ecedbbf、C# d839c611a011f26066e072696f3d233e54bcd3cf、95 S5A9 48bed220。仅源码及源测试断言，不执行外版测试、未取得PVF、不作历史开放表或实际角色变更。

## 普通角色收藏

- 当前100CN [AdventureRules.cs](https://github.com/panliming666/dof100/blob/d839c611a011f26066e072696f3d233e54bcd3cf/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/AdventureRules.cs#L37-L47) bloba77864b8：角色至少Lv90，实际觉醒阶段必须2或3，职业分支必须存在于原CollectionBranches掩码；外传job9/10只在此领域用分支1索引。成员排序依阶段、等级、名单槽、角色ID。仅满足等级不会自动登记角色，也不能改原职业。
- 95参考 [AdventureCatalog.cs](https://github.com/Cec1c/ServerS5A9/blob/48bed22004d8e8f5744936f1fab364c52f3e24c4/Server/DfoServer/GameWorld/Adventure/AdventureCatalog.cs#L63-L80) blobcf64cbbacc 从同版资源expert list建立独立20分类目录，只接受已核验second awakening/second realization声明（阶段2）；[资格函数](https://github.com/Cec1c/ServerS5A9/blob/48bed22004d8e8f5744936f1fab364c52f3e24c4/Server/DfoServer/GameWorld/Adventure/AdventureCatalog.cs#L115-L119) 检查实际目录、当前觉醒至少规定阶段及Lv≥90。对job9/10的零分支，仅在该领域映射到1。其阶段条件是资源约束下的下界，并不是当前CN100明确允许2或3的闭集规则，不用于放宽后者的未知阶段处理。
- [AdventureRepresentativeTests.cs](https://github.com/Cec1c/ServerS5A9/blob/48bed22004d8e8f5744936f1fab364c52f3e24c4/Server/DfoServer/SelfTests/AdventureRepresentativeTests.cs#L22-L32) blobf2c0d8e4 的合成源断言89级不能选代表、同一合法职业90级满足等级条件；[AdventureCoreTests.cs](https://github.com/Cec1c/ServerS5A9/blob/48bed22004d8e8f5744936f1fab364c52f3e24c4/Server/DfoServer/SelfTests/AdventureCoreTests.cs#L147-L161) blob82d5f70b 的源断言同分支重复角色不重复增加收藏项。未执行这些外版测试，不认作现版实测或所有历史职业目录等价。
- 当前CN100另有[AdventureElite.cs](https://github.com/panliming666/dof100/blob/d839c611a011f26066e072696f3d233e54bcd3cf/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/AdventureElite.cs#L19-L27) blobe6041138，精锐角色资格是**Lv100且Collectible**。95的普通收藏/代表角色或[远征区域目录](https://github.com/Cec1c/ServerS5A9/blob/48bed22004d8e8f5744936f1fab364c52f3e24c4/Server/DfoServer/GameWorld/Adventure/AdventureExpeditionCatalog.cs#L45) blob3b6b7e57 的冒险团等级门槛，是不同数据/用途，不能作为当前精锐资格或直接推断该玩法在历史阶段已开放。

|阶段上限|当前CN100普通收藏的等级条件|当前CN100精锐角色的等级条件|
|---:|---|---|
|86|不能达到90|不能达到100|
|90/95|可能达到90|不能达到100|
|100|可能达到90|可能达到100|

“可能”仅指当前角色等级条件。所有版本还须真实原职业、觉醒、目录等完整条件；账号冒险团等级不等同角色等级，分段不自动登记收藏或变更职业。两份源码都可见90级收藏门槛，但历史86/90/95的实际目录、精锐/远征可用性和开放日期仍未知。本次不添加实际开放规则、状态或奖励，不改原100默认。
