# 原版纹章独立袋位候选合同（纯领域）

C# 基线 c3fa367cb9f25b3f7836e6bc7d680f3e50f6969e：
- GiftCatalog.cs 的 IsNativeCharm 同时匹配精确13项 ID 与冻结原版 [charm] 数据（blob 85d27f655305ac0a6df5e125f9c9ec049db27896）。tests/NativeCharmBagRegression 直接读取该资源，核对没有旁邻编号；CategoryRange=(9,64)，BagRange基础9..40，三次8格扩展，快捷3..8，独立实例而非堆叠，不提供合法穿戴部位或分解。
- C# 原回归核对同模板两件的槽交换与空格移动，锁、过期目标身份、非法数量/槽拒绝，实例附带耐久/强化/附魔/变化属性随实例转移。本 Rust 尚无真实装备属性持久模型，不能默认零或从缺字段推断无记录。
- 当前 RepairCatalog 13项最大耐久100（equipment-repair.json blob e6ef26aedf248f5636f71d56974bfbac132f304e），但本切片不实现耐久/修理。

独立 CharmBagProjection 仅描述明确可信的合成槽投影，以现有 NativeSlotIdentity/NativeMoveRequest 表示实例。其他类型占位只作为阻挡；未知记录或有未支持记录的实例移动失败。整件交换不改变数量、编号、序号、锁或其他项；不暴露 C19、不注册 NativeBagState 白名单、不增加网络、真实装备发放、穿戴、分解或存储路径。现有 C19/原生袋/称号路径仍拒这些 ID，这是一份领域候选，不是已完成玩家功能。

```sh
cargo test -p dof100-domain --test native_charm --locked
```
