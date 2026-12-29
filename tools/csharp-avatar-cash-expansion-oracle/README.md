# C1 C64 时装背包45档扩容

固定Source `c1a8d2be81b08db83ca07f8595bc9188253f1f09`。依据 `CharStore.AppearanceShop.cs:16..103,164..191` 和 `GameServer.CashCart.cs:20..24,38..40`：45个1980点券商品，每档增加8格，当前档位必须恰为目标前一档，且原BuyAppearance要求CurrentPlayer、Town、数量一。原单次成功没有C64成功ACK，仅钱包N53后完整时装背包N13；拒绝仅C64，无钱包通知。旧独立+7物品、C44旧券、姓名卡、赠礼和混合购物车各有原入口，均不混入此购买范围。

严格区分缺少档位与损坏档位：缺少取0，显式非整数、null、越界取-1拒绝。旧有效120..201时装行只提高最低容量档，不能把占用槽静默变回初始容量。购买直接改容量，不过滤或清理普通背包、期限数据或未知字段。原CommitCharacterState的缺失换装引用清理与点券同次所有durable角色镜像保留；会话只采用当前ID，其他角色旧raw/metadata/hidden凭据保留。

SourceCore114条包括45档各自成功与重复、金额不足、数量2/32、顺序错误、Town限制、45档上限、6类损坏档位、旧120/201/非法行、真实世界/角色SQL触发器、旧raw与同值hidden凭据、正固定材料池、缺失换装、满时装背包仍扩容及缺少stage默认。纯计划、SQL各全量核对角色和世界，SQL逐包核对预计166帧、并发胜者1。独立FullDispatch及NativeTCP10条经真实HTTP→585→8→C637→C4，5成功5拒绝，预计15帧，核完整世界/账号/所有角色/文档和每个会话缓存项。

三个ignored exact位于 `avatar_cash_expansion` 和 `avatar_cash_expansion_tcp` 两个target。专用workflow仅匹配 `feat/prd-resume-avatar-cash-20261229`。环境为 `RUST_AVATAR_CASH_*`、`CSHARP_AVATAR_CASH_SOURCE_JSON`；只用loopback33360的 `dnf100_avatarcash_source_数字` / `dnf100_avatarcash_rust_数字` 两个隔离库。工具可用本地现金runner的 `-Suite avatar-cash-expansion`，默认Plan，显式Execute；保留c1 pin、四包离线和共享FreshRoot锁。

此候选完成格式与严格Clippy；Source、SQL及TCP实际运行结果单独记账，测试代码存在不算实际响应通过。
