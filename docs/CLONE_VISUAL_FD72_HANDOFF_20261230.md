# fd72 克隆视觉：组件里程碑

参考 C# `fd72e69992bcdf9cf46257469944832420df8a28`，Rust 开发基线 `5eeb9490a`。本提交只建立实际源组件和原生实现；穿脱存储、真实 C19、重登和广播接线仍在后续开发，不能由本提交推定通过。

## 原规则与数据

- `CharStore.CloneVisual.cs:12..43`：八个部位按当前职业的 `AvatarCraftCatalog.Find` 及名称包含“克隆”判断。普通 donor 只须同部位、有效正 uint 范围且对当前职业不是克隆；不新增另一套穿戴资格。跨职业物品在此只读 getter 中按原规则判断。
- `CharStore.AvatarMoves.cs:107..110`：写入顺序为装备/穿戴 → 染色 → 克隆视觉 → 切装引用。普通 donor 换成克隆时继承 donor，克隆换克隆时继续合法旧 donor；无 donor 或脱下清当前部位，表空则删除字段。资产、词条、期限、染色、实例数量及其它部位均不由视觉组件修改。
- `GameServer.cs:541..543`：实际新增显示点是 mode-0 summary 的行 `+12`，在 aura/pet/dye 变长插入之前。原差异清单中的 ActorView 表述不表示 mode-1 属性行新增了同一字段；本实现不向 mode-1 注入视觉。
- 原始空目录 factory 配置，无 MOD kinds/binding 覆盖。源端逐项 `Find` 导出 336 个克隆定义的真实职业掩码，`AvatarWornSlot` 导出 6217 段 donor 部位范围。资源 SHA256 为 `7564124edef16c51392f036d2fbad294b2adeb03cb541718d785ff74c771ac39`。资源仅分类定义，不包含属性、资格替代或客户端输入奖品。

## 已执行验证

- 原 C# getter 188、exchange 418、完整 summary 12；涵盖 16 职业 × 8 部位、直接/链式继承、脱下、保留其它键、错部位/错当前克隆、跨职业 donor、空表、坏类型/坏 JSON、原串 literal gate、未改写分支和 uint 边界。
- Native 同一 fixture 的 getter/exchange 全部对照；exchange 同时强比最终原始字符串（包含 .NET 默认转义、属性顺序和精确不写分支）。分类资源与完整 Source Catalog 相等。
- Native 完整 summary 12 逐字节一致。另一个 lib exact 对照原 `AvatarTintRows.Scene` 后完整字节，2 例实际增加颜色块；含八部位与 aura 共存，维持先 overlay 再变长插入顺序。
- 独立 `target-clone-visual`、Rust 1.88、离线依赖、`CARGO_INCREMENTAL=0`；定向 rustfmt 和严格 Clippy 通过。此里程碑未执行 SQL、Socket 或客户端回归。

精确测试：

```text
--test clone_visual actual_fd72_clone_visual_component_matches_source
--lib clone_visual::tests::actual_fd72_clone_visual_dyed_summary_matches_source
```

两者均需 `-- --ignored --exact --nocapture`，fixture 环境变量为 `CSHARP_CLONE_VISUAL_SOURCE_JSON`。只含固定通过摘要，原始 fixture 和构建日志存于私有测试目录。源 fixture SHA256 `8389453722f0e639a0f169f53fce82a8c7b20066593e0d4b6aba31ba1db3f196`。

## 复验与后续接线

`tools/csharp-clone-visual-oracle/export-source.ps1` 默认 Plan。显式 `-Execute -VerifyNative` 执行固定 fd72 源、两个 Native exact 与严格 Clippy；离线四包 SHA512、专用私有构建目录和有界共享源锁，未使用 MySQL。`-OutputCatalog` 仅用于显式重新导出资源。

后续生产接线复用 `clone_visual::{visual,exchange,overlay_summary}`，不复制 getter 或字符串编码器。编码复用 dev 已合入的唯一 `source_state_json::state`。C19 与 C4 仍应保留实际 raw/hidden authority、当前角色缓存、失败帧前缀和原独立保存边界；这些属于下一里程碑的实际验收。

## 第二里程碑：C19 原存储与全部 core 包

