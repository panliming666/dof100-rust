# 原版 Legacy 网吧领取状态 N1505 / N1627 / N1740 准备体

仅当前已观察的 Legacy(2,false)，同一实际账号、当前角色、已确认当前疲劳日下的 **账号登录领取标记** 与 **本角色有效租赁领取标记**。此接口不读取、修复、默认生成或清除任何日记录，不发物品、不修改领取资格、不选角及发送任何消息。账号、角色和当前日 ordinal 仅为 host 可信观察交叉匹配，不是认证凭证或 wire 字段。

- C# 同版375259e `PremiumContracts.cs` blob16615aa23db99d2357475d3aabb39054b7a05a50 L97–112：N1755/有效契约变化后，N1505=4零+noLogin（无奖励等级或账号 Login 已领），N1627=noRental（非Epic/无角色/当前角色 Rented），N1740=Epic。首期 Legacy room2/no diamond 已明确 HasRewardGrade、Epic 为真，所以两个领取位是实际各自领取观察，N1740=1，不从网吧等级推未领。
- `CharStore.PcRoom.cs` blob859d6a95f5a32593be8c0e17c830c1a23092e9b5 L14–20：账号旧 Box=true 通过真实 Rented 规则使有效租赁标记为真；L49–80 当前日读取、L83–104原版领取事务。Rust wire 只接实际业务观察后的 effective rented 值，不重算旧Box、重置日期或采用 C# 读取失败时的保守状态冒充真实记录。未知/stale/future day或不同账号、角色、其他grade拒；本机可信时钟范围沿用闭合 native fatigue/birth（日序数0..2932896）。
- 实际合成 MySQL [51716557836](https://github.com/panliming666/dof100/actions/runs/51716557836) job159872911173，CRC/ISIZE通过的两份 job9/job10 entry gzip 零基 idx85/86/87，均为 N1505 `0000000000`、N1627 `00`、N1740 `01`，两份 literal golden。额外 synthetic 领取后组合仅检验原版 source 布局，不伪称实际领取后帧已捕获。
- 原 N1755 Legacy 已独立支持，不重复；C1542/C1629 实际日领取、奖励发放、更新背包、真实原客户端及完整入场仍另验。
