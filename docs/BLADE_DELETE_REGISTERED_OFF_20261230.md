# 活动关闭后的历史成长报名：最后一个F-020限定边界

固定原fd72，基于已交付435/PRD437的正式dev8872bab82f3e831acfe49d062bd20ab01c8ff128。此后转F-117普通选择礼包，不继续扩展F-020变体。

原源准备没有直接写报名资格：隔离账号经真实HTTP入口函数、C585/C8，在原ActivityControl.Update明确打开2107后，实际C681发送[368,1,0,0]成功报名；原绑定落盘恰一次。随后活动仍开时实际C6被拒、全物理世界零变化。再通过原操作员开关关闭活动、结束准备连接，以同一原store的新GameServer取得主验收流的稳定peer编号。

主验收只有3条C6：闭活动下删除已登记角色成功、重复拒绝、外账号身份拒绝。Source原始报名记录删除后保留，完整21帧、全部world/revision、账号、物理角色raw/metadata及文档均与Native一致。原C681和活动打开拒删只用于证明输入历史，没有冒称Native已有C681报名或活动打开完整业务。

未修Native在第一条C6实际返回失败，因为之前对账号BladeSong记录无条件阻止。修复仅从可信services.activity_file.is_none()取得已支持的固定关闭活动上下文，并在同一删除计划中跳过该已关闭活动的报名限制。该布尔值不是客户端字段，未启用活动或增加报名入口。配置了操作员文件的环境仍保留原独立注册保护；旧legacy blade_song标记、记录/物理等级双门、公会、身份、在线、原串和固定材料隐藏版本保护保持。

原保守plan_removal测试入口保留cfg(test)，其已有账号报名禁删断言未减；两条原保护纯回归通过。Native已强核输入历史CharId确实落盘及每条操作后报名记录保持原值。

## 固定证据

原Source生产者65b92e3591，目录D:/dnf/rust-parity-audit/local-env/private-blade-delete-registered-off-fd72-runs/20261229232626550-b0afcb60/blade-delete-registered-off-fd72：

- source.json SHA256 b33032b66ea40738a611ec4718a8abd4d21e658d75140fdb7d2563d0fb0da8c9。
- synthetic-replay.json SHA256 f2eb7b742f00790b98a78e48d1c783408cdddd1deb48a58ad2abe35aa4e608b2；含合成凭据，保持私有。
- Source217原API不重标为Host；主验收原3条C6及Native21帧有独立标记。

合入8872后测试head9e04c66c471003ea9096f5af91dc85316edbfa71，summary在private-blade-delete-registered-off-fd72-runs/20261229233338246-4d683b96/summary.json，passed/ResourcesCleaned=true。局部strictClippy通过。旧原33、转换失败5、删除存储2的Source未重新生成。

runner suite blade-delete-registered-off-fd72；两个exact与既有Blade suite一致，夹具RegisteredClosed=true严格选择此限定分支。CI rust-native-blade-delete-registered-off-fd72.yml，精确候选分支feat/prd-blade-delete-registered-off-candidate-20261230。

此项不是活动打开、配置文件热切换、典藏额外绑定、多在线删除或完整F-020卡的证明。
