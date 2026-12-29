# C1 金币契约 C64 专项

固定源为 `c1a8d2be81b08db83ca07f8595bc9188253f1f09`，入口是原版 `GameServer.BuyGoldContractAsync`，实际客户端 opcode 为 64。

原有证据保留：33 次原版购买、19 次原版 NativeCashCart 前置解析、1 次 `PcRoomClaims=null` 保存成功后通知失败。新增 Network 为真实 HTTP 登录、585、8、C637 屏障、4，随后 9 次实际 C64 Dispatch；没有手工设置 Authed 或覆盖 C4 后世界。

Network 的三次拒绝为同值旧固定材料版本、重复旧固定材料版本、旧原始钱包字符串；两次 C7/C4 重选后恢复正常购买。连续购买原商品再次扣费并延长期限。晚期通知异常用例在金币及期限已提交后只发布 ACK64、1755、三条66，然后按源关闭；完整世界、角色、账户、文档及未刷新兄弟角色缓存均保留比对。

沿用纯计划/SQL环境，并额外设置 `RUST_GOLD_CONTRACT_MAC` 为12位十六进制隔离值。只使用私有临时 source.json 和日志，不发布原始证据。NativeTCP 通过可信构造器只重放原 C4 的三个随机原语；购买时钟只重放原请求内观察到的两次 UTC 采样，由真实数据库 revision 选择提交前或提交后采样，不导入预期业务状态。

专项目标：

- `gold_contract_purchase::actual_csharp_gold_contract_native_front_parser_boundaries`
- `gold_contract_purchase::actual_csharp_gold_contract_catalog_plan_and_packets`
- `gold_contract_purchase::actual_csharp_gold_contract_sql_atomicity_and_repeated_purchase`
- `gold_contract_purchase::actual_csharp_gold_contract_late_publication_failure_keeps_commit_and_prefix`
- `gold_contract_tcp::actual_csharp_gold_contract_positive_pool_repeats_and_late_prefix_through_tcp`

对应现有工作流为 `.github/workflows/rust-native-gold-contract.yml`，精确匹配两个金币契约分支。SQL、Source 和真实 TCP 由主控统一安排；本候选的本地静态/编译通过不等于源对照已通过。
