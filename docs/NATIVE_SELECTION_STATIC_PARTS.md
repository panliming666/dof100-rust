# 原版 C4 初始消息片段准备（不是完整选角或发布）

C# `GameServer.cs` blob fff019e613877f2e8685aba2bfe3f4895bd3b800 L744–787，`S100LogBytes.cs` blob6ca7414e8de5ba1aaa574b719c44a0277d1876b6 L348–372。只保留实际原版 SelectBurst 之中固定消息的相对顺序，**不是连续或完整批次**。全部 class0，不产生帧或发包。

| 固定片段 | 真实字节 |
|---|---|
| N402 | 00 |
| N397 | 原固定1366B，89个有界原始记录 |
| N1372 | 72零 |
| N344 ×5 | 11B (offset3依次0..4，其余0) |
| N1585 | 14B，offset1=2、8=1，其余0 |
| N362 | 3零 |
| N105 | 00 |
| N345 | 20零 |

N397 仅从明确原源文件十六进制常量抽取，SHA256 `d7192782b4b2e00cfe66154880590f8b006fcf4a9b1504b08cafbe46d1b1615a`、CRC32 649c707e、1366B。逐条验证 count u16=89、每记录 u16 顺序索引/u16不推断语义的numeric code/u32长度/原始字节，该结构完全消费已知字节。不解释文本记录的用途、不按职业凭空构造、不从外部资源取内容；测试检查全部记录边界、独立源CRC及首末字节。

动态消息形状（不是实际读取或通知）：
- N426：`CharStore.InformNotices.cs` blob d9d5e866fe6ec8d9f5984419e090242c14e9c29f L6–21，当前角色实际 `inform_notice_2nd` 完整集合，原范围0..254、distinct sorted，U8 count+ids。Rust API要求明确已经按原实际角色状态观察的有效输入；无观察为None，拒绝；Some(empty)明确已知空才允许。有效输入去重排序，非法ID不静默吞掉。
- N715：`CharStore.Cutscenes.cs` blob 4e4c864260eba5cf62269b83386e38dcdf55859f L65–98，当前**账号**实际 tutorial flags 完整集合，原范围0..15、distinct sorted，同样U8 count+ids。不能从角色tutorial_finished、角色等级或出生历史推断。
- N36：原有 Rust `ServerBody::Fatigue` 已经支持 C# `Packets.Fatigue`（10B used/limit LE+6零）。本次不增加第二个编码器，不从出生疲劳/另一个角色仓库推断当前值，也不假设日刷新无需实际提交。

实际 C4 成功后的原顺序为 NormalizeAvatarOptions、RefreshDailyFatigue（真实日期变化可能产生额外N36）、活动108、角色options、职业计数N1141；N402、N426、N397、N1372、N715；watcher2086、Devil状态、邮件提醒、dungeon counts、N36；N344×5、N1585、N362、动态channel N1、N105、实际角色userinfo N2 mode1/selected549（不同于名单N2）、N345；真实任务561/342、N1370 level、N21可用列表、N124 complete；随后城镇及就绪全批。角色/账号完整flag权威、同一现行native角色live疲劳及日事务等尚需实现，并且必须先核权威共享邮件/活动/副本文档及当前账号、角色、名单版本、online独占等前置。不用已准备片段当真实C4成功/N124/TownReady，不代理真实客户端、权限或网络。
