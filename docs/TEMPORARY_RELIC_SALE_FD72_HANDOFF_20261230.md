# fd72 临时圣物零价出售与 C22 准备失败文字

参考 `fd72e69992bcdf9cf46257469944832420df8a28`，开发基线 `dev1c29bc20179fccc1324df3dc680503d96883f580`。映射 R-183 出售物品及 fd72 差异6/7；当前只是分类/谓词与待验收生产候选，原 Source C22、SQL、完整 TCP 正在继续开发，尚未记为宿主通过。

## 已核原路径

- `CharStore.Sale.cs:65..73`：只在原 gear、unit≤0、GrowingRelic.Equipment、同槽 craft.Item 匹配、GrowthUntil>0 且严格晚于当前秒时，将单价归零并允许丢弃。装备依旧 count==1 且原堆==1，其它禁售、锁和整单失败规则保留。正常售价为正的圣物走原售价。
- `AuctionHouse.cs:7271..7332`：C22 自行从当前本人ID读取新行，不按旧 Selected 的原串/hidden 版本拒绝。不能把 C19/C64 的旧凭据守卫移植到此处。成功只更新 Selected，普通出售不刷新 Roster；仍为一次角色/金币保存。
- 原请求形状/校验失败、找不到角色和提交冲突只有原失败ACK。只有进入 TryPrepareSale 后返回 false（或新行账户不匹配）的 sell-invalid 分支，ACK 后追加原文字的长/短488：`本次未出售任何物品，请检查物品锁、可出售状态及数量。` 存储失败不能混成准备失败文字。
- 成功 ACK→主N13→原其它旧锁重放；复用已合入的唯一 `bag_protection_replay`。后置生成/发送发生错误时不得重做保存。

## 已执行范围

实际 fd72 factory 源元数据已导出69件 GrowingRelic 装备，其中25件原售价非正、44件原售价为正，另8件非圣物零价装备阴性控制。前25件的旧 Native 售价目录把原负数编码为0，不能据此放开其它零价物品；本候选按原 GrowingRelic 精确ID集及实例谓词限定。

元数据 SHA256 `e1243a2b1a79c20499f325fca2490a663f33f1f4611d778df51959020f376c24`。Native 的同槽/Item/缺记录/结束秒/已过期/零负期戳/装备类别与正售价控制单测已执行通过，独立 Rust1.88 target 的 cargo check 与严格 Clippy 通过。未运行本功能数据库或 Socket。

## 候选结构

`execute_fd72_with_terranium`、`publish_fd72` 为新的宿主入口，旧 `execute_with_terranium`/`publish` 留在历史测试配置，保持68/c1原pin和断言。其共用实现以显式fd72开关启用窄例外、准备失败文字及N13后重放，不放宽其它writer。源有类型的craft字典在新分支保留 null 值及规范数字键的最后值语义；原API保持旧行为。

后续必须完成：原C22全包/整单守恒、正池与新鲜读取、真实SQL回滚/重复/并发、ACK/N13/重放及失败文字各发送边界、完整HTTP/585/8/C4/TCP及重登。任何原源拒绝的setup显式标记，不强制SaveRosterRow伪造成功，不排序弱比或删断言。

## 第二冻结点：原 C22 与真实 SQL

原 fd72 Source51条、Native相同51条真实MySQL全部通过：29次保存、114完整core帧，setupRejected=0。原源经过真实HTTP/585/8/C4合法当前角色，再对原DispatchCoreAsync执行C22；Native使用原现有sale服务的新fd72入口。此处仍不冒充完整outer/TCP通过。

实际覆盖全部25件非正价圣物、正价圣物、非圣物零价阴性、缺/错/null craft、等于当前秒与过期/永久/负期戳、三类锁、装备原堆和请求数量、混合整单成功与后行失败零提交、其它锁N13后重放、金币溢出、重复/错list/截断/校验错误、角色/世界真实UPDATE trigger回滚、合法重试与已卖槽重复。准备失败强比ACK后完整两条488，解析失败及保存冲突仅原ACK；所有回包body与角色/metadata、世界/版本、账户和文档均逐条对照。普通出售Source完整Roster及隐藏版本前后保留，没有用刷新旁缓存通过比较。

