# D-007 / D-008 / D-009 原版普通/剧情目录第一条扩展
C# 固定 68d38fbd5e2a26e6cbef6a500325a27299ddac1f。独立原源 metadata Actions 52109726242，artifact 17976691210，ZIP SHA256 d7daa2a7df522ca2c86942fd813411cf8fa34655bf8af82af90a45cd8d7e2988，已实际下载并校验。原始文件 SHA256:
- ordinary-source-directory.json: 5b7e5b1a8c8c56ed93550db6dae014e0ce42e072b9bb2875fb39fd03c31ab5bb
- ordinary5-source-catalog.json: 8abcc888e2a0304aebec38b6af582a17cde70436a4b59ac7fdd26066d9f8139e

目录来自源实际 SirocoQuestChain.Layouts（247 dungeon IDs、788 layouts）和 Circulation.Entries（9 IDs）的256并集，而非猜测的整数区间。每条保留真实入场 Door、source StoryDrop predicate、特殊/教程归类、原始 room coordinates/RoomAt resolution、boss、经验、剧情层坐标、费用规则。95 gate location 是源 StoryEntry.At 对 0..200城/0..100区的实际返回。目录不意味着全部可入场；原版部分特殊路线需要独立玩法，普通目录之外入口仍需专项核验。

地牢5 base route：原 Gate 2，Town 38/Area 2，最低等级3，固定普通难度，入场疲劳1；8房50怪，怪物等级6，192装备条目、3 stack条目、6世界材料条目、独立卡3619/3610/3620和boss9书池均由原运行元数据生成。普通3之外仅地牢5独立基础路线进入既有 stage服务，未开放剧情任务路线/其他目录地图。原版目录、独立 map5 基础 route、真实 TCP/MySQL 验收不能代替完整 D-007/008/009。

## 地牢6基础路线第二条扩展
原 metadata Actions 52111520481，artifact 17977260712 ZIP SHA256 3e11ccea9fbc65806ba2422e1e8d3d3e4ac974bd1226a15d46ed4653612000ac，实际下载验证；原目录和地牢5文件哈希不变，ordinary6-source-catalog.json SHA256 edb6d6a8133adad9f387b311f5fedab7f2c8e77c7447ff486322477951918d80。源7房63怪Lv8，261装备、3 stack、6世界材料、2独立卡来源和2书来源。Gate2；Lv5、固定普通、入场疲劳1；从右下走向左上boss，与地牢5拓扑不同。按明确 AdditionalBase 注册复用既有入场/房间/战斗/拾取/结算/退出阶段；目录中其他未迁移条目仍未开放。专项原/Native 从Lv4实际拒绝、Lv5实际实际入场，物理 world UPDATE trigger 阻止首次入场并保留资金/疲劳，再成功入场，实际8步路径包括重访、63次击杀、实际掉落拾取与回执重复、C46/C71与重复、C42返回原入口；仅基础无任务路线，不能计全部剧情或其他副本完成。

## 地牢7基础路线第三条扩展
原 Source metadata Actions 52114031190，artifact 17978106254 ZIP SHA256 f5be1544f7aa0683a74c6dc227ec2c4a1135397ea371cf20f0bbfad1740bd3eb 已实际下载验证；原目录/地牢5/地牢6全部哈希不变。ordinary7-source-catalog.json SHA256 b384e326e1c9f754cbd0fdc6371a15df65784e5ae35afd10a2c10e53759b521d。源7房52怪Lv13，357装备、6 stack、6世界材料，4独立卡来源、2书来源（boss15同时有独立掉落和书，两次独立判定）。Gate2；Lv11、固定Normal、入场疲劳1；右侧起点向左上boss，必经不同分支重访。以原始文件直接注册 AdditionalBase，复用既有全部阶段，无其他目录玩法解锁。验收使用Lv10拒绝、Lv11真实入场，独立真实 SQL world trigger 先拒绝入场并随后重试、再拒绝一个实际随机掉落的首次 C43 并保留地面与完整资产/回执，之后同键重试和再次重复；其余实际全房逐杀、拾取、结算、免费翻牌、退出原落点。仍仅普通3/5/6/7基础路线。

## 地牢8基础路线第四条扩展
原 Source metadata Actions 52115674015，artifact 17977779847 ZIP SHA256 cf3abc39d82ba0e3b6d102e087dcab256183d538e9daf823cd3251ae35831d2f，实际下载验证；原目录与地牢5/6/7原始哈希均不变。ordinary8-source-catalog.json SHA256 79572c1b0e4e36dbfee201a1774ff99562f5e94ca7336d6328582dc3c5e18011。源7房61怪Lv15，422装备、8 stack、6世界材料、3独立卡/2书来源（boss22有两独立判定）。Gate2；最低13级、固定Normal、入场1疲劳。原布局从左中出发经支间重访到右上boss；登记唯一 AdditionalBase，沿用原阶段。实际Lv12拒绝、Lv13入场与真实SQL失败重试、全房逐杀、实际拾取和重复、C46/69/70翻牌准备；C71首次资产SQL失败要求原35字节拒绝、冻结奖和角色/文档不变，随后同tile成功只授予一次、回原落点。额外从原实际61个placement分别导出min/max/seeded的完整原掉落provider调用和结构化结果，Rust逐调用重放而非把Source wire当生产掉落。只新增地牢8基础无剧情路线，未开放其他目录。
