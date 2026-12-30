# 普通已持有金币商店蛇肉串 10305900 · F-114/F-115 使用/冷却子范围

Rust `50fa86dd0aa0315f0328571d7a5c29270068f6fa` 基线。固定 C# `fd72e69992bcdf9cf46257469944832420df8a28`：RegularPotions.Pvf.cs（3f88e01e）10305900，等级1、10,000 ms、共享组10，Keep=false、无称号；LevelShops.Pvf.cs（52c6ed32）NPC610/shop265 原金币20,000、数量上限1,000；CharStore.Bag.cs（b4ca7e52）普通 UseBagConsumable/RemoveBagItems；CharStore.SpiritStones.cs 的 SplitLimit/StackCapacity 确认1,000。

现有 `level_gold_shop` 已有该项 C21 原合法购买入口（C# level-gold-shop oracle 实际购买和对应 Native proof）；此补丁不改购买、发放、仓库、移动或堆叠权限。只为已有合法未锁的物理库存三元组增补现有普通 C44 消耗和组10原单调时钟10秒冷却。保留现有当前选中角色/账号、物理与隐藏权威、CAS、位置、容量、周期、未知字段和保存失败的限制。仅真实既有保存成功后登记冷却；后续发送仍复用该入口，未加入新时钟或协议入口。

新增三个定向单元测试：原商品已持有形状的消费/最终一份、原位置和库存上限、两个源码支持请求形状；消费前拒绝保留原记录；实际调用的保存计时辅助函数拒绝错误后的重试和到点边界不改其它组；不扩大保管范围。测试为合成单元/已有独立购买证据，尚未在此候选跑完整 native-host SQL/TCP；未声称已验收真实保存失败。只计普通消耗与冷却细化，非持久 Buff 生效、非完整 F-114/F-115。
