# 2026-12-30后续交付与实际范围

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
