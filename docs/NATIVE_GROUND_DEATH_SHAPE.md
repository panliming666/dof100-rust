# 原版 N38 GroundDeath 已有报文只读形状

原 C# GameServer.DungeonRewards.cs blob2ad445e6393f673f8755b09cd7a7e8612a9e9b00 L8 GroundDeath：actor u16,count u16，每行 key u32、153B scene row、FFFF u16、reported owner u16，尾 00 00 FF 00 00；总9+161n。153B起始scene u16/item u32/qty u32，余143B可能包含原 d.Raw 属性，不假定为空或把scene当作背包槽。GameServer.cs ordinary story-ground38 调 EnemyGround，再由 GameServer.ModCoins.cs ae5bfe60 转 GroundDeath（可能有特定MOD行，非本实现状态）；GameServer.StoryDrops.cs e891eff34f0ebb7e3fe9d7d406a77a4175241ff6 L353–360 有原scene/key与实际产物诊断。N38还有独立 S100LogBytes.Op38_Clear170 等分支，同长度不代表同状态；source shape成立也不能确认分支或新死亡。

真实 C# run51739917156/job159948199035 (53c63097) 158/158通过：地图76121 actor402 实际日志 drops=202000:3156x1，N38 len170；原构造规则scene2000/owner0。actor403 no-loot N38 len9；402重放len9且无第二次奖励；后续实际两row len331。仅日志与源字段可证，未捕获完整N38原raw。测试的未知scene属性用明确合成值（含非零），不是实际完整报文。

只解已有字节、保留原row/顺序/属性、验证原count/标记/长度；不构造N38、不授予死亡/掉落身份、房间、领取权、奖励、N31或发送。重复/零行是形状，不是新死亡事件。C43/N39等实际动作与上游权威另行核验。
