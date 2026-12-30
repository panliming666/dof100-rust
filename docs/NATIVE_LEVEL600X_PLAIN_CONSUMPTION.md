# 原金币商店十二种已持有普通消耗品（F114 局部）

固定 C# fd72e69992bcdf9cf46257469944832420df8a28 的 LevelShops.Pvf.cs 原 NPC5/shop5（town39/area4）普通商品：6001、6002、6003、6004、6005、6006、6007、6008、6009、6010、6012、6013。原订单上限65535，实际物理堆叠上限 Int32.MaxValue，普通消耗品格和快捷格。6011 及其他模板不在范围内。

实际原源码观察 #473（Actions 52667097294/job162989208512）固定旧购入 oracle pin 68d38fbd5e2a26e6cbef6a500325a27299ddac1f：`sku=12 paid=12 ordinary=12 refused=0 other=0`。CharStore.Bag.cs、RegularPotions.Pvf.cs、ExpertSupplies.Pvf.cs、LevelShops.Pvf.cs 在该 pin 与 fd72 完全相同；GameServer C44 core 的区别只增加不相交的罐子契约保护。每项均以现有原 SKU 的真实购买得到一个未锁定物品，原 C44 实际扣一及 C44/N14，完整 StateJson、账号/同账号其他角色、金币及其他状态不增减，计时表无变化。不是从宽泛的物品格类别或未知药剂元数据推断用途。

Rust 仅新增固定十二项的普通已持有、无计时规则，复用已验收 Seria 无计时服务边界。真实 owner、普通 Town、有且仅有唯一堆叠、原锁/栏位/容量、fixed token/快照 CAS、原事务不变，不改变原药剂组及蛇肉串1000物理上限。6002/6004 既有位置移动保持；其他十项不新增移动、仓储、邮箱、合并或任何资金/发放入口。

新增三项聚焦单元测试及一个隔离 SQL 服务入口测试，后者复用既有原 C# NPC5 SKU 的 Before/After 及支付响应，真实 Rust C21 后对每项验证 owner/phase 拒绝、真实事务回滚、成功扣最后一份和重复空格拒绝，原计时组及其他数据库数据不变。该 Rust 服务 SQL 测试在此候选冻结时尚未执行；不声称全 F114/F115 已闭环。
