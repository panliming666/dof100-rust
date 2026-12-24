# 固定名称合成 Memory 角色初始装备移动

此功能只在已真实提交的 pinned synthetic realm mode 中使用现有 `MemoryNativeBirthRepository` 同一 writer lock，复用原版六件初始装备的既有纯移动规则。名称的固定 Linux .NET/ICU profile、canonical GB18030 raw 及角色身份不变；旧 ASCII mode/NRB1 一律不改，不允许新道具发放、未知装备、C19 wire、SQL/持久回执、真实账号或实际客户端。

`select_pinned_starter_role(realm, profile_id, owner, character, expected_role_revision)` 读取真实提交角色完整快照，封闭 `NativePinnedMemoryStarterSelection` 绑定本仓储。后续 `StarterMoveRequest.scope` 是实际独立 live asset revision + owner/role，不用角色版本替代。commit 检查同仓储、正确 scope/profile/realm/owner/role/current exact row，再在同 writer lock 的 staged role clone 只对 live starter authority 执行已证纯 move；world/role/asset revision 各+1，替换旧行核对后一并发布，从 actual publication 返回 typed `MemoryPinnedStarterMoveReceipt`。历史 birth ledger/profile、真实教程状态、live raw quest ledger、钱包/名册/角色 ID 高水位和其他角色不变；错误/冲突/溢出不发布。初始 NPB1 codec 只编码尚处于实际 birth rev0 的完整记录，移动后即使装备全部回到原位置也不能冒充 birth 快照。

专项测试：77 实际 pinned 出生角色的6件出穿往返、canonical CJK/非BMP角色名实际 movement/readback、错误位置/目标/锁定版本/owner/profile/mode/repository、教程先完成造成 role rev与asset rev分离后的正确 move、fresh NPB1 编码通过与真实改变状态拒绝，实际两线程只一次提交/溢出不写，其他状态守恒。ASCII 原测试及 codec 完全不改。
