# 本地优先验证后的交付

## 2026-12-30补充

最新业务dev为`175a492889a89d45f275615d63ea6a502c25b3db`。C#目标仍为fd72；以下c1专项保留原源pin。本地验证优先，最终Actions补充。当前两名agent持续开发，第三名负责候选整合，主控独立审查与合入；队列变化时调整分工。

| PR | 实际交付与证据范围 | 最终Actions |
| --- | --- | --- |
| 386 | fd72只读装扮预设模型；Source/Native35，不添加客户端激活入口 | [52544936846](https://github.com/panliming666/dof100-rust/actions/runs/52544936846) |
| 388 | c1个人仓库C64扩容；Source64/16商品/24成功、SQL152帧/并发单胜者、TCP11/6成功5拒绝/28帧；旧68 TCP30保留 | [52549269501](https://github.com/panliming666/dof100-rust/actions/runs/52549269501)、[52549269496](https://github.com/panliming666/dof100-rust/actions/runs/52549269496) |
| 389 | fd72本人只读装扮观察；Source/Native模型35＋观察96，角色/期限/坏行/实际穿戴和独立装备时钟 | [52549750026](https://github.com/panliming666/dof100-rust/actions/runs/52549750026) |
| 390 | fd72账号仓库三箱；Source60/策略54、Native计划60/SQL60/114帧/并发单胜者、TCP12/7成功5拒绝/28帧 | [52556894677](https://github.com/panliming666/dof100-rust/actions/runs/52556894677) |
| 392 | fd72 C1787三模式；Source121/网络40/发布7，Native计划121/SQL121/98保存/490发送故障、TCP40/28完整命令批次、原锁reader30及染色字典39 | [52560924317](https://github.com/panliming666/dof100-rust/actions/runs/52560924317) |

C1787完整本地组合对应a6cf19ccf；最终生产差异只去除染色键trim，d96ce76e4再次通过strict Clippy、原Source39对照的Native39及计划121。最终head926ef4131的完整Actions通过后合入。40步TCP主要为保底链，不声称两种概率模式隐藏随机序列相同；普通频道证据不代替特殊频道。旧C99和新C1787分别记在F-144范围，不重复增加613叶。

MythLight分类/C19候选#391在9cfaee806通过本地43/12及[Actions52560618051](https://github.com/panliming666/dof100-rust/actions/runs/52560618051)，但审查确认与其它旧锁共存时缺少恢复通知，暂缓合入。第390项同类恢复调用也在补；C4旧消耗栏迁移、四种背包保护编辑入口及其它全局重放调用点均另验。新完整Source fixture采用私有合成重放配置复用，保留原pin/内容SHA与原输入，最终Native资源已清理。

## 2026-12-29较早批次

业务dev：`bbab4c2c2f85f4dbafd698554c1952533894ca5c`。新功能源固定c1a8d2be；历史68专项保留原pin。用户已授权本地完整验证，Actions补充；三个子agent持续开发，主控负责组合验证与合入。

| PR | 实现效果与本地实际证据 | 补充Actions |
| --- | --- | --- |
| 371 | C331 signed-key；Source20、SQL、TCP19请求/11重选 | 52529063695 |
| 372 | Forest65固定宝珠；Source181/发布故障18、SQL/TCP | 52530285360 |
| 373 | C64三档普通背包；Source33、SQL79帧/并发1、TCP10 | 52534338567 |
| 374 | 技能编辑raw CAS；Source12、SQL12、TCP10 | 52534368457 |
| 375 | 五复活币商品；Source48/成功37、SQL463帧/并发1、TCP10 | 52536732086 |
| 376 | 技能编辑当前ID缓存；Source12及follow10、SQL12、TCP10 | 52536730686 |
| 377 | C331非正旧键null；Source14、SQL14、TCP13/重选6、getter3 | 52536731391 |
| 378 | 四共享光环全16职业；资格384、SQL/TCP352请求、core保存160及独立hero保存20 | 52536945005 |
| 379 | 八种普通叠堆商品；Source76、SQL741帧/并发1、TCP10 | 52538308637 |
| 380 | 45档时装背包扩容；Source114/成功52、SQL166帧/并发1、TCP10 | 52539854046 |
| 381 | 回城N1929；Source33/发送故障10、Native33、TCP2/零SQL、pure2 | 52539854804（Linux补充，完整SQL/TCP在本地） |
| 382 | C19后置hero保存失败；原352保留，Source及TCP验证core已提交/hero回滚/5包前缀/重登重复零写 | 52540342198 |
| 384 | 技能指令四种ASCII空白；纯Source26/接受9、SQL14/TCP13/重选6 | 52541232996 |
| 385 | 45种C44扩容券；Source120/成功58、SQL236帧/并发1、TCP10 | 52541942023 |

375/376/377/378原短期远端分支已实际查询确认清理。已有叶的新变体不重复计数。613叶仍为16卡级/186窄范围/50组件/358未闭环/3历史失败，202/613不是全功能完成率；完整PRD全量回归待执行。

八种物品14/15商品、45档时装背包扩容和返回城镇N1929均已通过主控组合验证及Actions并合入。光环后置保存失败、指令ASCII空白兼容、C44时装扩容券已分别合入；C1787继续独立推进。最新fd72差异见PRD_SOURCE_DELTA_FD72_20261229.md，旧c1记录不自动升级。381实际TCP范围为原Seria私有教程返回；D3生产入口共用publisher，其他D3/多人状态仍待独立验收。

普通背包固定材料行在前的非规范会话缓存仍待覆盖，已通过夹具由原WriteReceivedItems建立行顺序。正技能null仍严格拒绝。光环后置失败专项独立验收。随机宝珠只证明实际抽样及合法映射。

独立Rust1.88/MSVC、.NET10和127.0.0.1:33360的MySQL8.4已就绪。专项使用独立target及临时库/用户，FreshRoot和固定库专项保留共享锁。Source输出只在路径/SHA256成对核验、源pin和合同一致后复用，Native完整SQL/TCP仍针对待合入组合执行。凭据及原始帧留私有目录，只清理确认创建的资源；正式服务和PVF不在本批范围。