精确入口：`--lib temporary_relic_sale::store_tests::actual_fd72_temporary_relic_sale_sql_and_core_packets_match_source -- --ignored --exact --nocapture`，标记 `NATIVE_TEMPORARY_RELIC_SALE_FD72_SQL_PASS commands=51 saved=29 frames=114 setupRejected=0`。后续独立补真实发送失败前缀、并发和完整TCP，继续保留这51条冻结证据。

## Craft 字典数字键独立补充

主控审查指出新reader对数字键使用trim会放宽原 `GetCraftState` 的 Dictionary<int,CraftState> 读取。本补充仅移除fd72新reader的trim，历史reader保持原pin行为。新增实际原Source27条与Native逐项完整类型化字典对照，已全部通过：正负号/前导零/-0/Int32边界、空白/NUL/全角数字/溢出拒绝、转义键、null记录、数字别名最后值覆盖及null前后覆盖。不会因为键别名复制或丢失craft记录。

独立fixture SHA256 `442f7e049a47fb430d1ed9726c8360874d5bfbd46e42ea5c66813dcad40bb493`，无MySQL/Socket。精确入口 `--lib sale::craft_key_tests::actual_fd72_relic_craft_dictionary_keys_match_source -- --ignored --exact --nocapture`；标记 `NATIVE_TEMPORARY_RELIC_CRAFT_KEYS_PASS cases=27 mysql=false tcp=false`。原51/7冻结证据保持，未重建Source。

## 独立发送失败及存储并发

在 `dev effef67728e8b6633f8f41f00078a7211f5e7797` 组合上新增独立Source7条发送故障，不重跑原51。每次重新经过真正HTTP/585/8/C4，本人新会话合法前置；不会手动清除旧TransportFailed标记复用断开的会话。成功保存路径在ACK22/N13/N251/N705四处分别失败，准备拒绝在ACK22/长488/短488三处分别失败，实际Source全部IOException/TransportFailed，4次保存、9个保留前缀帧。

Native同7例真实SQL与完整前缀全部通过，逐次强比全部角色/metadata、世界/版本、账户/文档，保存后的任何发送错误不回滚或重新执行保存；准备拒绝始终零资产变化。另从一份真实已准入输入同时发起两次存储调用，严格只有一胜者/一次提交；败者按实际读取时点为保存冲突ACK或新鲜缺物反馈，不据此声明允许两个在线会话越过CurrentPlayer。

精确入口：`--lib temporary_relic_sale::publication_tests::actual_fd72_temporary_relic_sale_publication_prefixes_and_concurrency -- --ignored --exact --nocapture`。标记 `NATIVE_TEMPORARY_RELIC_SALE_FD72_PUBLICATION_PASS cases=7 saves=4 frames=9 concurrent_winners=1`。此阶段仍不是完整网络验收；后续TCP独立继续。

## 完整宿主 TCP 冻结

原fd72 Source15条完整DispatchAsync与Native真实TCP全部通过：9次C22（4成功、5拒绝），其它为完整C4/C7，共523帧，所有检查点的全部物理行/metadata、世界字段与版本、账户和文档均对照。HTTP→585→8→真实C637完成屏障→C4保留，不省略选角、后置或重选帧；使用已交付的三项可信Arad随机原语，未复制Source整个账户后态。

包含：混合圣物零价+普通堆叠品收入、已卖重复、外部金币变化使Selected原串过期后仍正确新鲜读取出售、固定材料池同值但隐藏版本过期后仍按C22原规则成功、非圣物零价及错误craft混合整单拒绝、两种解析失败、所有其它旧锁重放、完整两角色重选与普通出售保持所有旧Roster缓存。这里不把C19/C64的CAS令牌限制添加到C22。

网络fixture SHA256 `53b6525ffe240e60a7bf942eac891b1cf2aeed79c2f6499ec88a3ad125d975f2`。精确入口 `--test temporary_relic_sale_tcp actual_fd72_temporary_relic_sale_full_login_fresh_reads_and_reselect_tcp -- --ignored --exact --nocapture`；标记 `NATIVE_TEMPORARY_RELIC_SALE_FD72_TCP_PASS commands=15 sales=9 success=4 frames=523`。

定向CI `.github/workflows/rust-native-temporary-relic-sale-fd72.yml`，精确触发分支 `feat/prd-relic-sale-candidate-20261230`；实际Source元数据69/键27/C22原51/发送故障7/网络15各自独立模式，旧68/c1 pin与原断言保留。验证范围为原factory本人库存与普通C22，特殊时空石/商城币系统、全部NPC交易及客户端/PVF实机未由本专项推定通过。
