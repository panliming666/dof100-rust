# 普通赛丽亚 C21 的限定离线报文

固定 C# `3a80e8414c5935bc627b5490b52754c5315d3da5`：GameServer.FestivalRoutes.cs cfaf87b（普通 C21 分派）；GameServer.MedalDaphne.cs ac219a7（HandleDaphneBuyAsync，原版 NPC2/shop15，失败/成功 body）；CharStore.SeriaShop.cs 4008ad5（15商品、数量限制、真实资产结果）；已有 Rust 原版赛丽亚领域/原生槽合同。

- 请求17B：item LE32、quantity LE32、shop=15 LE32、npc=2 LE32、尾0。仅普通15商品，未知或活动 SKU 拒绝。数量 1..65535 且符合模板堆叠上限和称号单件规则。
- 回复 1/21：明确拒绝 `[0,4,0]`；成功171B = `[1]`、实际金币 LE32、两组零 LE32、实际点券 LE32、153B物品行、尾0。GetGold/GetCera均为非负i32。物品行数量为**购买后总栈数量**，不是本次购买增量。143B属性完整保留、从不推测为零。槽范围为已知类别的最大扩容范围，codec不能验证实际角色容量、锁、归属、资格或库存；这些必须由可信业务层判断。
- 只提供独立 body codec 和已校验帧的方向/消息键检查，并非身份认证、执行或成功提交凭据。现有 SeriaPurchaseReceipt 可由外部公开构造，且 Rust 缺少实际原版 Cera/属性来源，因此不接应用层成功构造、不发网络、不生成后续N14或N561。这与真实已提交、私有构造的 C25 回执合同不同。

Dot 云端 Rust 1.100.1 对 d0d9a54 基线与 C305/N13、C21 两独立协议模块组合的精确119文件源码执行 workspace 322/322 全绿（313基线 + C305五项 + C21四项）、fmt check、严格 Clippy、locked/offline Release、六项既有 CLI 全通过。两独立分支仅拆分共享 wire/lib.rs 追加导出；合并两追加段得到实际测试文件。测试提交 C305 `351cd14027cc9d17bd0233735e1b1b98e53c60fc`、C21 `0a8072f69f5a73bd1e61e4422825c84d978c65fc`。当前仍待统一 GitHub 复验，不宣称客户端或实际网络/新数据库业务验收。
