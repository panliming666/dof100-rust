# 赛丽亚四种普通已持有消耗品（F114 局部）

固定 C# 源码 `panliming666/dof100@fd72e69992bcdf9cf46257469944832420df8a28`：

- `CharStore.SeriaShop.cs` 21–23、27–53：普通 NPC2/shop15，1106/1112 为 100 金币，1108/1114 为 400 金币，真实合法购买入口已有。单次购买数量上限 U16，实际物理堆叠上限 `Int32.MaxValue`，普通物品栏为 65–120，另有快捷格。
- `RegularPotions.Pvf.cs` / `ExpertSupplies.Pvf.cs`：上述四项不是药剂服务器计时表成员；不可把它们当作 1107/1113 的 10 秒组。固定源及资源中的同数字仅命中无关枚举/数值和账号仓库 [free] 策略，不构成专用 C44 动作。
- `GameServer.cs` 1591–2082 / `CharStore.Bag.cs` 74–120、245–306：普通 C44 取当前角色唯一未锁定既有格，走 `UseBagConsumable` 的 `RemoveBagItems(..., potion:null, timers)`，只扣一个、提交后回 C44/N14。无药剂等级限制、服务端计时、称号增长或 HP/MP 计算。不是通过客户端药品名推断效果。

既有真实购买证据：`tools/csharp-seria-gold-oracle/Program.cs` 38–40、125 起的 SKU 矩阵与 `apps/native-host/src/game_seria_gold_proof.rs` 302–307 的对应原商店 SQL/TCP 测试。没有修改商店、货币、发放或物品目录。

本提交仅加入这四个固定无计时普通入口，共享原 C44 当前 owner、普通 Town 屏障、角色/快照/fixed token、真实物品格、唯一堆叠、锁、容量、原记录及交易保护。与药剂计时行为区分为 Untimed，既不查计时组，也不插入计时，成功提交后才发回执；其余药剂的共享组及原提交后计时不变。不新增任意无声明 C44 fallback，也不新增 C19 移动/合堆、货箱或邮寄权限。

新增的三项单元测试覆盖固定四种 ID 原格（两次扣除到零）、既有其他格及状态保持、真实 held-only 槽/扩展/容量、错误请求和锁等拒绝、不影响原计时组、独立移动/仓储表不扩张。此处为当前 Rust 服务路径候选和受控纯测试，不是四种新 C44 的独立实际 MySQL/TCP 或 C# C44 oracle 通过。F114 只覆盖这些普通已持有消耗品的局部范围；不标记 F114 或 F115 完整闭环。
