# M5 A-005：原生未命中活动路由

固定 C# Source `68d38fbd5e2a26e6cbef6a500325a27299ddac1f`；Rust 基线 dev
`8b1fd53184feca002dfa28be22a372fc1ad9311f`。

## 生产实现

- C680 未命中的活动号回原始失败 19 + 4 字节活动 ID，短包 ID 为零。
- C681 未命中或未选角（但不抢先拦已独立处理的成长活动）返回原47字节失败表，
  仅回显 8~44 字节、4 对齐的请求后缀。
- C613 旧活动窗口、未选角 C614 返回原失败1；选角后的 C614 必须由 Jar 活动真实领取逻辑接管。
- 所有 Source 已识别活动 ID 明确保留给其实际实现，不能因为还未移植就伪造成未命中。
  原生宿主在共享旧 peer 所有权拒绝之后、业务分发之前调用本纯路由；不读取或变更进度、资产或活动账本。

## 验收边界

独立 `rust-native-activity-routing.yml` 在固定 Source 与候选 Rust SHA 运行真实
C# HTTP/TCP、真实 MySQL 初始角色、实际选角/名单返回，以及独立 Rust HTTP/TCP/MySQL。
Source 用 master off 和仅未知 ID 54321 on 两次真实会话覆盖原 fallback。两边每个请求验证
完整实际响应帧（会话独立序号仅按已验证的当前连接替换）及 SQL 账户/角色/world/documents
请求前后不变；Source 与 Rust 独立物理快照不相互冒充。期望 86 次 fallback（48 已选角、
38 名册），有短/错形、边界回显、重复及未选角旧窗，另断言所有已识别路径不能被 fallback 抢占。
Source 活动设置开关与未知 ID 可见性只作为 Source 样本条件，不宣称 Rust A-001～A-004
动态活动设置/显示已实现；已识别活动玩法、累计签到和奖励不在本候选范围。

仅 Actions 编译/测试；无本地运行结论、未合并 dev、未部署。

## 首轮候选验收（已完成）

[Actions 52105787991](https://github.com/panliming666/dof100-rust/actions/runs/52105787991)
针对 `2a3e968d4f2d84de0339d67c506a45e6260d0283` 运行成功：exact target 1/1，
C680 34、C681 34、C613 10、C614 8，48 Town、38 roster。独立下载并核对 artifact
`17975260541` ZIP SHA-256
`3af4e28e734a11c76bfcf48b1d962fb2d803f7300838df208dfdcd7c449aac51`，
Source JSON SHA-256
`886799fb7a1f1a39897c8bed86aff1ea4bdc4037c0d3b7c3ca9c446658ecdc8b`。
完整 Source SQL 前后记录、实际原网络帧与两端测试日志已存在。

后续仅验收增强提交：Rust 也必须导出每次实际原生网络帧及完整 raw SQL 快照。
独立 Python 审核同一候选 SHA、Source/Rust 数据文件双 SHA-256、所有 86 个对应请求、
精确响应字节（只排除实际独立连接序号及其校验和）、两端校验和、Rust 帧序边界，以及
两边各自请求前后 SQL 不变。此新增证据输出需要新提交 Action 运行，不沿用首轮成功标记作证明。
