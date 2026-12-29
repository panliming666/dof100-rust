# C1 普通背包三档现金扩容

范围是 `GameServer.cs` 的 C64 普通同商品分支，SKU101098/102046/102531，分别500/990/1590点券，按0→1→2→3档每档增加8格。商品对应2660296/2660297/2683675，但购买直接增加容量，不在包内发券。

Source固定 `c1a8d2be81b08db83ca07f8595bc9188253f1f09`，读取原 `CashShopCatalog`，原HTTP登录→585→8→4建立CurrentPlayer，再实际调用原 `DispatchCoreAsync(64)`。33条包括每档成功与重复、余额不足、数量2与余额校验优先级、错档、缺少Town限制的Dungeon分支、旧负数/字符串/小数/溢出档位、满普通包、原Commit缺失换装引用清理、角色和世界真实SQL故障、旧钱包原串、同值旧固定材料版本及正固定池。设置Phase只证明原core没有Town guard，不作为完整副本入场证明；旧换装记录经原SaveRosterRow持久化，再由原消费Commit清理。

原Core33证据明确排除外层战令消费事实、Adventure、TownRest及Socket后置。新增Network10使用原完整Dispatch和真实HTTP/585/8/C4/C637，覆盖正材料池、每档购买/重复、旧原串与同值旧hidden凭据、C7重选恢复、兄弟角色外部普通库存/等级变化和直接C4切换后购买、余额校验优先。每步比较完整world、角色、账户、文档及全部实际响应；缓存专项复用宿主实际当前ID采用函数，核Source的兄弟原始行/头/hidden凭据不变。工厂默认战令关闭由原BattlePassOpen只读确认，没有修改活动开关。Source与数据库实际执行交由主控安排，现仅本地独立输出目录check和严格clippy通过，未将候选误记为已验证宿主。

源入口：GameServer.cs:3511余额优先、3520..3542数量及档位、3576原PurchaseItem、3599..3605回执及66、3666钱包；CharStore.BagReceipts.cs:200..228购买计划和原Commit；CharStore.cs:2104..2133旧档位读取及写入；SkillSwitchCN.cs:143原Commit引用清理。SaveFile的固定材料凭据和全角色点券镜像继续生效。

最小宿主适配：C64在个人仓库fallback之前调用 `parse_request(body)`；从旧owner_snapshot仅在Selected原串仍等于旧physical原串时构造旧logical view，传原 `roster_authority[currentID]`，使用真实CurrentPlayer事实，不加Town guard。`execute(store,logical,requested,current_owner,request,now)` 返回prepared为physical；成功只采用当前ID的roster及hidden authority，保留兄弟缓存；同一次保存已更新所有持久角色点券。完整发送packets后仍走宿主既有公共后置，外层消费事实与这次资产事务分开。CommitOutcomeUnknown传播给原关闭路径，确定失败返回原ACK64/Cera53。

专用workflow `.github/workflows/rust-native-bag-cash-expansion.yml`，精确匹配本模块和宿主两个分支。三个ignored exact：

- `bag_cash_expansion::actual_csharp_bag_cash_expansion_catalog_and_legacy_stage_plan`
- `bag_cash_expansion::actual_csharp_bag_cash_expansion_sql_cera_mirror_faults_and_concurrency`
- `bag_cash_expansion_tcp::actual_csharp_bag_cash_expansion_positive_pool_repeats_and_sibling_cache_through_tcp`

环境为 `CN100_MYSQL_CONNECTION`（dnf100_bagcash_source_数字）、`RUST_BAG_CASH_DATABASE`（dnf100_bagcash_rust_数字）、`RUST_BAG_CASH_SQL_USER`（cn100_audit_12hex）、`RUST_BAG_CASH_ACCOUNT`（bagcash_8hex）、`RUST_BAG_CASH_LOGIN_PASSWORD`（48hex）、`RUST_BAG_CASH_MAC`（12hex）、`RUST_AUTH_TEST_PASSWORD`（48hex）、`CSHARP_BAG_CASH_SOURCE_JSON`。仅隔离localhost33360和私有临时日志/证据。


Source-only 未覆盖边界：此前原 Source full-normal-bag 的已 canonical 逻辑行把固定槽363放在普通行之前，原 ReplaceFixedRows 在数量未变时保留该顺序，Source 实际购买成功。Native 当前 fresh physical→runtime 投影总把固定行追加尾部，该特定旧逻辑原串顺序尚未接纳。本专项满包前置现改经原 WriteReceivedItems 建立正常返回顺序，保留33 case、79帧、并发及完整物理/逻辑断言；没有排序比较、没有修改原串CAS，SourceOnlyLimitations 同步输出此范围。
