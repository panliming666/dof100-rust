# 原版普通剧情3145 免费翻牌退出观察

C# dev74ae40c，GameServer.AutomaticCards.cs blob9e1a61fee03572fe1111353fe679c2215c3c4fe2：
EncodeCardOwners 先1再八个牌位，每位 free owner、paid owner（255无新选择）、
paid kind（无则0）、可选16B paid payload、末尾0。SendCardOwnersAsync 实际发送
**class1/op71**，并非 N/class0；C42自动补翻也使用该消息。此处只观察 solo 单次
免费 owner，paid 全部无；不解释重复 reveal、paid 或动态物品金额。

GameServer.cs L6215–6221 尝试原版结算及补翻，L6256–6263回原入场位置，
L6310–6341 发送原版一组城镇/角色信息后 class1/op42 [1]。
真实 job9剧情3145 run51739917156/job159948199035 共158 PASS：
C46 后 XP6604→7972，free card 冻结尚未发放；重放C46无二次保存；
随后实际空C42，先N14 item、N14 gold，card-claimed char1 slot0 card1 items1
reason=exit，op71 body33，返回38/2 坐标1677/222，N23/N24 与其它通知，然后ACK42
body1；后续任务尚待手动完成。该次物品35903、金币1132是 C# 测试的实际抽样，
不能视为固定奖励。精确消息形状为源和真实日志字段/长度推导，并非原始 raw 抓包。

独立只读布局核对既有 C42 请求体观察、明确同角色/普通run/free owner 与实际
return position；描述性输入不是可信授权或实际保存回执。不得据此生成 ACK、
给奖励、更新库存/金币/邮件、发布消息或移动角色。未实现完整 C46 N35、邮件或
其它动态牌面。
