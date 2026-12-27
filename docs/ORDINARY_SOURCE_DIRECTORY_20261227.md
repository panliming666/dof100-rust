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

## PRD 交付状态边界（以原需求第3节、F-043～046、D-007～009核对）
本目录的“通过”只指运行/图家族及列明用例，不将父级 ID 整体计完成。

| ID | 已有证据范围 | 完整 ID 仍缺 |
|---|---|---|
| D-007 | 普通3/5/6/7/8基础地图各自真实C16入口和费率；原门/地图目录导出；9号新增选择页无创建、重复C16、等级/零疲劳和真实SQL拒绝验证 | 全部原允许普通图、任务/剧情资格及各种难度、门票、次数与队伍；其他目录只读 |
| D-008 | 已实现base路线实际N29与源房间资源、全房清图、重访与未清门拒绝；9号新增迟到旧房actor和未加载完的kill验证 | 逐目录的剧情层、交互、传送门、各模式、非成员/组队同步与持有者迁移的真实端到端覆盖 |
| D-009 | 已实现base地图各源XP/奖励池、拾取、翻牌、退出、部分真实SQL回滚/重复；8号183组原随机抽样逐调用；9号继续165组与付费牌失败/重复 | 完整目录地牢的任务/活动事实、各类副本次数与奖励、不同队伍份额、全部失败/恢复/重登及图形客户端验证 |
| F-043 | ordinary3生产宿主的pre/post自动与空闲共享、实际失败延后5秒及重新领取、手动重复 | 全部对应原父路由（组队、剧情及特殊牌）、未选牌离线恢复等真入口覆盖 |
| F-044 | ordinary3满包预约/邮件文档/角色确认独立提交、两类真实SQL故障及重新登录、去重、邮件附件证据 | 不同奖励形状/多个待寄条目及独立采样、部分投递结点的真实生产全覆盖，其他父路由；邮件附件领取另专项 |
| F-045 | ordinary3完整基础战斗包装与各新base地图复用、现有专项逐帧/SQL时序 | 所有父级路由/命令/特殊后缀的逐帧、异常和状态覆盖 |
| F-046 | ordinary3回城C42、补领、旧Selected与称号保存失败分段组件及实际base地图原落点 | 全部父路由的双保存、发送中断、头部stale与143/1715/35/623最终外观链逐项真实宿主/重登验证 |

契约层面：X-002真实原生HTTP授权/TCP/MySQL在上述base路径实际验证；X-001/X-003/X-005/X-006/X-007/X-010的明确用例已验证，尚未覆盖整条父级范围（尤其非成员/并发及所有边界）；X-004有ordinary3原始CAS专项而非全地图；X-008有原Stage发送失败组件证据，不等于每图实际socket发送故障都验收；X-009只覆盖源实际剧情/Circulation目录集合与已登记地图资源；X-011为协议/存档行为证据，未作图形客户端实机结论。X-012/X-013的本分支专项门禁和工件关联由父级统一dev验收收口。任何待验项不默认通过。

## 地牢9基础路线第五条扩展
原 Source metadata Actions 52117195037，artifact 17979132692 ZIP SHA256 27fd7427ac157a2c39ddf2b830860ab1f17d0f897c30bd745f6b4e196a7c9485 实际下载核验；目录与5/6/7/8原始哈希不变。ordinary9-source-catalog.json SHA256 b77b59190533b47771ef9e99d80fc5daac8b4c330db3b817f7cdecf1b25690f4。Gate2最低8级，固定Normal、1疲劳，7房55怪Lv11，173装备、5 stack、6世界材料、4独立卡/1书来源；boss21同时有独立卡与书；所有原base placements皆非友方非特殊。只登记地图9无活动任务base。按原PRD D007条件专项增加实际C15两次选择页不创建运行/不写库、DungeonSelect及Dungeon内重复C16静默不重复扣费、Lv7与同服务日疲劳0拒绝；D008增加当前房加载前的击杀请求和迟到旧房actor静默不改状态；D009增加首次付费翻牌world SQL失败、原拒绝帧/资产保留并重试，扣4000并保存paid-card receipt、同tile重复不双领。实际55个placement的3种原随机tape共165组，核对实际provider调用次序与消耗。仍为逐图base子集，未开放其他目录或声称全部ID完成。
