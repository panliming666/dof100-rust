# 版本阶段：账号金库创建和首次扩容的等级边界

基线 Rust 1474e168、C# 0ce48fc6a46a2bc734687768506022a1811c053a、95参考源48bed220。仅比较固定源码及源测试断言，不执行外部测试或取得同版PVF、不改角色状态、仓库、资产或分段配置。

|原规则|当前CN100实现|95 S5A9参考源|
|---|---|---|
|未创建→1格|[CharStore.AccountCargo.cs](https://github.com/panliming666/dof100/blob/0ce48fc6a46a2bc734687768506022a1811c053a/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/CharStore.AccountCargo.cs#L9-L18) blob182dd621，Lv60、100000金币、预期旧容量0。|[CargoCatalog.cs](https://github.com/Cec1c/ServerS5A9/blob/48bed22004d8e8f5744936f1fab364c52f3e24c4/Server/DfoServer/GameWorld/Items/CargoCatalog.cs#L20-L26) blob240d304d，从 `etc/accountcargo.etc` 读取required level及档位；[InventoryCargoService.cs](https://github.com/Cec1c/ServerS5A9/blob/48bed22004d8e8f5744936f1fab364c52f3e24c4/Server/DfoServer/Game/Inventory/Services/InventoryCargoService.cs#L27-L42) blob13f34962，仅创建分支检RequiredLevel。[CargoTests.cs](https://github.com/Cec1c/ServerS5A9/blob/48bed22004d8e8f5744936f1fab364c52f3e24c4/Server/DfoServer/SelfTests/Inventory/CargoTests.cs#L581-L599) blobf14349f7 同版资源参数化源测试断言Lv59拒绝、Lv60创建成功、0→1实际扣100000。未执行该测试。|
|1格→8格|同一当前入口使用2000000金币，和创建共用Lv60检查。角色现等级仍不得低于60；不能因账号仓已经开启即省略原门槛。|同一资源测试源断言1→8扣2000000；但上述AccountUpgrade入口的RequiredLevel检查仅在create=true时执行，普通扩容不在这处重新要求60。其它点券工具/个人资格检查独立，不把源观察说成已运行的低等级角色扩容测试。|
|后续档位|当前源码的显式普通Upgrade分支另有16→24、24→32点券路径；本页不说明这些路径已核销，也不推断缺档。|[CargoCatalog](https://github.com/Cec1c/ServerS5A9/blob/48bed22004d8e8f5744936f1fab364c52f3e24c4/Server/DfoServer/GameWorld/Items/CargoCatalog.cs#L48-L67) 实际根据同版资源档位表取下一档，并独立解析费用及工具来源；[CargoTests](https://github.com/Cec1c/ServerS5A9/blob/48bed22004d8e8f5744936f1fab364c52f3e24c4/Server/DfoServer/SelfTests/Inventory/CargoTests.cs#L589-L591) 源断言31档、最大240格。不能依据外版目录补CN100缺档。|

四个阶段86/90/95/100的上限本身均允许角色将来达到Lv60，但不等于该角色满足当前等级、同账号仓库状态、当前资产及原交易条件。Lv60和首两次变化的历史95源断言与当前CN100相应数值相同；创建后升级阶段的等级检查位置则已证不同。因此不能以95源码放宽目前CN100首次扩容，亦不能从两个数值匹配推定86/90的历史实际开放、其余仓库档位或费用表一致。

现Rust已有C305/C306受限原版候选及测试；该证据不引入额外前置阶段，也不更改既有严格Lv60、0/1/8边界、点券未证拒绝和原默认100。保持历史可用性未知，不提交外版表或任何真实数据。
