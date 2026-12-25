# 普通早期剧情/NPC ACK34 只读形状

参考 C# dev74ae40cd，GameServer.QuestRewards.cs blob1da3cff4755d1e1ee5e2d3bffed0614d966e4b7d
L108–129：class1/op34 普通成功 [1,id u16,0,result.Experience u32,0,0,0]，专家、
宠物及觉醒有其它尾部；L203明示日志中的经验字段就是 result.Experience。
真实 run51739917156/job159948199035 共158 PASS：原任务3145 XP1668 goldDelta0
和NPC4873 XP618 goldDelta101，均 ACK34 body11；原未满足条件和重复提交 ACK34 body3，
普通分支源 Fail(7)。请求源 fixture bc31ab948cae83b0f6b8f50d3d47dd47b09c3231
L226–232 no choice=FFFF。测试精确的11B由源和真实日志值推导，非原始数据包捕获。

复用已有 C34 请求和显式普通提交结果观察，限定两个原版任务和无选择，单独只读核对
quest echo、XP、固定零尾与分类。拒绝错字段、未知结果及特殊尾。Fail7只形状，
不推断真实拒绝原因、提交结果或重试权限。不会计算/发放奖励、保存任务、生成/发送
ACK 或动态 N14/N342/N561。
