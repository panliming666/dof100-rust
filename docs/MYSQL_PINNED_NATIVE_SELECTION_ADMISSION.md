# 原版 C4 普通选角前置：真实当前角色准入（合成 SQL）

当前 C# 57de1c 的 C4 调用在鉴权成功且当前 roster 有属主的角色时，才从至少两字节的 body 读取按当前列表排列的 U16 索引。接着仍必须真正准备共享文档状态、活动/频道规则、在线登记、装备/等级/剧情/任务恢复、Perks/疲劳、当前入场城镇与 SelectBurst/TownBurst；这些尚未由 schema9 NPL3 闭合状态全部提供。本模块只落实实际角色读取/作用域核验，不返回 C4 ACK，不标记 Selected、Town、在线，不产生权限代替。

具体仓储 `issue_ordinary_selection_list` 要求同实例已有可信主机签发的 SQL C5 列表边界选择，独立明确 host 普通频道 type22；不是原始客户端字段、认证接口或任意公有快照。一次 realm→owner 锁的当前数据库读取精确核对 account/roster/world/真实已知钱包、完整当前 NPL3 角色。返回私有 repo+token 绑定的本地列表凭证；`snapshot()` 只是描述性数据，不能构造凭证。

`observe_selection_admission` 在同一实际 SQL 仓储事务内再次获取完整当前作用域，比较全部当前列表和 NPL3 实值（不是仅 ID 或历史出生资料），检查账户、钱包、world、roster 版本及已发行索引，再返回私有只读准入证据，对应真实的当前角色和显示索引。过期快照、错 owner/repo、非普通频道、超出当前索引、未知钱包均拒绝。只读操作不改角色/世界/钱包/ID，无法持久化/复原旧凭证；未来仍需要真正共享文档/在线/状态权威，才能判断完整 C4 成功。实际 C# EntryState 9bba50b3、SoloPerks 08865620、TownResume 563b5a7c 均证实剩余当前状态不可由出生初值猜测。

沿用独立 schema9 实际合约及 mysqld 重启，两测试标志不变。不新增 schema/fixture/SQL权限/外部依赖。测试空列表、index 与真实 ID 不同、错 owner/实例/频道、独立 token、tutorial/XP 后旧列表拒绝、真实装备移动及建角后过期、owner5 真实 rollback 后仍可用原列表、最新两角色实际等级/装备/钱包、新进程新发行并真实持久读取。测试待联合 CI，不预称已通过。没有真实客户端或登录实现。
