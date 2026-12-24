# 原版普通教程：实际 Memory 角色提交

依赖已合并的 native tutorial 领域及唯一 MemoryNativeBirthRepository。原始 C# CharStore.cs a18d884（L663 初建 false，L2538–2660 状态字段），SaveRosterRow L209–215，CharStore.MySql.cs ab53493，MySqlNativeStorage.cs 34f42bc L143–187 原版 MySQL world revision 事务。GameServer.cs fb9a1000 L406–424 保存角色完成，L4668–4674 普通教程无普通疲劳扣除，L6226–6250 原始普通回城坐标；已证教程boss范围见 NATIVE_TUTORIAL.md。

新 native committed role 持有独立真实初值 false 的 live tutorial_finished；immutable birth profile 保留出生原事实而非当前标志。仅同一实例 repository 从实际存在、对应 realm/owner/id/role revision、尚未完成的角色下发 sealed session，独立 trusted host 才能提供真实已加载地图和已结算死亡集合。状态机严查原地图/actor，直接 C42/C46 等客户端请求无权完成。每个 session 具独立内部 token（防相同run参数重复包装获取他人 receipt），本地观察revision不是角色存储revision。

在现有 realm RwLock 内重验同repo、realm/owner/id、原始完整角色快照、当前未完成、sealed settled candidate，checked role与world版本各+1，stage后一次发布；不改 roster revision、Cera余额/版本、next id、角色出生快照/装备/任务或疲劳。两同版并发仅一成功，未完成、未知、错属、旧版本、溢出无写。实际已发布的 Memory receipt（非旧纯合成store receipt）才可给该session一次原版正常返城计划38/0(1677,222)dir5；未提交/跨repo/session/重复拒绝。无真实地图切换或ACK。仅内存权威，进程重启不能恢复，File/MySQL持久化未实现，旧Character及V1–V5不动。真实身份、战斗、运行、网络及实际用户均不在此边界内。
