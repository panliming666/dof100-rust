# 2026-12-30后续交付与实际范围

## 最新增量：#401至#404

业务dev已核实为7cd58db49935484537b57043ff58e02a00211413。以下最终候选均经主控独立本地和精确Actions通过，原远端候选分支已清理；C#仍固定fd72，旧68/c1证据不自动升级。

| PR | 实现效果 | 最终证据 |
| --- | --- | --- |
| 401 | 普通城镇C1956经典罐：整份奖励入包或退回整份寄信；原Pending→角色及receipt→展平三阶段；付款/未付款恢复、真实队列字节与重复请求、发布提醒 | Source18/5成功、NativeSQL18/5提交、生产随机TCP4付费/FIFO拒绝/余额拒绝/两类新server恢复；原IO6/5实际故障与Native完整前缀；原放置2544/分发192/成本18合格10/完整批次5/提案8。[Actions52586652465](https://github.com/panliming666/dof100-rust/actions/runs/52586652465)，最终46295827 |
| 402 | 普通主背包C19成功N13后恢复其它旧锁，拒绝与仓库路径保持独立 | 保留原SQL15/Replay4/故障4/HTTP-C4117/编辑15/重选4，新增实际解双锁后移动装备7帧/3保存/两条旧锁恢复。[Actions52587825520](https://github.com/panliming666/dof100-rust/actions/runs/52587825520)，最终f2c4f35f |
| 403 | 精确临时圣物、同槽craft匹配且GrowthUntil严格未到期，才允许零金币出售；准备失败原文字、真实新鲜读取、整单行为与锁恢复 | 原元数据69/排除8、数字键27；Source/NativeSQL51（29保存/114帧），实际IO7（4保存/9前缀）及并发单胜者，完整TCP15/9次出售/4成功/523帧，含旧raw和同值旧hidden。[Actions52589526523](https://github.com/panliming666/dof100-rust/actions/runs/52589526523)，最终b73f8a1a |
| 404 | 既有LastClassic不阻断满级Grave/回城；Classic-only配置显示2636入口；实际批次字段保持 | 原类型读24边界与生成元数据逐字一致；独立原只读Grave及真实认证/C8/C4全部134帧、完整SQL，主控同样复验。[Actions52590022415](https://github.com/panliming666/dof100-rust/actions/runs/52590022415)，最终5aff4aa0 |

401首CI脚本沿用旧17例的合格9标记，实际测试已要求并通过18例/合格10；只修正脚本一处预期后重跑。402首次CI把原HTTP之前的Native注入时钟与Source稍后的N1发送时钟直接比较，慢环境超出3秒；新Source独立记录发送时钟，各自按实际时钟一秒范围核对，其余字段保持完整比较。早期原fixture仍走原3秒断言，未改写旧文件。

404初步差帧定位曾怀疑N1361，后经包类型核实是直接C4夹具缺少真实C8设置前置；补齐相同原前置后为134帧，原game切装hook完全无差异。N108保留完整协议头/顺序及解压正文，DEFLATE实现差异不作为业务字节差异。Source实际字段和所有SQL断言均保留。

经典C1956对应R-009父路由，普通C22对应R-183父路由；不把它们误计为活动615特别商店或快捷出售已完成。F-113只是已有窄范围的调用点扩展，613唯一叶仍为16卡级/187窄范围/49组件/358未闭环/3历史失败，不新增完成百分比。

当前三个开发子Agent继续：490710140失败提示、邮件全部拒绝反馈、只读存档长名字及正固定池/旧缓存锁编辑。后续C20、过期地面状态、智慧柱及其余叶继续开放。其它活动组合、泛型畸形Pending、未知物品类别及全消费者覆盖均不从本批样本外推。完整PRD最终全量回归尚未执行。

## #397至#399的冻结记录

业务dev为36d24951643f492f4372e08104dbb1b70de1f498，C#远端再次核实仍为fd72e69992bcdf9cf46257469944832420df8a28。三项最终候选均经主控独立本地与Actions验证，原远端候选分支已核实清理。

| PR | 实现效果 | 真实验证 |
| --- | --- | --- |
| 397 | 新角色首次C4在原SaveFile边界同事务补建缺失零钱包，保持三次world更新顺序及无Cera变化检查 | 原C#117帧/3保存，Native117帧/3保存、无操作1/拒绝3/回滚1；[Actions52580516335](https://github.com/panliming666/dof100-rust/actions/runs/52580516335)，最终a94599e9 |
| 398 | 八部位克隆视觉继承、链式继承、卸下和染色顺序；实际mode0 summary行+12展示；仅采用当前角色缓存 | Source188 getter/418 exchange/12场景，Native组件及染色12/2、SQL31/26保存/135帧、真实TCP21/11移动/8成功/902帧，含重选和兄弟缓存；[Actions52582441238](https://github.com/panliming666/dof100-rust/actions/runs/52582441238)，最终d571fe44 |
| 399 | 267/268装备锁和705/706位置锁的已知类别真实入口、原无操作/顺序/事务，复用唯一reader | 原HTTP/C4117帧/3保存/卸装2/编辑15（10保存/3拒绝/2无操作、23帧）/已锁C19零保存拒绝/C7-C4恢复4锁，NativeSQL、TCP及Replay4/发送故障4；[Actions52582760047](https://github.com/panliming666/dof100-rust/actions/runs/52582760047)，最终3611ab60 |

398初次CI因单线程libtest把测试名称和通过标记放在同一行，脚本整行grep误判；仅修正静态标记提取并保留精确1通过检查后重跑通过，未修改业务或Source断言。三个本地运行均使用完整且SHA校验的原Source文件，未拼接旧证据；临时资源已清理。

F-113现有叶由组件推进为实际窄范围：16卡级/187窄范围/49组件/358未闭环/3历史失败，合计613唯一叶；203项有实际范围证据，不是全功能完成率。其它消费者及未知类别仍开放，克隆等已有叶增量不重复计数。

经典C1956已冻结原Source18、NativeSQL18/5提交与生产TCP4付费/FIFO拒绝/余额拒绝/新server两类恢复候选，主控待复验合入；发送故障和高等级范围仍在后续开发。临时圣物出售已取得Source51/NativeSQL51，完整TCP继续；普通gear移动成功后保留其它锁的差距已实证并有独立14行候选，均不预记合入。C20、邮件、智慧柱及其余613叶继续推进。

## #391至#395的已冻结交付记录

维护仓库仍为panliming666/dof100-rust，目标C#固定fd72e69992bcdf9cf46257469944832420df8a28。业务dev已到1c29bc20179fccc1324df3dc680503d96883f580，平台依赖dev为8c1ff678fb2ebca99e278070cc865335401cf762。旧68/c1证据保留原pin，下面不提升整卡或613叶计数。

| PR | 已交付效果 | 实际验证 |
| --- | --- | --- |
| 391 | 神话之光490023249材料分类及三类C19存取；Avatar之后/Fatigue之前的独立C4迁移保存；实际穿戴选角快照、宠物发布顺序；真C1切装发送后/ready前恢复锁 | Source43/TCP12，迁移Source18/投影3，NativeSQL18（12尝试/10保存/2触发器回滚/并发单胜者）及完整C4/C7/C4共249帧 |
| 391补充 | Myth与三箱的主N13后恢复其它旧锁；一般main拒绝不恢复、仓库过量重同步恢复；保存后的ACK/getter/发送前缀 | 独立Source17，NativeSQL17/10保存/86帧/2getter/2发送故障，真实TCP13/80帧/6保存；C4仅为该13例前置，不代替另列249帧证据 |
| 394 | C44四契约31/44/2660409/10000388；消费一份并按max(now,旧期限)+三日续期；保存后ACK/CraftChanges/PremiumContracts | Source64/24保存及同连接Source32/16保存；NativeSQL64/TCP32/纯4及共享字符串encoder回归通过，含正3033池与清空后的重复请求 |
| 395 | 供经典罐子原Socket.Available使用的独立平台字节数查询 | Windows本地实socket2例/strictClippy；Windows2022和Ubuntu24.04的fmt/2实socket例/strictClippy全部通过，无宿主业务接线 |

391原仓库fixture为074d8a4171179f62549c109fcd090fe398438f401be952f433aaa793f4fac815；迁移/投影/完整选角fixture为b41efcf63b3b95ba6336838b984c7ff7e93d397423099fe0367e41c6e81d388a；独立锁/故障fixture为ba70657837ddf623714e7f88fb502aae7d69a7fda843846f6541ab57ed72cf36。三份原文件分别验证pin、完整内容和SHA后复用，未拼接或改写。

391生产621eba19的本地三套验证全部通过。最终aa84c611仅补CI的SOURCE_COMMIT环境变量，生产/tools逐字无差异。[仓库与锁Actions52574334677](https://github.com/panliming666/dof100-rust/actions/runs/52574334677)及[迁移Actions52573184178](https://github.com/panliming666/dof100-rust/actions/runs/52573184178)通过。第一次补充CI在生成新17例前因漏传环境变量中止，未作为业务通过证据。

394最终514ee30b本地和[Actions52570538634](https://github.com/panliming666/dof100-rust/actions/runs/52570538634)通过，原fixture c9d59238e2241537991d7fea4143cdaeed2056ccfd03d3f566377707ebcba5f9与producer06eb38d8保持。唯一source_state_json从已实证C1787实现移动，C44在最终physical保存前复用，旧raw CAS及consume/no-op判断不变。

395最终ec0376ce通过[两平台Actions52576230754](https://github.com/panliming666/dof100-rust/actions/runs/52576230754)。宿主和既有workspace保留unsafe_code=forbid；独立无依赖crate只暴露safe available(&TcpStream)，平台私有实现使用固定FIONREAD和真实错误，Linux使用实际variadic ABI。它不代表经典罐子路由或事务已交付。

## 尚未由本批证据闭环

- 新角色首次C4缺失零钱包：新Source实证首个冒险团SaveFile已补AccountCera，同时3次world更新顺序不变；独立最小world no-cera-delta修复正在验证，未预填marker或改变夹具。
- 背包四编辑267/268/705/706：Source15/原NativeSQL15与Replay4/故障4已过，新真实HTTP/C4/卸装备/编辑/重登Source已过，新的Native完整链继续验证。
- 克隆视觉：Sourcegetter188/exchange418/mode0 summary12及Native组件、C19 store31/26保存/135帧已过；完整TCP和旁缓存链继续。实际显示落点为mode0 summary行+12。
- 经典C1956：放置组件Source/Native2544和原抽样分发组件、真实Source17三阶段故障/恢复证据已过，Native服务仍在实现。原Pending文档→角色及receipt→展平文档的三阶段分别保留，不合成单笔SQL。
- C20等其它全局锁调用点、剩余fd72差异以及旧613叶的其余场景仍分别推进。16卡级/186窄范围/50组件/358未闭环/3历史失败只是旧基线分类，不是完成功能比例。
