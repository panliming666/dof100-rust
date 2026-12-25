# 原版 C5 合成 SQL 应用桥接

本模块仅在已有 schema9 一次性隔离 MySQL Unix socket 仓储中运行。使用当前确认固定名称 profile、实际数据库角色列表和账户/钱包观察。可信主机必须先独立授权 caller 与合成角色列表边界；仓储签发的私有选择仅在同一实例有效，检查当前 world/account/roster/wallet 整体观察未过期。**不是登录认证、监听或真实用户服务。**

共用 server 的纯原版 C5 请求结构和 N2 投影函数，不重复协议，也不将纯输入或投影当作成功证据。合法名字与职业、实际锁定候选计划，使用原有 `MysqlPinnedSkillRepository::commit_birth` 核验候选和钱包、真实 INSERT/CAS、同一事务完整当前列表回读，实际 COMMIT 成功后才将真正 SQL 回执和协议回复组成 `CommittedMysqlNativeCreation5`。已知非法输入或原始准入拒绝返回 Rejected20；过期选择、存储异常、提交结果不确定、提交后不一致均为错误，不构造成功或普通拒绝，不自动重试。旧数据库结构、权限、账号、NPL3 与 Memory API 不改。无实际网络 ACK 发送。

沿用当前 schema9 真实合约及重启测试入口，不新增数据库 schema 或 fixture。实际原版 CJK job9/非BMP job10 两种 C5 请求形态和原始 branch1 alias→0，真实单行角色创建/ACK索引与原始名字、编码 N2 全量字节。已有 Lv2 同账号角色把武器移入背包，再通过 C5 创建另一个角色，回执同事务 N2 含真实当前等级和仅穿戴5件；独立读取与创建并发仅允许完整前/后状态。实际错误 owner/repo/非法输入/名字重复/过期/非法可信时间与原有直接错钱包和回滚路径不变。重启读真实提交角色（不恢复客户端授权）。等待实际联合 CI，不预称通过。
