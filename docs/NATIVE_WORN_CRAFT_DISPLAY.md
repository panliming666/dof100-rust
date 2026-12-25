# 原版普通穿戴打造三字段纯显示

原 C# a6910295，`Packets.cs` 95d9ca89 L11400 原普通穿戴展示，仅 craft 记录匹配当前物品时覆盖三个数值：Upgrade 原 U8；Type>=128 时标记为128且 Value display0，否则 Type 与 Value 直接为U8/U16。`CharStore.EquipmentCraft.cs` ed29689c 原 CraftState.Item 为 long，Type/Value/Upgrade 为 int。本模块仅用明确观察当前模板ID、原模板三字段、完整当前行 metadata (KnownAbsent/Recorded)；明确foreign记录/absence保留原模板，matching则按原显示。未知拒；负Type，负/超过U8 Upgrade，负/超过U16的可见Value拒绝，不模拟 unchecked 截断。Type>=128 的隐藏原Value不解释：返回0并保留输入原值。不猜任何 Type 实际含义、品质或其他打造属性。

只有描述性展示值，无实际打造、强化、装备许可、扣费、奖励、状态、真实角色、DB/网络/客户端或消息。不会改变已有品质/耐久显示或实际持久化模块。

测试 `cargo test -p dof100-domain --test native_worn_craft_display --locked`：matching/foreign/absence、127/128与宽值、隐藏字段不泄露为可见值、非法和未知。
