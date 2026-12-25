# 原版时装期限只读显示

源 C# `Packets.cs` 95d9ca89 L11723–11741 AvatarExpiry，`CharStore.cs` 471481ee L2023 明确合法 period1..3：1为7天，2为30天（原switch default分支），3永久显示(0,0)。临时到期时间 purchasedAt + days *86400；到期<=now 则原 remaining显示 u32::MAX，否则 min(expiry-now, i32::MAX)，绝对expiresAt为u32。仅使用明确已观察period和两个Unix秒数，连永久也要求显式已知时间；负/未知/非法period拒，临时算术溢出或原绝对显示u32宽度溢出拒而非unchecked截断。不将这两项显示值用于替代实际时间、可用性或账户状态。

范围仅原展示数字，不构造消息，不修改时间、不实际购买续期、禁止使用或移除、装备变化、角色授权、状态、DB/网络/客户端，不声称联调真实。

测试 `cargo test -p dof100-domain --test native_avatar_period_display --locked`：7/30天边界、明确永久、原过期标记、剩余饱和、绝对宽度溢出、未知和非法。
