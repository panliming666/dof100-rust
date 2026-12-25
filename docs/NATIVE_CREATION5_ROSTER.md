# C5 与原版 N2 同次已提交普通名单

原版固定证据：Packets.cs 95d9ca89daff35a5d07bf647985a7ee5d35be17d L10920（Roster）/L10871（实际54936 GB18030，而非CP936），GameServer.cs fff019e613877f2e8685aba2bfe3f4895bd3b800 SendRosterAsync 先活动转换再发名单；AppConfig.cs 7889bcb83c72d5ae6ad3fc8ea00229233cddf6bf L47–51 实际配置32→50其它0..50；CharStore.MedalDaphne.cs a31087ba38b5d2a05c56394229adecc69ed2d09f L25–30 仅过滤隐藏MOD勋章；CharStore.cs a18d884c9a224753b3c6bc0590763603508033bf L719–743、796–827 实际已穿装备槽映射并除过期装备，非背包/出生默认补装。

闭合普通无活动 pinned Memory 仅有现态 Lv1/Lv2、固定未觉醒职业、原六件初始装备可移动；未知扩展、隐藏MOD、期限、其它装备及真实账户不在支持范围。原始六件模板 ID、位置和当前实际状态不由客户端提供。每次真实创建在同一 write lock 的 staged realm 内生成完整名单快照：实际账号和配置、版本、按当前角色 slot 升序的身份/名称/成长等级/实际穿戴，按 actor slot 升序；任何不符合已证范围的投影中止发布。成功 C5 的名单索引与 N2 row index 来自同一密封回执，后续读取其它角色或在提交后重新查询均不允许。前一次 C5 bridge 的部分响应限制由本次闭合范围解除，其他 SendRosterAsync 通知仍未支持。真实网络、认证、SQL adapter、通用存档均不在此切片。

来源给定 N2 头15B、每行装备25B、固定尾68B、全表尾10B；原常量零是明确已证布局，并非未知装备属性默认值。不是完整客户端联通。
