# 原版 C43 地面拾取请求及已有 N39 回执形状

C# 实际 full run51740551797/job159950215857（b1bd5bfb），NativePickupCargoMySqlRegression 27/27 PASS。真实合成 MySQL 原 fixture blob ad27673ba9eb186909e53383787d6b1f111f8bc4，C43 item key770001/3221，已持804→保存805，实测 ACK43 len1→N39 len19→实际 N14 len156 exact committed row，同源后续C19日志 role1/slot121；重放仍 ACK/N39 但没有新N14或持久写。真实 gold key770002/amount5，ACK43→N39 len55→钱包N14，真实持久余额正确。不是完整 raw 捕获。

原 GameServer.DungeonRewards.cs blob2ad445e6393f673f8755b09cd7a7e8612a9e9b00 L8–9/L18–130：本普通 handler 读请求前4 LE key，tail不解释；先真实 GrantDungeonLoot/已拾取凭证、更新当前行，才回复。原 item GroundPicked 19B：[key u32,owner u16,8×0,owner u16,slot u16,0]，不含物品ID或最终数量。原 Packets.cs blob95d9ca89daff35a5d07bf647985a7ee5d35be17d L11548 solo gold PickupGoldResult39 55B：[key u32,picker u16,1,amount u32,1,0u32,0u32,7*(0,0u32)]。C43源成功[1]，本普通失败22。[0,22,0]不是通用特殊玩法结论。

本实现只读已有请求/响应，要求已观察4B请求与回执key一致、原常量和item重复picker一致，未知特殊或不明请求tail不解释回执。回执字段仅报告值，不证明真实支付、当前角色或领取权限，不能据此推导掉落/背包/账户余额。现有 InventoryNotification N14 / 钱包14编码保留，不能将 N39 报告当作 N14 最终量，新增测试仅依据可证字段和源布局，不制造实际 raw、发奖、状态、N38或发送。
