# 原版新角色未提交创建候选

在已经实际通过CI的原版名册分配、静态初始档案以及本地装备实例账本之上，组合单一不可任意拼装的 native birth candidate。仅支持明确可信的封闭 ASCII 合成 realm。由同一个 realm view/caller/request/可信时间样本生成 allocation、profile 和 items；保存原始请求，私有字段及只读 getters；不存在接受任意 profile、ledger、角色ID/slot 的公共构造器或 restore。

验证 realm/owner/原始名字/规范化职业和分支/所提议ID与名册index/双方版本增量，装备实例由同一 profile 的完整starter计划产生并再验证。重校验必须使用完全相同请求、调用者以及当下可信名册，重新复算原版本资格和全部 allocation，旧版本或同版异常变化的ID/slot明确拒绝。不能把当前计划当成名字预约、账户授权、真实提交或可复用回执。纯规划不改变任何真实/合成角色或现有名册。

初始 raw accepted/completed 只源自这份 fresh profile，不复制额外原版任务账本，不推断既有V1–5。六件原版穿戴装备的本地ID来自 NativeBirthItemLedger（1…6，next7，均角色范围，不是客户端实例号）。

原版 C# `57de1c829bbfd0afaaf9f5be7b69d5b619ecd869` 的 CharStore.cs `a18d884c9a224753b3c6bc0590763603508033bf` CreateCharacter / StageAccountCera：新角色继承真实账号钱包，不增加余额。现Rust没有该账号 Cera 钱包的可信观察接口；gold_wallet、角色gold、AccountCargo不是Cera。候选明确标记 ExistingAccountWalletNotObserved，绝不默认0或把外部数字/布尔当已授权账户。因此本轮只产出 NativeBirthCandidate，不产出已提交 NativeRoleRecord；未来须单独真实账户Cera观察、同一锁/事务的realm/account版本校验、原子角色/名册/allocator/余额事实写入与验证。现有 Character/V1–5 完全不变，未连接任何客户端或真实账户。

测试计划：77规范职业分支/2个别名、970技能和六件装备实例/初始任务一致、重校验/错请求/跨owner/realm/版本、同版ID/slot异常变化、名字占用、未知账号、编号耗尽、非法时间/职业、内部profile/ledger交叉拼接拒绝、合成角色不变。实际联合CI尚待运行。
