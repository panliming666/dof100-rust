# 原版 N13 主背包与限定 N14 同步合同

## 固定 C# 证据

基线 `82ec3bfa2c704d9dbb184a14351f211502e08284`，FreshRoot/Packets.cs blob `e5233d51aad6734d7289f45e4ffb5f06d28c0104`：
- `ItemMain13` 11186–11212：container=0、u16扩展槽、u16行数，然后每行153B。slot0/template0 是金币，slot1/template1 是 C# 背包中模板1合计，之后按slot排序；`ItemMain13Town` 同布局（11284）。
- `InventoryRow156`、`UpdateItem14` 11601–11623：container0/u16行数1/153B。
- `WornUpdate14` 11644–11674：container3/u16行数1/153B；普通称号非空 count=1；空位 template=MAX/count=0，余字段0。外观另有12B扩展，限定合同不处理。
- `ApplyUnsealed153`、`ApplyDurability153` 11214–11282 证明属性位存在实际含义。行中 slot u16@0、模板u32@2、数量u32@6；其余143B不透明保留，不自行补真实封印、强化或耐久。后续 38824dd 授权资源 equipment-meta 核验称号400330062耐久0，不代表所有属性均为零。
- `WornSnapshot13` 11633–11642 是完整穿戴容器，含宠物/护石等，本切片不支持，绝不拿单称号冒充完整快照。

GameServer.cs blob `7c04ddd7085f635830de1bf83435630a6d2bb121` 1361–1376、1390–1420：成功C19后 N13 主背包；称号移动后真实背包位置若空则 N14 清空；N2人物刷新后才 N14 穿戴位增量。本切片明确缺少 N2，只产出限定内容计划，而非完整发送序列。

## 编解码与实测交易边界

`InventoryNotification` 仅 class0/op13 主背包、class0/op14 普通行/称号 actor13，严格长度、钱包行结构、槽顺序/唯一、行数与帧最大长度；其他容器、完整穿戴快照与外观扩展不支持。非空行不得用 MAX 模板或0数量，删除行必须 MAX/0/零尾。所有多字节小端。未校验帧仍未认证，沿用普通未压缩扩展字节检查，无完整帧发送。

现有 C19 API 行为不变；`execute_with_receipt_trusted` 额外保留同次真实成功事务的角色快照凭据，拒绝与 CommitUnknown 均无凭据，不能靠重新读取当前状态冒充旧提交。可信 `TrustedInventoryProjection` 必须显式提供同账号/角色/revision、钱包1计数及逐行143B属性，且匹配实际全部携带槽、模板/数量/实例；称号变化后若已佩戴须提供实际对应实例的属性，缺失、错位、重复或超界拒绝。金币/物品数量不能窄化溢出。

`CommittedC19::plan_inventory_sync` 完整验证后给出 N13 main、按实际提交后槽选择的 N14 清空增量（如需）、单称号 N14 增量（如需）及 `requires_actor_refresh` 标记。它不是实时发送器，上游未来还需保证发送序列与新提交不会错序，以及补 N2。旧 receipt 可离线重现自身版本，不能用于当前客户端状态的无条件重放。

目前 Rust 没有完整钱包1及原版装备属性持久来源，必须由可信外层显式投影，不猜属性，也不把 Rust 本地锁/实例 ID 编进未证网络字段。测试使用明确合成投影及合法测试角色。

## 验收

`2c13bcad4e6f00bd5acd7d23f511271cc4dcd344` 在 Dot 云端 Rust 1.100.1 实际通过133/133项全量测试（新增4 wire、4 service）、fmt、Clippy -D warnings、Release、六项既有CLI自检。覆盖布局、钱包/count、排序、空位规则、属性原样往返与包方向；真实提交版本绑定、跨账号/旧版本/错实例/缺失/重复、称号穿脱清空，以及拒绝/提交结果未知没有同步凭据。

未接入真实客户端、网络认证、真实完整属性/钱包1来源、N2、完整穿戴N13、MySQL或便利MOD。
