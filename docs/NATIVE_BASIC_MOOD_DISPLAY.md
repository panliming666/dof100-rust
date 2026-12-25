# 原版基础心情显示纯转换

C# `CharStore.Mood.cs` 3ee7ab79 的 IsBasicMood / BasicMood 原读取只接受 mood_id 为数字、ushort且0..9。原注释明确0是清空效果的值，1..9为基础项；`GameServer.Mood.cs` 669f9701 的原展示读值使用 CharStore.BasicMood。这里不构造消息，仅复制明确已观察的合法raw编号为显示值。原C#缺失或不合法字段会fallback 0；本闭合观察明确未知拒绝，不把未观察或扩展ID当0，也不猜测任何可解锁扩展心情。明确已观察0才展示0。

不处理选择、状态写入、发放或解锁、标题/活动/其他来源资格、真实角色/认证/权限、DB/网络/客户端；不声称原客户端已验证。

测试 `cargo test -p dof100-domain --test native_basic_mood_display --locked`：原0..9穷举，其余ushort及非法宽度、缺失观测拒绝。
