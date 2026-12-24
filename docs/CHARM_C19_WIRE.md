# 原版纹章 C19 同背包离线提交和主背包规划

C# 固定 `57de1c829bbfd0afaaf9f5be7b69d5b619ecd869`，GameServer.cs blob ae219330 的 MoveRearrangeItemspace：0→0 原模板位置核验、个体物品整件互换，moveCount 0或1，原目标有物品回moveValue=0，否则回原moveCount。提交成功后 MoveItemspaceAck、主背包 N13；Packets.cs95d9ca8 的 ItemMain13Town 直接调用 ItemMain13。这里仅接已证13种原生纹章的独立实例同袋交换。

- 已独立可信宿主核实当前所选角色的账号/角色/版本；原始0→0 C19 两槽、模板与数量必须逐项匹配完整可信 NativeMoveRequest；客户端模板/actor不能代替实例和身份。外部装备/技能切换记录必须由已有 NativeCharmService 独立验证确证不存在，未知拒绝。
- 原有真实 CAS 成功后，校验返回的完整两槽独立实例确为原身份互换、版本递增且与保存状态相同，才形成不可直接构造的 CommittedCharmC19 及实际 ACK。未知提交不返回成功/失败ACK、不重试，通用 C19 对纹章拒绝保持。
- 同次真实提交主背包 N13 规划共享内部全部钱包及槽身份验证；真实wallet1、143B属性仍需可信来源，不默认零或推测，未知/版本/实例错误拒绝。无真实网络、额外N2、穿戴、属性修改或完整客户端支持。

本草稿新增5项合成回归，待格式、编译和实际验证。
