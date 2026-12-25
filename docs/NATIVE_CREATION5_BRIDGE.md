# C5 原版创建角色：已知离线响应链

固定证据：C# `GameServer.cs` blob `fff019e613877f2e8685aba2bfe3f4895bd3b800` C5 handler；`CharStore.Branch.cs` `1ee7c34bd017954ea3dd9687c9c6732c535151fe`；`CharStore.cs` `a18d884c9a224753b3c6bc0590763603508033bf`；`Packets.cs` `95d9ca89daff35a5d07bf647985a7ee5d35be17d`。独立可信 synthetic host 已完成权限判定并处于选角边界，私有仓库同一 scoped pinned realm 观察只是版本化选角快照，不是登录或认证凭证。

* 请求为 job(u8)、名称长度(u32 LE)、严格原 pinned GB18030 1–12 字节，以及 8/12 字节尾部（2/6 个零、FF00、u32 LE 支系 0..5）。job9/10 支系1正规化为0；其余职业合法支系由现有77项原版出生表认定。
* 使用已有真实 Memory pinned birth plan/commit，完整角色、技能、原装备、实例、账号索引、全局名称和单一 Cera 钱包由同一既有锁发布。上下文绑定 repo/realm/owner/profile/roster/world/wallet；不接受客户端提供的归属、钱包、角色 ID。成功只从实际密封提交回执产生。已知非法请求/重复名/满列表/ID耗尽对应 00 14 00；陈旧或未知钱包/配置/时钟/仓储错误保持typed error，不伪造失败或成功。成功 body 为 01 + 实际列表索引u16 LE + 名称字节长度u32 LE + canonical原名。
* 仅返回 C5 ACK body 与实际提交的完整 typed account roster receipt；尚无 N2。原 `Packets.Roster` 需要真实完整角色同版本读取、实际容量、实时成长与装备 actor 投影；不得将仅身份列表冒充完整 N2，也不生成其他后序通知。无实际客户端、连接、登录、SQL、网络或真实账户。现有 pinned name oracle 和 Memory 权限边界保持不变。
