# 阶段玩法：无相冥渊95/96分界与95参考绝望塔独立身份

核验基线 Rust cf3a2167、C# 8fbd8af88d87022653e54537001e436887faf4df、95 S5A9 48bed220。只读当前源及固定外版源测试，未执行外部测试、未取得PVF、不作历史开放/关闭日期判断。以下是不同玩法，不按名称、地图或相近资源猜等价与替代。

## 100CN 无相冥渊

- [AbaddonCN.cs](https://github.com/panliming666/dof100/blob/8fbd8af88d87022653e54537001e436887faf4df/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/AbaddonCN.cs#L10-L26) blob2bf9002a 将当前玩法分为前两狱100000157/100000158和后三狱100000159/100000160/100000161。字段Deep以100000159为界。源目录[AbaddonCN.Pvf.cs](https://github.com/panliming666/dof100/blob/8fbd8af88d87022653e54537001e436887faf4df/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/AbaddonCN.Pvf.cs#L5-L35) blobccb09aca，前两狱怪物等级字段125、后三狱示例135，不是玩家准入等级。
- [GameServer.Abaddon.cs](https://github.com/panliming666/dof100/blob/8fbd8af88d87022653e54537001e436887faf4df/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.Abaddon.cs#L13-L24) blobd08bfc03 的原成本准备层明确：前两狱角色最低95级，后三狱最低96级，并要求完成6071及满足真实疲劳消耗。仅从界面发布处的95级判断推断五狱都可进是不正确的。
- [同文件](https://github.com/panliming666/dof100/blob/8fbd8af88d87022653e54537001e436887faf4df/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.Abaddon.cs#L41-L84) 区分前两狱账号最多三人绑定和后三狱角色共用一次成本的现行合同；位置38/5、单人普通状态、实际账号/角色及当日状态均独立。无新的权限或次数逻辑。

|阶段上限|前两狱的现CN100等级条件|后三狱的现CN100等级条件|
|---:|---|---|
|86/90|不可达到95级|不可达到96级|
|95|可能达到95级|不可达到96级|
|100|可能达到95级|可能达到96级|

这里的“可能”仅指等级，不等于角色实际满足原条件或地图已开放。原阶段政策不覆盖任务、疲劳、次数或当前场景，也不放宽原规则。

## 95 S5A9 的绝望塔源身份

- [TowerOfDespairCatalog.cs](https://github.com/Cec1c/ServerS5A9/blob/48bed22004d8e8f5744936f1fab364c52f3e24c4/Server/DfoServer/GameWorld/Dungeons/TowerOfDespairCatalog.cs#L10-L47) blob017c8596 读取独立 `etc/towerofdespair.etc`，按资源MinimumLevel、完整层表和自身次数数据处理。[DungeonDespairEntryPolicy.cs](https://github.com/Cec1c/ServerS5A9/blob/48bed22004d8e8f5744936f1fab364c52f3e24c4/Server/DfoServer/Game/Dungeons/DungeonDespairEntryPolicy.cs#L27-L40) blobe647ed53 以当前楼层、同版目录、当前角色实际等级与原入场次数作为条件，不是无相冥渊。
- [DungeonDespairEntryTests.cs](https://github.com/Cec1c/ServerS5A9/blob/48bed22004d8e8f5744936f1fab364c52f3e24c4/Server/DfoServer/SelfTests/DungeonDespairEntryTests.cs#L25-L43) blob73b696c6 使用70级及首层11008；[FormalDungeonTcpTests.Despair.cs](https://github.com/Cec1c/ServerS5A9/blob/48bed22004d8e8f5744936f1fab364c52f3e24c4/Server/DfoServer/SelfTests/Tcp/FormalDungeonTcpTests.Despair.cs#L25-L42) blobe3928073 使用70级、同版前置，源测试还包含完整100层路径及重启等断言。此次未运行这些测试，70级是测试夹具事实而非已核验同版PVF最低等级精确值。
- CN100源码[GameServer.GriefTower.cs](https://github.com/panliming666/dof100/blob/8fbd8af88d87022653e54537001e436887faf4df/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.GriefTower.cs#L11-L15) 明确把当前悲叹模式与其所称已关闭的绝望塔区分；这只证明当前实现作者明确不混入旧塔，不作为官方关闭时间或整个CN100运行状态的实测证明。

因此，不可用95参考绝望塔的70级夹具、楼层ID或次数去修改当前无相冥渊门槛，也不可从当前源码缺少某类历史模式判断86/90/95的全部实际开放情况。本次仅记录独立真实静态分界，不新增StageContentKey、历史映射、实际运行配置或角色流程；保留默认100。
