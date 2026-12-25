# 原版穿戴装备品质只读显示

C# `Packets.cs` 95d9ca89 L11378–11403 原普通穿戴展示首先复制模板；只有实际当前穿戴行的 craft 记录存在、c.Item 与当前item模板一致且 c.Quality>0 才覆盖模板质量值。原 `CharStore.EquipmentCraft.cs` ed29689c 的 CraftState.Item 为 long、Quality 为 uint。Rust只观察显式原模板ID与实际原模板quality、完整已观察的该穿戴行 craft metadata (KnownAbsent/Recorded)，返回描述性的原值/显示值及来源。匹配记录quality=0、完整明确缺记录或观察到的foreign旧记录均保留原模板值，不猜品质等级、稀有度或默认模板数值；未知字段拒绝。匹配非零只改变返回的显示值，原输入不变。

不读取或推断实际角色和当前装备，不生成原模板、记录或实际品质，不执行装备变化、品级调整、授权、扣费、任务、DB、网络或任何消息。合成测试不代表实际客户端验证。

测试 `cargo test -p dof100-domain --test native_worn_quality_display --locked`：matching/foreign/zero/absent/unknown边界、u32宽值与原观察数据保留。