`avatar_moves` 已在染色后、切装引用前调用同一 exchange；Town/Dungeon mode-0 现有 writer 在 aura/pet/dye 之前调用 overlay。最终状态串复用唯一 Source encoder。没有新增穿戴资格、跳过期限、改属性或重建另一条穿脱服务。

原 fd72 Source 31 命令实际通过：八部位直接继承→克隆链继承→脱下，共24条成功；另有错物品、错部位、多数量、真实世界 UPDATE trigger 回滚、合法重试、旧请求重复与普通装扮清表。成功26，完整 core 包135。Source 先经过真实 HTTP 登录、585、8、4，随后只调用原 DispatchCoreAsync 测 C19；它不是完整 outer wrapper 验收。

Native 同31例在独立 MySQL 库全部通过。每条导入原物理角色/世界/账户/文档及当前正固定材料池；校验实际 current view 与隐藏版本，调用现有 avatar_moves::execute，强比每个完整包 body、所有角色状态及 metadata、世界全部字段与版本、全部账户/文档。world trigger 回滚后保留原失败包并能合法重试。Source fixture SHA256 `55fd449cf6cdd7f73a09e2b368764b6326607e8d35248791ad05f3ee20b48155`；Native 复验使用冻结 fixture，没有再构建 Source。

精确入口 `--lib clone_visual::store_tests::actual_fd72_clone_visual_wear_sql_and_core_packets_match_source -- --ignored --exact --nocapture`；标记 `NATIVE_CLONE_VISUAL_FD72_SQL_PASS commands=31 saved=26 frames=135`。独立本地 runner 的 `clone-visual-fd72` suite 有明确的 core scope，不将它命名为完整宿主通过。实际 TCP、完整 C4/重选与 sibling 运行时缓存仍由下一里程碑验证。

## 第三里程碑：完整真实入口与重选

在已合入的 `dev1c29bc20179fccc1324df3dc680503d96883f580` 上，新增独立网络证据。原源先真实 HTTP 登录，原 HandleAsync 欢迎包，585/8，之后21条完整 DispatchAsync 命令：11次C19（8成功、3拒绝）与完整C4/C7，共902帧。Source及Native实际同输入全部通过，包含染色的视觉继承/链式继承、脱下、空部位穿戴不制造donor、普通装扮清表、背包内交换不改变穿戴视觉、两角色重选后显示、正材料池同值但隐藏版本过期拒绝及重复拒绝。

第一条成功穿戴前通过原保存操作改变旁角色普通库存；随后不经C7直接C4切旁角色并切回。源证明 `ApplyTicketRow` 保留其它角色的旧raw/hidden缓存。生产修复仅改变原avatar_moves成功分支：复用唯一 `gold_contract_purchase::adopt_current_cache`，只采用当前ID的物理行与逻辑凭据，并更新原AcceptedQuests；其它C19分支不变。所有C4/C7帧及全部持久化状态保留强比，未用短暂静默替代完成屏障。每条均用真实只读C637屏障，静默仅检查屏障后的额外包。

网络Source fixture SHA256 `f227f3db7d068fadefe5173725b15eab0c3de8f2b54e333d53a8fe0a3092e498`。Native精确入口 `--test clone_visual_tcp actual_fd72_clone_visual_full_login_wear_and_reselect_tcp -- --ignored --exact --nocapture`，标记 `NATIVE_CLONE_VISUAL_FD72_TCP_PASS commands=21 moves=11 success=8 frames=902`。全部物理角色、metadata、世界字段/版本、账户与文档逐检查点比较；两次合法外部固定余额变更由Native原独立保存API计算执行，不导入Source后态。

`.github/workflows/rust-native-clone-visual-fd72.yml` 精确触发分支 `feat/prd-clone-visual-candidate-20261230`，只跑本功能四个exact。fd72 pin独立，历史68/c1 gate未重标。本地runner分别为 `clone-visual-fd72` 与 `clone-visual-network-fd72`，两份Source独立冻结并可复用对应synthetic配置，避免为Native组合复验重建源。

边界：真实宿主序列验证同职业普通可穿戴装扮、染色和两角色正材料池。16职业/8部位全部分类与继承由首组件/31条存储补足。组队广播、多客户端并发穿脱、其它异常宠物/装备存档导致的旧writer晚解析错误、合成/购买等入口不由这21条推定通过；未实施客户端/PVF改动或全PRD回归。
