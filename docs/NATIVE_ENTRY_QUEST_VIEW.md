# 普通原版入场 N1370 / N21 / N124 准备体

同一已观察当前角色 ID、等级、完整实际有效可接任务列表（包括已接受的符合原规则者）。只编码三份原版消息体，不选角、不发布/声明完成、不发包、不判断任务资格/奖励、不读取或修改角色存档。

- C# oracle commit4fe29ced，`GameServer.cs` L780–784：SelectBurstAsync 先普通 story-digest1370=当前等级 U32LE，再 Packets.QuestList(current level, QuestCatalog.Available(...))，然后 select-complete124=实际当前角色 ID U32LE。Rust 如未获得完整可信观察必须拒，不能凭这三个体进入 Town。
- `Packets.cs` blob95d9ca89daff35a5d07bf647985a7ee5d35be17d L11163–11182，N21 外 U32LE payload 长，protobuf field1=21/field2=level/field3=level（必须重复，否则 client 丢包）/repeated field4 uint32 task ID。 `QuestCatalog.cs` blob74291da6512baf9be7bfac9447f6a397a1b5280f L247–267 的实际 Available 会做活动、职业/分支、已完成、已接受、前置、阵营、条件等过滤后 distinct/sorted。Rust wire 不重做规则，也不擅自排序、删除或添加ID。有效列表明确为空可以编码，未知拒绝；首期普通level1..100/role1..65535、任务 ID 正数 U32、有序唯一、帧上限保守资源边界。
- 实际独立 MySQL C# [51716557836](https://github.com/panliming666/dof100/actions/runs/51716557836) job159872911173 两份完整 gzip CRC/ISIZE 验证后取得零基 idx28/29/30。job9/job10 N1370均 `01000000`，N21均 `0900000008151001180120c918`（Lv1，唯一实际可接 ID3145），N124 分别 `01000000`、`02000000`。专项比较两次原始字节；额外合成上限/多ID/空列表检查不表示真实高等级目录。
- N561 现有独立活动任务进度接口不重复；N342 实际压缩完成任务表含阵营旗标，缺当前全量完成/压缩权威，本切片不实现。不能将源端命名 select-complete124 误当成功提示或发送许可。
