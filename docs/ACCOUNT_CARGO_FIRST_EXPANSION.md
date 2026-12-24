# C306 原版首次金币扩容：核心合成合同（第一阶段）

C# 当前 panliming666/dof100 固定 2dfa51feb9b0e652cb99c7c257d37d59b8c93850，`CharStore.AccountCargo.cs` blob182dd621a61ec403cb91091cbd71dd4adebe99ff：UpgradeAccountCargo 对容量1收2000000金币→8；共享底层要求等级≥60、实际GetGold/GetCera非负且足够支付（首次不收点券和材料），金币是原signed Int32；请求须 CurrentPlayer、Town、空 body，原失败Fail20，成功[1]随后实际主袋/账号货仓 N13。GameServer.cs ae219330f8767ab658627f76c9e29be1e308c043 分派306；AccountCargoBody保留原Gold/Items，只改容量。16→24、24→32的4000材料扩容、8→16点券销售，以及原仓库内容/金币/点券、真实客户端请求与N13发送都不在本切片。

## 模型/事务

原 C305 旧 `restore_known` 仍严格0/1，内部显式已知状态0/1/8；只有新的 `restore_known_with_first_expansion` 可接8。未知（缺记录）仍未知；其他容量一概拒绝。C305在8依旧AlreadyOpened，不把它退回1。本次仅新独立C306 plan+trait，角色owner、账号owner、ID、双版本、原版等级、已知容量1、2m金币与signed Int32范围全校验。Memory 与原开通一样角色表→账号头双锁，两个候选验证完成后同时替换，两个版本各增1。原C305 trait/调用者行为保留。

可信应用层 current selected Town、独立 caller、预期两版本和实际 Cera 非负/不变证据必须匹配。当前只有自建合成 fixture 能独立确认该条件，缺失/未知拒绝。没有Cera字段、余额推断或任何点券变化。只实际仓储提交成功且回执同owner/id/rev+1/cap8才返回私有构造凭据；不重试未知提交，不推测账号仓库金币/内容，不输出完整N13/真实C306协议。

普通测试：0/1/8模型、旧恢复 strict、原开通后首次扩容、跨账号/角色、金币/等级/版本/容量失败、原生槽与任务疲劳不变、双方版本溢出、同账号两角色并发只能一次扣2m、可信上下文/未知或伪造Cera证据及提交应答模拟。不连接数据库，编译/测试待统一 CI。

## 候选后续 v3 schema 及迁移边界（未实现，需单独批准）

旧 v1/v2 schema、配置入口、decoder 和 fixture 不应修改；新增显式 fresh v3 schema version3（capacity CHECK IN(0,1,8)）、随机独立 marker/socket/user、原最小运行时权限。角色 V4 编解码不变；v3可兼容旧已知0/1且可执行C305，但容量8只可由v3识别，不可直接降级。v1缺头不自动创建，v2首次扩容预I/O拒绝，各版本不能互相打开。待批准后只测试新的隔离v3 fixture，账号→角色的SQL主键锁顺序、双 CAS UPDATE各恰一行、单实际 COMMIT才返回；任一已知失败回滚，不明提交不重放。没有运行时DDL或自动检测/变更旧表。

如未来确需迁移，不做 in-place ALTER（MySQL DDL不可依赖事务回滚）：关闭写入后源一致性备份；离线逐角色快照CRC、ID、owner、rev、规则代数与目录校验，v2旧0/1账号头保留原account/rev/cap，v1仍无账号头；任何未知数据/重复/不一致拒绝。只在新隔离v3服务器以明确离线管理员权限导入，原V4字节及全部角色/账号revision不变，源绝不写，复制manifest的数量与逐行hash回验；切换之前拒绝运行时写，失败则丢弃新库。切换后出现容量8或其它已提交新写入不可把旧v2视作自动回滚，不得截断或强改已提交状态。应停止并协调备份恢复/差额；此次既无迁移实现也未执行任何实际迁移。
