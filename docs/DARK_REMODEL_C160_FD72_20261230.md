# F-121 改造礼盒：fd72 C160 有限交付

Source 固定 `fd72e69992bcdf9cf46257469944832420df8a28`。本批交付已有角色持有的 `490017043..490017077` 共 35 个改造自选盒：五产品、各七档。每模板两种库存（无旧同产品/旧同产品及旧改造记录），共 70 次；不是 245 模板。613 个 PRD 叶的数量保持原样，不把本子行为记作整卡完成。

## 真实入口与原顺序

`GameServer.cs` 的 C160/C510 经 `OpenGiftAsync`；这些 `[booster selection]` 礼盒实际选择提交为 **C160**。早期 `GiftCatalog.Build(...,44,...)` 只是一组离线 API 参考，并非 wire C44 成功证据。真实 C44 收到同一 14 字节选择体，在 `UseStackableCoreAsync` 长度前置返回 Fail20：包含原 item-use 上下文的 12 字节回复，零写入。本批宿主只对当前持有这 35 盒的该 C44 负例接管，不影响 Golden C44。

`GameServer.Santorini.cs` 的 `DarkDimensionCN` / `ApplyDarkProduct` 及 `CharStore.Gifts.cs` 为依据：原 GetInventory → Build → Preview/WriteReceived → ApplyDarkProduct → CommitCharacterState。只消费一个源盒，寻找唯一新增的装备槽；只给新槽设对应 1..7 档，旧同产品及旧 craft 保留。固定材料临时投影不落物理库存，已有 raw 与隐藏 fixed revision 都校验。提交成功先采用当前角色与当前 ID 的缓存，再发 ACK160；随后按变化槽顺序发 N14。正常每次三帧，共 210 帧。

选中本人、Town、原 SpecialWeekly 冷却前置保持。成功没有新增冷却。未知礼盒、其它持有来源的相同产品选择由原路由处理；空源槽相同已知产品只走已消费重试的失败路径，不创建资产。C510 针对本选择家族保留失败处理，尚无独立真实 C510 网络验收，不记该入口完成。

## 生产范围

- `dark_remodel.rs` 及同目录 receipt/service：有限元数据、完整计划、收到物品、ApplyDarkProduct、原 CAS 保存及 ACK 后懒 getter/逐帧发布。
- `game_dark_remodel.rs`：原宿主可信 Selected 视图、当前 owner、原房间 phase、冷却与旧 hidden token；保存后只更新当前 ID 缓存，不刷新兄弟权威。game 只加独立模块与分发前调用。
- 老 craft 的 Myth/Gems 显式 null、整条记录 null 等用本模块精确 reader 保留，未全局放宽 CraftState；真实完整 Build/Preview/Received/Apply 四例另行对照。
- 最终物理状态通过既有共享 `source_state_json::state` 编码；旧 CAS 输入原串保持。复用 no-cera-delta 保存的原 SaveFile 钱包恢复边界。

## 已实际执行

| 套件 | 范围 | 结果 |
|---|---|---|
| Source pure / Native plan+Apply | 35 模板、70 计划、12 拒绝；完整结果与 raw Apply | 通过 |
| Source nullable / Native | 4 种旧 craft nullable，完整原链与旧记录 | 通过，host=false |
| Source C160 host / Native candidate | 原 HTTP/585/C8/C4，70 保存候选原串 | 通过 |
| Native SQL70 | 70 原子保存、210 完整帧、SQL角色/世界/文档与缓存 | 通过 |
| Native TCP70 | 原 HTTP/585/C8/C4、C44 零写负例、70 次 C160、69 次 C7/C8/C4、210 帧及物理状态 | 通过 |
| Source edges / Native SQL+publisher | 正池 2、拒绝 13、发送故障 3；保存 5，完整 raw/hidden/cache/资产与前缀 | 通过 |

边界包含已消费重试、错产品/类别/零数量、批量二件拒绝、源锁、满装备栏、真实 UPDATE trigger 回滚、同值但 fixed revision 已推进、当前角色 raw stale、world 断表时 Build 拒绝零查询、原 C120 非 Town、原 C7 未选中。IO 在 ACK/第一 N14/第二 N14 的三个位置失败，保存和 Selected/cache 已采用，保留 0/1/2 帧前缀；Native 此三例为真实 SQL 加 publisher 故障注入，不宣称真实 TCP 断线验收。

正池与旧权威边界目前是 Source 原调用 + Native SQL/publisher 证明；70 次真实网络链对应原零池模板输入。nullable 四例是完整纯链，并非四次真实网络保存。其它礼盒、任意批量、所有副本/团本上下文不在本批声明中。

## 固定本地证据与复用

私有文件不提交仓库。运行器只允许显式 SHA256 成对复用；CI 重新生成时使用新文件实际 hash，Source pin 与完整断言保持。

- 原纯 70/12：`local-env/private-dark-remodel-runs/20261229201350679/source.json`，SHA256 `81d16b9aef7b7b478e700c2774a880d9973c7d81aff926b9fcf3a351e6d99275`。
- nullable4：同目录 `nullable-source.json`，SHA256 `f1642fd30b6153f24429bd596e120cff5824a631877e89cd4f7326cb810202cd`。
- Source host70：`local-env/private-host-runs/20261229214155269-1c8d4ddc/source.json`，SHA256 `a66f00f1acdeecfafff0769eaba99b356b1478e05badde3fedcc47636cba64fb`。同目录 login-proof SHA256 `07ab768e05d7d2a94119ba9143d55a6a47de00ef0dd49d3321c99c2f0ffc5c42`。
- Source edges：`local-env/private-host-runs/20261229221903180-c2b28097/source.json`，SHA256 `6b75dc1c167ab11b3246eb1c3fd36e172d60a1255105643c200084c6b5d95a5f`。
- Native SQL70/TCP70 summary：`local-env/private-host-runs/20261229223118556-23c463f8/summary.json`，head `f2b8fc775eac0fc23c552d8a77328e06471cbbfe`，passed / ResourcesCleaned=true。
- Native edges summary：`local-env/private-host-runs/20261229222227746-46bd5c9b/summary.json`，head `5b2359e06950e1c996449ecdb517f414468a9f1c`，passed / ResourcesCleaned=true。

`tools/local-parity/dark-remodel-source.ps1`、`dark-remodel-edges-source.ps1`、`dark-remodel-native.ps1`（`-IncludeTcp` 开启完整 70 网络）、`dark-remodel-edges-native.ps1` 默认 Plan，显式 Execute 才启动；不打印证明、原串或管理凭据。Edges runner 当前只提供 SQL/publisher，未启用它的 IncludeTcp。

精准 CI：`.github/workflows/rust-native-dark-remodel-fd72.yml`，仅 `integration/prd-dark-remodel-fd72-20261230` 推送自动触发；固定 .NET 10.0.100、Rust 1.88、原 Source pin、受限本机 MySQL，依次重建 pure70/12、nullable4、host70、edges16，执行原三纯 exact、SQL70、TCP70、edgesSQL。原日志/证明/夹具只在临时私有目录，归档仅静态 marker、Source/Rust pin 与 hash 摘要。
