# D-007 / D-008 / D-009 原版普通/剧情目录第一条扩展
C# 固定 68d38fbd5e2a26e6cbef6a500325a27299ddac1f。独立原源 metadata Actions 52109726242，artifact 17976691210，ZIP SHA256 d7daa2a7df522ca2c86942fd813411cf8fa34655bf8af82af90a45cd8d7e2988，已实际下载并校验。原始文件 SHA256:
- ordinary-source-directory.json: 5b7e5b1a8c8c56ed93550db6dae014e0ce42e072b9bb2875fb39fd03c31ab5bb
- ordinary5-source-catalog.json: 8abcc888e2a0304aebec38b6af582a17cde70436a4b59ac7fdd26066d9f8139e

目录来自源实际 SirocoQuestChain.Layouts（247 dungeon IDs、788 layouts）和 Circulation.Entries（9 IDs）的256并集，而非猜测的整数区间。每条保留真实入场 Door、source StoryDrop predicate、特殊/教程归类、原始 room coordinates/RoomAt resolution、boss、经验、剧情层坐标、费用规则。95 gate location 是源 StoryEntry.At 对 0..200城/0..100区的实际返回。目录不意味着全部可入场；原版部分特殊路线需要独立玩法，普通目录之外入口仍需专项核验。

地牢5 base route：原 Gate 2，Town 38/Area 2，最低等级3，固定普通难度，入场疲劳1；8房50怪，怪物等级6，192装备条目、3 stack条目、6世界材料条目、独立卡3619/3610/3620和boss9书池均由原运行元数据生成。普通3之外仅地牢5独立基础路线进入既有 stage服务，未开放剧情任务路线/其他目录地图。原版目录、独立 map5 基础 route、真实 TCP/MySQL 验收不能代替完整 D-007/008/009。
