# 原版魔法封印属性只读显示形状

源 C# `CharStore.cs` 471481ee L1319–1365 GetUnsealed/ReadByteArray：已有记录count必须1..3、ids/w1/w2 三数组长度各恰等于count；`Packets.cs` 95d9ca89 L11228–11283 原显示对这三数组按同一索引读取。这里只接受完整已观测的既存显示记录，KnownAbsent只表示无展示覆盖，并非封印状态权威；未知、非法count、缺/过长数组、负值或超过原byte宽度拒绝（不模拟C# unchecked cast），原始顺序保持，id与两组weight作为三个原数字，不解释含义或计算属性收益。

不查原背包、canonical/legacy槽键或真实角色/装备，不生成marker、网络消息、客户端数据，不实际解封、选择属性、费用、授权、状态修改、奖励、DB/网络。合成测试不等于真实客户端验证。

测试 `cargo test -p dof100-domain --test native_seal_display --locked`：1/2/3条原结构和对应顺序、0/255原数值宽度、明确无记录与未知、三数组非法shape/value拒绝。
