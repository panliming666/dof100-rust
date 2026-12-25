# 原版3145/DGN3 普通地面掉落纯候选

源证据：原C# GameServer.StoryDrops.cs blob e891eff3 L11–19,83–149,279–361；授权仓库 story-drops.json.gz064890c9 与地图原gzip ef88fe9c 读出后校验CRC/ISIZE，只保留闭域所需小型数字事实，未搬运整个资源。实际 corrected extended-quest-rooms.json304a7bcd 的27敌人Lv3（普通grade0，Boss429 grade3）、actor427 Lv5、友方430排除。DGN3 quest3145 普通单人、难度0、job9/raw0低级角色、GM世界/装备100、明确无活动/MOD/未知修正。无其它special route、宠物/地铁/17级活动掉落；Boss源书籍表 DungeonRewards.StoryBooks.Pvf.cs8d339252 的2300/1,000,000和八卷均权。WorldMaterials.Pvf.cs fbe97ff9 六条独立世界材料。

完全独立可信服务端 RNG 零基 tape，非客户端随机或预设物品ID；按原函数gold roll→gold偏差，stack roll→rarity→原权重/fallback，gear roll→rarity→原权重（空池无额外抽样），六个世界材料独立抽样，再Boss book抽样。每次范围、缺失、未消费尾部都严格拒绝。原低级可达gear union217条数字ID/grade/rarity/weight，保留实际排序；不复制其它游戏资源。候选各物品不属于用户指定12个账号共享晶块/灵魂槽。Gold item0是地面金币而非已到账余额。

真实C#158 PASS run51739917156/job159948199035中普通怪物输出多个随机地面物（实际金/材料等23条），未记录随机抽样序列和全部modifier，故不能声称重现那次随机数；专项只验证固定合法tape、边界、原池规则与所有28实际敌人身份。无实际角色、拾取、道具/金币/XP发放、活动、真实C39/ACK或持久化。完整C39未来须同源实际耐久、角色成长、任务和独立账号副作用一起封闭；不能用本候选或XP候选冒充完整事件。当前待真实CI。
