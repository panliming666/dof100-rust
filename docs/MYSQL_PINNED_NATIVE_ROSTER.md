# schema9 原版当前角色列表（合成 SQL）

在同一个 schema9 realm/owner 锁内读取和完整验证全部 NPL3 角色行，保留当前账号的已验证 live 状态。按已有真实 roster slot 顺序输出当前角色，包含固定 profile / owner / realm、world revision、roster revision、原版配置容量与真实行数。每行只包含实际 identity/name/job、当前合法原版 grow/level、当前 role revision 和六类 starter **现在穿戴**的 actor slot 与实际 template（只支持已核验的 NPL3 闭合模型；不从历史出生列表推断穿戴）。背包不投影；不增加任何未知装备或未证原版网络功能。

`MysqlPinnedSkillRepository::observe_native_roster` 是同一真实数据库事务得到的描述性快照，不是任意外部输入的授权，也不是网络包。实际出生回执 `live_roster()` 由同一写事务内完整锁定回读构造，实际 COMMIT 成功才返回，旧角色当前资料及新角色同一版本。读取不拆为一连串逐角色事务；不对其他账号披露角色列表，不改 schema、协议/应用层或真正登录。

现有隔离 schema9 合约与重启用例增加：空列表/配置容量，CJK/非 BMP 不同账号限定，已有 Lv2 技能角色当前真实武器迁至背包后新建同账号角色（旧角5件可见、新角6件可见，实际 ID 有间隔、角色显示仍按已知 slot），独立读取和出生事务并发仅接受完整前/后快照、错误钱包与过期候选不改变列表、实际 owner5 SQL 事务回滚及重启完整回读。保留原有合约和重启 marker；等待实际联合 CI，不预称通过。不执行删除、不伪造 slot gap 或客户端 N2/C5 ACK。
