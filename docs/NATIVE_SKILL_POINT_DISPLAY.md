# 原版 SP 面板显示纯转换

C# `CharStore.GmPanelRole.cs` 32b845b8 原 PanelSp=Clamp(TotalSpForLevel(level)+实际signed SP bonus,0,65535)。`CharStore.cs` 471481ee 原 GetSpSpent 对实际可解出的 signed i64 数值取Max(0,raw)，AvailableSp 再取Max(0,PanelSp−spent)。Rust复用已核对 natural level SP 表，显式提供观察的signed bonus和spent；不解析角色、默认未知数据为0、生成新余额、修复存档或操作GM权限。原C#遇字段不存在时的提取缺省行为不是本纯观察的猜测许可，缺少观测拒绝；已观察的负数则如实按原公式 clamp。自然SP、panel、归一化spent、非负available独立，以描述性输出返回，不改变原始输入。

此模块只处理SP显示数字，不处理未独立核实的TP，不做实际技能学习或实际可消费/可授权额度，不访问角色/账号/DB/网络或构造实际消息。

测试 `cargo test -p dof100-domain --test native_skill_point_display --locked`：原自然级别与非零signed bonus/消耗组合、65535上限、极值、overspent、未知和非法级别均拒绝；源公式合成测试，不声称客户端联调。
