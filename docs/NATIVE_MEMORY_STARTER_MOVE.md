# 原版初始装备穿脱：实际 Memory 角色事务

依赖已验证 NATIVE_STARTER_MOVE 与实际 MemoryNativeBirthRepository，C#同版装备穿脱原规则见 NATIVE_STARTER_MOVE.md。真实初建一次从已校验出生ledger生成唯一当前 live_starter 状态；items() 不可变出生历史，不是当前背包或第二可写权威。NRB1 仍仅角色revision0，装备移动后即使穿回原位也因revision>0不能按出生存档编码。

可信 host 从实际 realm/owner/id/current role revision 请求 repo-issued sealed 选角观察；事务同一个 RwLock 重验repo引用、realm/owner/id、完整当前角色快照以及原生实例/模板/位置和独立asset revision，调用已验证纯 NativeStarterMoveState.apply 到实际live clone，一次发布角色/world/asset revision 各+1，其他状态全保留。教程仅改角色/world revision，不能把两者误等同；旧选角即使asset revision没变也拒绝。真实 Memory receipt 只在实际发布之后生成，不代表 C19 ACK 或File/MySQL持久化。保持出生profile、教程标志、raw quest ledger、钱包与其版本、roster与其版本、ID分配、6实例ID/属性/耐久和next不变。

支持原版六件初始装备脱至空格或穿回正确空穿戴格，明确快捷格3..8、普通装备9..40以及自动首空未锁9..40；错误owner/repo/角色/位置/实例/目标/旧版/并发/溢出不写。原纯领域回归已验证已知内部锁与0耐久保留；此新生Memory角色没有独立的锁设定或战斗耐久写入口，因此不伪造这类当前角色数据；仍调用相同锁校验。尚无任意装备、属性/附魔、非空交换、扩容、旧角色迁移、C19网络或真实账号；内存仓储重启不可恢复。
