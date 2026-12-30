# Rust 服务端对齐 C#：剩余功能完整 PRD

版本：1.0｜编制日期：2026-12-27｜范围：100 版本服务端｜交付物：本文档一份。

快速导航：[基准与状态](#scope) · [已有证据与差距](#baseline) · [公共交付契约](#contracts) · [全部主路由](#routes) · [核心业务细分](#functions) · [活动子操作](#activities) · [地图和特殊玩法](#dungeons) · [GM动作](#gm) · [运行管理](#operations) · [源占位行为](#source-noops) · [交付顺序](#delivery) · [覆盖索引](#coverage)。

## 2026-12-29 用户恢复开发：最新 dev 对齐

**2026-12-30 最新实际范围 #565：Rust dev `dad4c25d458a3013813fa30da60d67dd9703efbe`，固定 C# fd72。O029 #565 实际固定原版与 Rust 显式本地 `validate-db`，仅生成独立源格式空库与另一不兼容空库；源版本1原版/原生各两次通过，受控版本2原版和原生各真实拒绝，恢复1后重新通过，外部格式空库各拒绝、不自动初始化或继承本地数据，所有库元数据/world哈希/空表计数及配置不变；专项 [52690522346](https://github.com/panliming666/dof100-rust/actions/runs/52690522346)/job163065934424 全绿。open→narrow；仅100版本本地数据库模式/版本隔离拒绝证据，不含实际部署、其他版本客户端兼容、远程认证或网络能力。 #566 原版本人熊猫真实自然超时、零配对且无奖励 [52690603924](https://github.com/panliming666/dof100-rust/actions/runs/52690603924)/job163066209412 全绿，原版证据 A082 保持 open，不计原生。 分类16/215/49/330/3，231/613（37.7%）有实际范围证据，不等于整项功能完成率；未执行全量回归。**

**2026-12-30 最新实际范围 #562：Rust dev `3d1f0b77df99e6be0b02fa9566f8dd8c63d7b90c`，固定 C# fd72。A024 #562 原版与原生在实际已认证、已就绪的同一生成普通本人角色，现有合法隔离 master+only320 配置，实际 C1715 本人 N1340 原版未领取状态，关闭/重新开启/重选补发及同日抑制，原生7次就绪心跳、2次精确状态、5次无响应，原账户日回执缺失且无玩家物理写入、无通用 N108 扩展。原版与原生两个独立实际专项 [52689759626](https://github.com/panliming666/dof100-rust/actions/runs/52689759626)/job163063465736、job163064123657 全绿。open→narrow；仅当前本人状态读，不含一般活动可见/资格、领取、邮件/礼品/药剂或其他来源，未验收完整活动。 #560 原版3150真实终段后 C46 结算、正常免费卡、回城、真实重选、C34 交付和3151可见 [52689880720](https://github.com/panliming666/dof100-rust/actions/runs/52689880720)/job163063851268 全绿；仅原版证据且未诱发 SQL 回滚，不等于 native terminal/结算或新增叶。 #551 F028 普通本人真实登船及持久冷却已另新增窄范围。分类16/214/49/331/3，230/613（37.5%）有实际范围证据，不等于整项功能完成率；未执行全量回归。**

**2026-12-30 最新实际范围 #551：Rust dev `7060e1cbf488367b1fe28ff6e2fca3ceb0068aa5`，固定 C# fd72。F028 #551 实际原版与原生当前本人普通受控96级角色完成两次真实历史任务与阵营3870，源 C1422/C1449 取得一枚合法持有永久通讯器且12121/12122已完成；实际 C44 登船场景和 ACK/N14/N23/N24 对齐，立即 C507 拒绝、真实 C3 退出与重新认证/C4 后仍拒绝2999ms，源定义边界后 C507 再登船，保留道具、整角色物理状态、旧态/错误/写失败回滚，源原版实际及原生显式受控测试时钟验证毫秒边界，不修改生产时钟。专项 [52689217910](https://github.com/panliming666/dof100-rust/actions/runs/52689217910)/job163061675148 全绿。open→narrow；不含活跃12122使用事实、其他职业角色或其他入口，非全部任务/登船范围。 #550 D035 实际原版/原生第三四房14个源演员事件、真实第五房76175展示加载及安全未完成返回 [52687674500](https://github.com/panliming666/dof100-rust/actions/runs/52687674500)/job163056623786 全绿；D035 既有叶扩展，无第五战斗/结算。#542/#558 真实普通本人建会与两名生成角色入会、实际付款及同公会发送 [52687443221](https://github.com/panliming666/dof100-rust/actions/runs/52687443221)、[52688567772](https://github.com/panliming666/dof100-rust/actions/runs/52688567772) 全绿，F079 既有叶扩展，F080 未实际领取仍 open。#559 真实原版/原生普通教程前置 [52688547746](https://github.com/panliming666/dof100-rust/actions/runs/52688547746) 全绿，F094 尚无原生任务计划/指引闭环。 分类16/213/49/332/3，229/613（37.4%）有实际范围证据，不等于整项功能完成率；未执行全量回归。**

**2026-12-30 最新实际范围 #540：Rust dev `fed2e402fed8a2e2b563f439ae80a566e7c2a164`，固定 C# fd72。F079 #540 真实原版与原生同跑：受控当前本人普通单成员会长，合法测试余额5000，实际原版 C64 固定 SKU103941 支付5000取得一枚合法持有红包，真实 C1297 消耗一枚并按原版锁定4000、5份/24小时，三次正常持久写、两次回滚、错误/重复/重选及原版 list/history 对齐，未领取红包。合并时仅保留另已验 F095 与 F079 不同固定 SKU 两条互斥 C64 入口，本地对应两个目标 fmt/check 通过，合并冲突后的实际原版/原生专项 [52686909195](https://github.com/panliming666/dof100-rust/actions/runs/52686909195)/job163054128428 全绿。open→narrow；不含多成员、其他档位/钱包路径、领取 F080 或跨实例，不宣称全部功能。 #545 A060 原版本人只读 N1565 [52686128237](https://github.com/panliming666/dof100-rust/actions/runs/52686128237)、#547 F219 原版本人默认 N2055 [52686642030](https://github.com/panliming666/dof100-rust/actions/runs/52686642030)、#549 A071 原版本人只读 N2134 [52687121481](https://github.com/panliming666/dof100-rust/actions/runs/52687121481) 真实隔离源专项全绿，均为原版来源证据，保持 open、无新增原生叶。 分类16/212/49/333/3，228/613（37.2%）有实际范围证据，不等于整项功能完成率；未执行全量回归。**

**2026-12-30 最新实际范围 #536：Rust dev `0412c73a79fd5e790200c4bc058bc5f5cc5257da`，固定 C# fd72。F095 #536 在受控生成的普通当前本人50级及130点合法测试余额，实际原版 C64 SKU105955 支付取得一件喇叭并原生 C17 单次正常消耗，真实原版/原生同运行的当前本地已选普通角色回显与仅一个允许的本地生成收件角色收到 N118，方向屏蔽和名册角色零收到；称号进度+1、写失败回滚、重复/耗尽零写、重选重登、其他物理状态不变，专项 [52685219525](https://github.com/panliming666/dof100-rust/actions/runs/52685219525)/job163048598301 全绿。open→narrow；不含其他频道/地城/消息类型/跨实例或真实外部收件人，无自然等级/余额或全功能结论。 #533 原版和原生实际3150第二房五个独立演员、物理状态及首次耐久来源一致，真实进入第三房76173且移动/加载零写、未完成回城rest600 [52685382490](https://github.com/panliming666/dof100-rust/actions/runs/52685382490)/job163049118271 全绿；D035 既有叶范围延伸，不计新叶，无第三房战斗/结算/奖励。 #541 本人真实首次任务、原版3870阵营后第二次动态原版历史计划实际 C1422/C1449，整角色+物理包及帧对齐，12121与12122完成，合法通讯器恰一件、回滚/旧态/错误/重复拒绝，未登船 [52685470429](https://github.com/panliming666/dof100-rust/actions/runs/52685470429)/job163049407773 全绿；F028 保持 open，下一实际登船及冷却。 分类16/211/49/334/3，227/613（37.0%）有实际范围证据，不等于整项功能完成率；未执行全量回归。**

**2026-12-30 最新实际范围 #537：Rust dev `058b3eeadb471ea84f5dea6e651e90713483e437`，固定 C# fd72。G003 #537 显式本地受控现有库读取单一客户端展示设置，只输出原 typed Revision 与 HideStory，固定原源码默认值、6 个持久化场景、9 个合法 JSON 但类型/结构错误 CLI 拒绝及 1 个非法 JSON 被原生数据库 CHECK 拒绝，均无写入、不自动建库；专项 [52685175803](https://github.com/panliming666/dof100-rust/actions/runs/52685175803)/job163048468609 全绿。open→narrow；无远程 GM、跨角色资料、G004 修改权限，未宣称全部 GM 入口。 #538 原版3150第三/第四房14个实际演员事件及第五房真实加载/未完成返回 [52684349621](https://github.com/panliming666/dof100-rust/actions/runs/52684349621)/job163045790815 全绿，源证据不计新增 native 叶。 分类16/210/49/335/3，226/613（36.9%）有实际范围证据，不等于整项功能完成率；未执行全量回归。**

**2026-12-30 最新实际范围 #532：Rust dev `10f911e6af35cd70487515ce47bcc14b086c4e2a`，固定 C# fd72。O008 #532 显式自有私有运行目录锁与规范新路径，本地现有 MySQL 的 REPEATABLE READ READ ONLY 一致性源格式 ZIP，原始物理行交由 O009 检查；真实生成隔离库的并发快照、无 SQL 写、拒绝非法路径/锁/已存在/坏记录和不覆盖发布，专项 [52682960420](https://github.com/panliming666/dof100-rust/actions/runs/52682960420)/job163041243336 全绿。open→narrow；不含可选 solo-profile、真实数据操作、恢复或远程入口。 #528/#535 实际原版与原生首次往期任务及普通阵营3870真实接取、两次合法移动、C33 对话、C34 整体角色结算及回滚/重复 [52683273142](https://github.com/panliming666/dof100-rust/actions/runs/52683273142)/job163042259959 全绿；尚未完成第二往期任务取得通讯器或登船，F028 保持 open。 #534 原版本人两名隔离生成角色真实创建公会、邀请加入、付款购持有红包、发送后本人唯一合法随机份额领取、回滚/重登与重复拒绝 [52683615084](https://github.com/panliming666/dof100-rust/actions/runs/52683615084)/job163043371571 全绿；仅原版证据，F080 保持 open。 分类16/209/49/336/3，225/613（36.7%）有实际范围证据，不等于整项功能完成率；未执行全量回归。**

**2026-12-30 最新实际范围 #515/#527**：Rust dev `45d43f9dd372a5c2edc4fc3b957c4707b5d3964b`，固定 C# fd72。O011 #527 显式本地普通新账号 CLI 使用既有账号创建服务，真实新账号普通认证及拒绝专项 [52681454450](https://github.com/panliming666/dof100-rust/actions/runs/52681454450)/job163036266250 全绿；不自动建立/重置库或修改已有账号，不变更权限。open→narrow；非全部运维、数据库故障和源 CLI 参数完全验收。D035 #515 固定源 SirocoQuestChain.Layouts 汇合 epic-quest-layouts 3150/副本8/第二房76172；在既有 F159 接取和房间入场基础上新增实际原版/原生一个源演员事件、真实经验/成长/耐久/地面及本人进度 N1337、重复零写、未完成 C42 回城/名单清理专项 [52681117111](https://github.com/panliming666/dof100-rust/actions/runs/52681117111)/job163035184227 全绿。open→narrow；独立房间事件/进度范围，不计 F159 新叶，不宣称全部房间/机制或剧情推进、终局结算及奖励；D034 因既有入场已由 F159 记录，D036 因未完成退出不等于独立结算恢复验收，均保持 open。 分类16/208/49/337/3，**224/613（36.5%）有实际范围证据**，不等于整项功能完成率；未执行全量回归。

**2026-12-30 最新实际范围 #524**：Rust dev `6069b4e26bfd78466e440da47e6b1ef8f226fbb9`，固定 C# fd72。F005 实际原版与原生独立本地本人普通认证角色，已合并 #524 原版/原生专项 [52680409016](https://github.com/panliming666/dof100-rust/actions/runs/52680409016)/job163032857703 全绿：真实既有合法频道离开/回连及一次性授权使用，正常退出后无授权、已消费/实际过期拒绝，三次真认证、零额外持久写、当前本人在线归属及重新认证恢复；仅测试既有规则，不更改认证或授权逻辑。open→narrow，未证明真实跨实例、全部频道、UDP 中继或 F049/F055，整项仍未闭环。 分类16/206/49/339/3，**222/613（36.2%）有实际范围证据**，不等于整项功能完成率；未执行全量回归。

**2026-12-30 最新实际范围 #517**：Rust dev `21115df477fde87f6294bcf874125d29966eb895`，固定 C# fd72。F082 原真实公会贡献后，以原版服务显式周界时间在独立 SQL 中验证本人周领奖300枚公会硬币（#510 [52677355665](https://github.com/panliming666/dof100-rust/actions/runs/52677355665)/job163022825589），真实本人普通会长原契约、原版与原生认证入厅及安全返回零写（#514 [52678416558](https://github.com/panliming666/dof100-rust/actions/runs/52678416558)/job163026308465）；#517 以原真实领奖所得本人硬币独立原版/原生服务 SQL 完成五次固定490001533兑换，每次60枚、300→0且产物5，旧凭据、错误/耗尽/写失败无额外写 [52678820604](https://github.com/panliming666/dof100-rust/actions/runs/52678820604)/job163027652516 全绿，open→narrow。显式服务测试周界不视为实际运行时自然周界；尚无真实客户端 C17 周领奖/C21 商品兑换，其他商品/币种、礼包或道具效果、退会及完整功能未闭环。 分类16/205/49/340/3，**221/613（36.1%）有实际范围证据**，不等于整项功能完成率；未执行全量回归。

**2026-12-30 最新实际范围 #493**：Rust dev `adc268942addd9fe0fbe4873ec3a3b411824b578`，固定 C# fd72。#493 F115 原本人已持合法配方2600074实际制作两件2600020，真实普通 C44 消耗一件、持久冷却354（1200000ms）和称号6579进度1，写失败回滚、取消选择、等待入场、立即重复、重选后的拒绝实际原版与原生专项 [52675003121](https://github.com/panliming666/dof100-rust/actions/runs/52675003121) 全绿，组件→窄范围；不发称号、不代表所有药剂或战斗增益。#492 F127本人超量入库失败三帧零写 [52674528928](https://github.com/panliming666/dof100-rust/actions/runs/52674528928)、#499 F184原实券普通C1801付费招募 [52674842114](https://github.com/panliming666/dof100-rust/actions/runs/52674842114)、#498 F159受控3150相邻第二房与安全未完成回城 [52674776356](https://github.com/panliming666/dof100-rust/actions/runs/52674776356) 均是既有叶扩展；#495/#496仅原版专项，不增Rust叶。分类16/204/49/341/3，**220/613（35.9%）有实际范围证据**，不等于整项功能完成率；未执行全量回归。

**2026-12-30 最新实际范围 #491／#489**：Rust dev `81f124498889ecf79cdf149549256e157a53a6ff`，固定 C# fd72。#491 F074 本人普通会长真实建会、捐款及原契约后，公共结晶体制作1004开始（支付1万公会资金）与到期前取消不退款、同回执重放/撞号/写失败/重选实际原版事务和原生 TCP/SQL [52673810647](https://github.com/panliming666/dof100-rust/actions/runs/52673810647) 全绿，open→narrow；未实现计时完成、结晶体/物品发放或其他福利权限。#489 R014 普通 C1409 只选择制作目标、原职业选项源静态与原生 SQL/TCP [52673726253](https://github.com/panliming666/dof100-rust/actions/runs/52673726253) 全绿，既有 fd72 差异范围而非613原叶；#490 相邻3150仅原版专项，无新增原生叶。分类16/203/50/341/3，**219/613（35.7%）有实际范围证据**，不等于整项功能完成率；未执行全量回归。

**2026-12-30 最新实际范围 #478/#481**：Rust dev `20a57f3cc7647732115098e4d4a532fb805a822c`，固定 C# fd72。#478 原版真实引导券与普通付费重复招募所得已持胶囊，本人普通暖城镇 C1802 首次升级，实际原版/Native 隔离服务与原生 TCP/SQL [52672438510](https://github.com/panliming666/dof100-rust/actions/runs/52672438510) 全绿，F185 组件→窄范围；仅首次一胶囊，首次里程碑另有服务 SQL，非全部等级/里程碑原生入口。#481 F159 既有窄范围扩展为原普通3150首房实际入场、未完成回城及重选 [52672753109](https://github.com/panliming666/dof100-rust/actions/runs/52672753109) 全绿，不开放战斗或结算。分类16/202/50/342/3，**218/613（35.6%）有实际范围证据**，不等于整项功能完成率；未执行全量回归。

**2026-12-30 最新实际范围 #476**：Rust dev `bb8c29699fdcce8b4ff1730aabc5bc921cc04e11`。本人真实建会、普通捐款、固定Lv1设施契约原版实际事务与原生TCP/SQL全绿，F073 open→narrow；#485 腰装132既有叶内扩展，#484原版持久药剂取得/使用专项非Rust业务。分类16/201/51/342/3，**217/613（35.4%）有实际范围证据**，不等于全部功能完成；未执行全量回归。

**2026-12-30 最新实际范围 #482**：Rust dev `a912c0a8dd0fa12942c13e6a733d543abc18b498`。F188 普通首层合法开始/停止/失败/退出清理实际原版与原生专项通过，open→narrow；#477/#480 同类永久装扮、#479 十二普通已购物品均既有叶内扩展；#483 原版初装分解证据尚非 Rust 业务交付。分类 16/200/51/343/3，**216/613（35.2%）有实际范围证据**，仅16项为卡级证据，不等于整项完成比例；未执行全量回归。

**2026-12-30 六路最新 #460/#471/#473**：Rust `c2c93bc39688ff2c5c8cad9396ad57874cd7f5ac`。#460由旧68源完整状态不符定位到fd72真实新增字段，改当前固定源 opt-in、原完整状态断言不放宽，真实原版/原生引导取得十券及普通付费单招募实际隔离SQL[52666623486](https://github.com/panliming666/dof100-rust/actions/runs/52666623486)全绿，F184未闭环→窄范围。#471 两批同类原固定永久帽/发共264个商品明确源价格及实际独立SQL通过，#469四原普通已购物品使用实际SQL通过，均既有叶内扩展；#470原版3150六房间及首房静态序列化、#472原版普通Arad第一层开始停止及连接清理、#473十二项源商店使用均只是原版真实证据，未证明相应Rust新增行为。613分类16/199/51/344/3、215/613（35.1%）有实际范围证据。未执行全PRD回归。

**2026-12-30 六路最新 #466/#467**：Rust `8b0e96ee46e9dea21d26086a14fe6b5d225470da`，C#仍固定fd72。#462 已知普通道具实际源购买/独立原生SQL消费、#464 三种普通付费染色材料、#467 十二款同类永久帽子、#466 一二觉称号均已实际专项通过并合入；不重复增加既有叶。#463 真正普通3149交付后3150接取/重选的源+Native实际隔离 TCP/MySQL 专项[52664585345](https://github.com/panliming666/dof100-rust/actions/runs/52664585345)通过，F159组件→窄范围；未实现3150原生正式入场及战斗。613分类16/198/51/345/3，214/613（34.9%）有实际范围证据，未全量回归。F184独立实际引导回归仍需定位，不把失败候选记完成。

**2026-12-30 本轮最新 #461**：Rust `236f3abe3e7aa4852fa0074b54a6ede2bfcef89a`。#456 三本人显示修正、#457 原普通技能重置称号实际隔离SQL、#458 原版3150证据、#459 两默认关闭活动拒绝已交付；#461仅固定普通单件永久装扮实际SQL服务（[52663127498](https://github.com/panliming666/dof100-rust/actions/runs/52663127498)）通过，F142组件→窄范围。613叶分类16/197/52/345/3，共213/613（34.7%）有实际范围证据。其他SKU/完整C64、Arad首次招募隔离SQL和Rust3150重选待后续专项，不把原版证据或失败候选当Rust完成。完整回归未执行。

**2026-12-30 六路恢复批（固定 fd72）**：本批新增 7 项独立只读/偏好展示组件，未接入实际宿主；另将已合并的智慧 D010–012 分阶段证据和历史 F169 普通称号领取证据逐叶复核映射。613 项分类 16 卡级 / 196 窄范围 / 53 组件 / 345 未闭环 / 3 历史失败，共 212 项（34.6%）有实际范围证据；新增的 4 项窄范围全部是旧证据归类修正，不是本批新增完成。其余范围仍开放；见 [六路恢复批交接与证据](PRD_SIX_WORKER_RESUME_20261230.md)。全量回归仍未执行。

**2026-12-30最新批次 #451–#453**：业务dev09599c212319c8724991f377a23ffd651c2a40d9，C#远端dev再次核实仍fd72。九种觉醒券原C507入口、智慧实际断线重登及关闭活动后的旧战令账号C4已由Root独立验证合入；451/452补充Actions完整通过，453运行中。职业/50与75阈值、开启2520的C4、智慧死态请求及其余叶继续开发，未合入证据不提前算完成。613分类仍16/192/46/356/3、208项范围证据，见[最新交付记录](PRD_LOCAL_DELIVERIES_20261230.md)。

**2026-12-30最新批次 #446–#449**：业务dev为38c3256d69eb8a4ea6a6a1b147d100dbb133290f。嵌套两子盒五装备/连续父子开启、智慧死亡复活、正池加复活币组合均已验收合入。#448已独立复现并隔离Source活动文件串用，完成券完整九项Linux52653507874全部通过，生产C4门禁未改。613分类仍16/192/46/356/3、208项范围证据，新增场景不重复加叶；详细终态见[交付记录](PRD_LOCAL_DELIVERIES_20261230.md)。

**2026-12-30最新批次 #432/#442/#443/#444**：业务dev为c80850e3bcc3f520313b9453d3947e84123dd8f2，C#远端dev重新核实仍为fd72。智慧付费入场/拾取/携宠/公会分阶段结算及正固定材料池热修已合入；17种装备槽券双入口和8111随机礼包/后续满包整单回滚已取得主控实际SQL/TCP证据。F-120、F-118各从组件推进窄范围一次，613唯一叶分类16/192/46/356/3，208项实际范围证据不是完整功能完成率。智慧四套、随机两套和正池专项补充Actions通过；完成券远端最后一项authority TCP仍在定位，保留完整失败记录，不计作全绿。精确边界见[交付记录](PRD_LOCAL_DELIVERIES_20261230.md)。

**2026-12-30最新增量 #440**：业务dev为5b9fbdad72ea85ddaf53a0bea46466118407c0d2。三种普通父级选择礼包的六个选项已由主控复核规划45、SQL34/53帧、TCP31/50帧及独立旧凭据/旁角色SQL3/TCP121帧，共享改造礼包回归亦通过，按本地验收为主合入；两套Actions继续补充核查，尚未记作通过。F-117从组件推进窄范围一次，613唯一叶当前16卡级/190窄范围/48组件/356未闭环/3历史失败，206项有实际范围证据，不是全功能完成率。其它礼包家族仍开放；三组继续F-118、F-120和智慧C43，见[最新交付](PRD_LOCAL_DELIVERIES_20261230.md)。

**2026-12-30最新增量**：dev为57e6dfe9ff7063846fdf1d8d1fa756b2581dc1e6。#438补齐可信无操作员文件的固定关闭活动配置下，保留旧成长报名的C6实际3命令/21帧；主控及最终Actions通过。它扩展F-020既有窄范围，613分类16/189/49/356/3不变。后续为F-117、F-120及智慧C43/神话词条，未合草稿不记完成，见[最新交付](PRD_LOCAL_DELIVERIES_20261230.md)。

**2026-12-30最新核实**：dev为6c25f75743464846437d74224ef8a60487ae6e7a。#435旧特殊角色C6/名单转换及事务回滚经主控40命令/273帧、独立旧保护回归及三套最终Actions通过；F-020首次推进实际窄范围。此前#434已交付35种改造盒C160。613分类现为16/189/49/356/3。当前继续活动关闭旧注册边界、智慧C43/guild、F-120双入口；智慧携宠虽七套本地/两套CI通过仍按未闭环支线保持草稿。精确证据见[最新交付](PRD_LOCAL_DELIVERIES_20261230.md)。

**2026-12-30最新增量**：业务dev为1749805588113bf22a14aa7d08bc3fe67f135c10。#427黄金胶囊升95后的同户双连接共享与actor刷新已独立实际TCP城镇527帧/副本580帧及最终Actions通过；精确范围见[最新交付](PRD_LOCAL_DELIVERIES_20261230.md)。智慧实际宿主、F-121 C160/C510礼盒及其余叶持续开发。保护类别目录通过只代表有限分类provider，613分类仍16/187/49/358/3；以下保留早期状态。

**后续源更新**：远端C#已确认到`fd72e69992bcdf9cf46257469944832420df8a28`。当前目标及13组新增差异详见[新版源开发清单](PRD_SOURCE_DELTA_FD72_20261229.md)。最新业务dev为3cb609f10a1423e4e87b0beede87373fe0cf627b（#422/#424类别及425单会话升95已交付），详见[最新交付](PRD_LOCAL_DELIVERIES_20261230.md)。613叶保持唯一，仅已明确映射的新实际证据调整分类，不将该比例当作新版总需求完成率。旧pin和验收记录保留；本地完整验证优先，Actions补充。合法升95、智慧柱真实服务及剩余Gift目录类别仍开发；#413仅host=false组件，不计作智慧柱完整服务完成。

用户已明确恢复完整目标。Rust 起点为 `86ff9fe2bba098d31545a0f4da326bcaddd792c1`，本轮 C# 新功能目标更新为最新 dev `c1a8d2be81b08db83ca07f8595bc9188253f1f09`。下方旧源 `68d38fbd` 的描述与专项记录作为历史依据保留，新版修改需明确补充本轮源差异，旧证据不自动升级。当前主控加三个子 agent 在可用名额内并行实现会话选项、个人仓库交换和技能快捷栏排序，具体队列见 [本轮恢复记录](PRD_RESUME_20261229.md)。

当前 613 个独立叶分类为：16 卡级、189 实际窄范围、49 组件/静态、356 未闭环、3 历史失败。F116金币契约与F113锁编辑由组件推进窄范围；F121的35盒C160经#434、F020旧角色删除范围经#435从未闭环推进窄范围。已有叶新增变体不重复计数。有实际范围证据为205项，这不是全部功能完成率。逐叶分类及本次证据见 [机器可读进度](PRD_PROGRESS_20261229.json)。

已合入 #362 设置/排序、#365 增幅书、#361 个人仓库、#364 六功能、#367 称号宝珠、#368 首次进城/切装和 #369 金币契约。已继续合入#371至#381，最新业务dev为`c8351150f163c151d4f4d041fa8ed85c55bc6cf4`，具体Source/SQL/TCP及Actions见[本地交付记录](PRD_LOCAL_DELIVERIES_20261229.md)。用户最新授权启用本地完整专项，Actions 补充验证最终候选；此前 Actions-only 要求已被取代。以下“暂停”章节和旧分类表均为历史快照，本节及逐叶最新状态优先。

## 2026-12-29 16:36 最新开发状态（暂停快照）

**状态更新时间：** 2026-12-29 16:36（北京时间）。应用户要求，六个子 Agent 已停止（5 个已中断、1 个已结束），自动巡检已暂停；停止时未启动新的 PR 或 CI。保留所有已合入 dev 的成果，不部署，也未进行最终全量回归。

**最新 Rust dev：** [`fafb4ca92cc804d41d0ea9aa38a09974b01e4cb6`](https://github.com/panliming666/dof100-rust/commit/fafb4ca92cc804d41d0ea9aa38a09974b01e4cb6)，包含 #359 开发提示修订；最近功能组件 #358 合并提交 `932034ad46125a7d6bff51e972bec18062a62640`。C# 固定参考仍为 `68d38fbd5e2a26e6cbef6a500325a27299ddac1f`。仓库恢复入口为 [AGENTS.md](https://github.com/panliming666/dof100-rust/blob/dev/AGENTS.md) 和 [恢复快照](https://github.com/panliming666/dof100-rust/blob/dev/docs/PRD_RESTART_STATUS.md)。

### 按独立 PRD 叶逐条去重的证据状态

| 最新状态 | 数量 | 含义 |
| --- | ---: | --- |
| 卡级有针对性验收证据 | 16 | 已有卡级专项证据，完整 PRD 最终回归仍未执行。 |
| 实际范围证据（窄范围） | 185 | 已有实际源/Rust 对齐或真实业务范围证据，不代表该叶全部子条件闭环。 |
| 仅组件/静态证据 | 51 | 仅可确定的独立组件或静态行为；不代表真实服务入口或整项验收完成。 |
| 已审计未闭环 | 358 | 已审计但缺完整证据、存在前置/范围阻塞或尚未完成；不等于完全没有代码。 |
| 历史专项失败、未闭环 | 3 | 既有失败尚无新的完整通过证据。 |
| **合计** | **613** | F 251、A 155、D 120、G 49、O 38；R 父路由及 X 契约不重复计数。 |

**有实际范围验收证据：201/613（32.8%）。** 这不是完整功能交付率。此前恢复快照汇总为 52 项组件、357 项未闭环；本次依据完整 613 叶明细去重时，只能定位 51 项独立组件，尚有 1 项历史汇总与明细差异未能明确映射。为避免重复计算，本文按可定位逐项明细保守记为 51/358，实际范围证据 201 不变。未新增测试以强行填补差额。

### 最近关键交付与边界

- [#346](https://github.com/panliming666/dof100-rust/pull/346)、[#352](https://github.com/panliming666/dof100-rust/pull/352)、[#353](https://github.com/panliming666/dof100-rust/pull/353)、[#354](https://github.com/panliming666/dof100-rust/pull/354)：F201/F202 普通符文重锻及重调实际响应、独立冷却和材料守恒得到对应窄范围验证，不代表其它模板或全部工坊玩法。
- [#355](https://github.com/panliming666/dof100-rust/pull/355)：R-184 普通提取数量纯计算组件，本地 Rust 4 项及原 C# 49 个数量案例、4 个不支持类别通过；无实际分解、发放或资格变更。
- [#356](https://github.com/panliming666/dof100-rust/pull/356)：C# + 隔离 MySQL/Socket [专项](https://github.com/panliming666/dof100-rust/actions/runs/52477296651) 通过，确认已知普通回城同次状态；没有新增 C191 请求或 Rust 生产路由，不能把它算作 C191 实际响应验收。
- [#357](https://github.com/panliming666/dof100-rust/pull/357)、[#359](https://github.com/panliming666/dof100-rust/pull/359)：持久恢复 prompt 与快照；固定 C# 源码和合法前置足以明确行为时直接开发 Rust，不把每项额外 C# 联调作为开工门槛。
- [#358](https://github.com/panliming666/dof100-rust/pull/358)：A090 期限显示纯投影，保留原始 i64、显示限制为非负 i32，八个边界以及本地格式/严格检查通过；未接入实际活动、权益或服务端响应。以上合并分支已核实清理。

### 恢复时的工作方式（目前暂停，不自动拉起）

本地优先用仓库已有工具链恢复脚本，做受影响模块的编译、纯逻辑和局部测试；MySQL 和 Socket 独立集成验证走已有隔离 GitHub Actions，完整 PRD 全部实现后才运行全量回归。C# 已经客户端联调，明确合法源行为直接对齐 Rust，不另行要求用户截图或重跑每项 C#。恢复时先确认最新 dev、待处理 PR、实际 Actions 状态与本次暂停范围，再由用户恢复开发。文档以下原始功能描述、合同和完成条件保留不变，每个独立叶增加本次逐项状态标签。


<a id="scope"></a>

## 1. 目标、基准与状态解释

目标是让现有 100 客户端在 Rust 服务端获得与已经联调的 C# dev 相同的响应和业务结果。对齐对象包括请求能否被接受、回包内容与先后顺序、客户端可见变化、持久数据、失败后的保留结果、重试、跨日跨周、换角及断线恢复。仅移植业务公式或返回成功码不构成功能交付。

本文记录开发停止时的剩余交付范围。所有子 agent、子会话开发均已停止；本文不启动开发、不触发测试、不推送、不合并、不部署。未来若恢复实施，以两仓库 dev 为主线，重新确认期间的 dev 变更。

| 对象 | 冻结基准 | 用途 |
|---|---|---|
| C# 对照 | [68d38fbd5e2a26e6cbef6a500325a27299ddac1f](https://github.com/panliming666/dof100/tree/68d38fbd5e2a26e6cbef6a500325a27299ddac1f) | 唯一业务和响应基准；本地源为 rust-parity-audit/csharp |
| Rust 已交付 dev | [8b1fd53184feca002dfa28be22a372fc1ad9311f](https://github.com/panliming666/dof100-rust/tree/8b1fd53184feca002dfa28be22a372fc1ad9311f) | 判断已经交付内容的基准 |
| Rust 候选 | `5c522e9321f460a6e1893b8f4cafa5375029e7b5` | 未合入；局部绿色及完整门禁部分完成不等于交付 |
| Rust 工作副本 HEAD | `6e0092958e570a7d6e33570de176a80ac49fd234` | 含候选后的观察改动；不作为 dev 已实现基准 |
| 独立城镇恢复候选 | `ad6c52f64473e3f0cbcbee1c3be9a094616d6121` | 准备阶段失败；不计成功或已实现 |

**计数口径**：下文 R 是主路由需求，F 是内部业务分支，A 是活动子操作，D 是特殊玩法阶段，G 是 GM 动作，O 是运行维护，X 是公共交付契约。父路由与子分支存在包含关系，因此总条数是可追踪的需求/验收项数，不能相加后宣称有同样数量“完全未开发的独立功能”。源中的辅助方法、837 个文件、物品数据行、任务数据行也不直接等于功能数。

| 状态 | 认定与剩余工作 |
|---|---|
| 已验证基线 | 仅证据中明确覆盖的路径已通过；继续保留，未覆盖变体仍进入本 PRD |
| 候选未交付 | 代码或局部门禁存在，仍需接入、修复、完整验证及合入 dev |
| 部分基础／待闭环 | 有组件或基础链路，仍需补本条参数、状态、异常及原生宿主链路 |
| 待核对／实现或接入 | 没有本条完整交付证据；先复用现有实现，再补缺，避免重复重写 |
| 源占位／固定拒绝／静默 | 必须保持源行为；不把源未开放的能力列成应自行扩展的产品功能 |

“未建立交付证据”描述验收缺口，并不等同于已经证明所有相关 Rust 文件都不存在。本文只把已取得并复核的证据计为完成；停止时运行中的检查不继续追踪，不推定其后来结果。

<a id="baseline"></a>

## 2. 已有交付证据与当前关键差距

Rust dev `8b1fd53` 的既有 Actions [52087595311](https://github.com/panliming666/dof100-rust/actions/runs/52087595311) 已复核 106/106 项，119 个额外必需标记无缺失；既有真实 TCP 归档覆盖 204 个 profile、222 个入口场景、41,302 帧。这些数字描述测试实例，不能解释为全部主路由、所有地图或完整客户端业务均已覆盖。复核记录为 [native-host-8b1fd53-review.json](../native-host-8b1fd53-review.json)。

候选 `5c522e9` 的 focused run [52092481727](https://github.com/panliming666/dof100-rust/actions/runs/52092481727) 中选角 31 项、战斗 14 项日志成功，翻牌 17 项组失败；战斗 14 项已有独立复核，选角完整独立复核尚未收口。完整 128 项 run [52092481667](https://github.com/panliming666/dof100-rust/actions/runs/52092481667) 在暂停时仍未形成完整业务通过结论。城镇恢复 run [52092831441](https://github.com/panliming666/dof100-rust/actions/runs/52092831441) 在准备阶段失败。保留这些事实，不能用候选代码存在或构建通过代替对齐通过。

| 工作包 | 已有基础 | 仍需达到的产品效果 | 优先级 |
|---|---|---|---|
| 登录、名册、选角进城 | 基础认证、创建、初始进城及大量组件门禁 | 同连接同角色/跨角色、真实新账号 Arad 初始化、选角分阶段提交和发送失败完整一致 | P0 |
| 跨日、权益、租赁 | dev 默认权益与候选日刷实现 | 命令前旧角色刷新、只更新成功行、Buff 发送时点、租赁仅展示重发 | P0 |
| 城镇与落点 | 基础城镇与独立恢复候选 | last_public_town 在 C7/断线/赛丽亚出门/C36/副本入口中正确保存采用 | P0 |
| 普通战斗、拾取、翻牌、退出 | ordinary3 等组件与若干原生路径 | C39/46/69/70/71/72、自动翻牌、退出包装、所有允许地图及失败前缀完整闭环 | P0 |
| 背包、仓库、邮件 | 投影/目录/状态组件 | 真正存取、消费、领取、删除、并发及实例元数据，统一接入生产宿主 | P0 |
| 任务、职业、技能 | 初始职业、部分任务和教程 | 全源职业/主线/分支、所有任务目标、后续技能与奖励同步 | P0 |
| 打造、商城、拍卖、交易 | 若干领域与协议适配组件 | 每种操作独立成本、产物、界面回执及双边资产闭环 | P1 |
| 社交、公会、组队、UDP | 若干名单/展示基础 | 完整管理操作、多人发布和真实 UDP 中继；native-host 中继仍需接入 | P1 |
| 活动、特殊副本、GM与运维 | 各类目录/组件不一 | 本文逐条实现或接入；动态运营、全部开放玩法及管理入口验收 | P1/P2 |

<a id="contracts"></a>

## 3. 每项功能统一遵守的交付契约

#### X-001 响应逐帧一致

- **要求**：相同初始库、配置、资源、请求和可控时间下，比较包方向、类型、opcode、压缩标记、长度、字段、文本编码、顺序、重复数及静默。随机或真实时间字段只在已识别字段上比较合法范围与被消费的真实观察值，不屏蔽整包或整个文档。

- **适用**：下文所有相关需求，细分卡片的特有规则同时生效。

#### X-002 生产入口真实可达

- **要求**：所有客户端功能必须从 apps/native-host 的实际 HTTP/TCP/UDP 入口到达业务和真实 MySQL。旧 apps/server、直接领域调用、目录读取或测试专用处理器的成功仅是基础；生产运行不得依赖 C# 进程、预录响应或预期文件。

- **适用**：下文所有相关需求，细分卡片的特有规则同时生效。

#### X-003 独立提交和部分成功

- **要求**：角色行、账号、世界、邮件、活动、Journey、Arad 等必须遵守源各自的提交和回执边界。源允许前一保存成功、后一保存失败时，保留同样的前缀结果；不能为简化统一回滚，也不能在源共同校验处提前消费。

- **适用**：下文所有相关需求，细分卡片的特有规则同时生效。

#### X-004 原始存档与并发

- **要求**：保留源原始 JSON 与 hidden revision/CAS 行为，包括空白、未知字段、escaped 键、头部变更而原串相同、旧存档及其他角色。禁止无关 Getter 或只读请求顺带规范化全库；冲突采用源刷新、重试或失败路径。

- **适用**：下文所有相关需求，细分卡片的特有规则同时生效。

#### X-005 当前角色和所有权

- **要求**：账号、角色、peer、在线持有者、队伍、房间、交易、牌局、地面物和管理目标始终匹配；旧会话迟到包不改变新角色。范围是源实际共享范围，不能每条连接各自维护一份权威。

- **适用**：下文所有相关需求，细分卡片的特有规则同时生效。

#### X-006 资产守恒与请求重试

- **要求**：物品实例、数量、金币、Cera、材料及奖励凭据按原消费/保存时点核算。覆盖重复、并发、满包、超限、过期、锁定及数据库失败。一次合法业务只获得源规定次数的收益；源允许分步完成时记录真实部分结果。

- **适用**：下文所有相关需求，细分卡片的特有规则同时生效。

#### X-007 时间与随机

- **要求**：分别使用源的UTC、服务日、周起点、tick 冷却、真实运行计时、到期秒和显示时长；不能统一替换成自然日零点。相同周期不反复重置或重抽，未来周期与坏类型按源 Getter。随机调用数量和顺序影响后续状态时也要保留。

- **适用**：下文所有相关需求，细分卡片的特有规则同时生效。

#### X-008 发送失败前缀

- **要求**：在每个有业务副作用的 SendAsync 前后检查状态和物理记录。包括被源捕获的发送异常、继续保存及下一次直接发送关闭；不能全部映射为“立即回滚并退出”。生成消息时消费的集合或游标也属于时序。

- **适用**：下文所有相关需求，细分卡片的特有规则同时生效。

#### X-009 完整目录

- **要求**：完整迁移职业、任务、地图拓扑、房间、物品、配方、随机池、活动、掉落、商城及通知资源；建立ID集合、记录数、关系和散列对照。数据行作为目录覆盖对象，复杂职业或玩法独立分支仍单独验收。

- **适用**：下文所有相关需求，细分卡片的特有规则同时生效。

#### X-010 失败语义

- **要求**：错误长度、未知子操作、错误状态、无权目标、缺资源与业务失败采用源错误码、原提示或静默。返回失败后是否补发列表、背包、任务或反馈也要相同；不用统一成功或统一错误替代。

- **适用**：下文所有相关需求，细分卡片的特有规则同时生效。

#### X-011 客户端可见闭环

- **要求**：每个按钮或操作必须使原客户端退出忙状态并看到实际新数据。本人视图、其他玩家可见外观、名单、队伍、属性、钱包和重登结果同步符合源；接口一致与图形实机结论分别记录。

- **适用**：下文所有相关需求，细分卡片的特有规则同时生效。

#### X-012 验收必须绑定 dev 提交

- **要求**：未来恢复实施后，仅在 GitHub Actions 编译、测试及运行 .NET/Rust/MySQL 对照；当前不执行。门禁产物记录两个SHA、资源散列、用例数、必须标记、原始包、SQL前后状态及失败明细，独立复核后才合入 dev。

- **适用**：下文所有相关需求，细分卡片的特有规则同时生效。

#### X-013 功能完成的证据模板

- **要求**：每条卡片应有：实现提交、原生入口、正常用例、边界/失败用例、重试/并发用例、跨日/重登用例（适用时）、Source期望来源、Actions链接、产物散列和复核结论。不适用项写明原因，不能空着默认通过。

- **适用**：下文所有相关需求，细分卡片的特有规则同时生效。

#### X-014 当前 PRD 的执行边界

- **要求**：本 PRD 只定义产品效果与验收。未恢复开发前不分派子 agent、不触发 Actions、不删除分支、不部署。PVF 后续查询编辑仍通过 AradForge；实际客户端回归仍通过用户指定 dnf-test 流程，双方授权与任务范围分别处理。

- **适用**：下文所有相关需求，细分卡片的特有规则同时生效。

<a id="routes"></a>

## 4. 主客户端路由：全部 226 组

以下按模块归类，R 编号按 C# 原始分发顺序固定。每条列出完整 case 条件及直接处理函数；不能丢掉 when 条件，也不能忽略第 5 节细分卡片。这里的路由是父需求，不与子分支重复计算业务工作量。

### 4.1 收藏与展示

#### R-001 收集箱查询与变更

- **优先级／状态**：P2；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **入口**：`1015 or 1016 or 1017 or 1018`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：按1015—1018各操作更新对应收集箱，客户端看到正确箱页、已放入内容、可用次数及变更后的物品视图。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:2543](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L2543)；处理入口：[GameServer.CollectBox.cs:42](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.CollectBox.cs#L42)

### 4.2 任务与剧情

#### R-002 聊天触发剧情续接

- **优先级／状态**：P0；已有部分 dev 基础或组件证据；本条完整范围仍待逐项闭环。

- **入口**：`17 when RequestStoryResume(body)`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：识别原版剧情继续请求，恢复当前未完成剧情步骤、NPC对白或场景；完成的步骤不重复发奖。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:2546](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L2546)；处理入口：[GameServer.StoryRequirements.cs:162](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.StoryRequirements.cs#L162)

#### R-007 神职者专用请求

- **优先级／状态**：P0；已有部分 dev 基础或组件证据；本条完整范围仍待逐项闭环。

- **入口**：`17 when PriestRequest(s,body)`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：识别祭司相关对白命令，执行原版NPC状态和剧情推进，按原条件发出提示或任务后续。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:2555](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L2555)；处理入口：[GameServer.WeddingTrial.cs:22](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.WeddingTrial.cs#L22)

#### R-021 试炼手动交付

- **优先级／状态**：P0；已有部分 dev 基础或组件证据；本条完整范围仍待逐项闭环。

- **入口**：`17 when TrialTurnInInput(s,body)`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：只在原版识别的试炼交付请求中完成当前交付步骤，扣除要求并发出原有结果和后续任务通知。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:2572](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L2572)；处理入口：[GameServer.RaidMissionLink.cs:49](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.RaidMissionLink.cs#L49)

#### R-057 任务兑换

- **优先级／状态**：P0；已有部分 dev 基础或组件证据；本条完整范围仍待逐项闭环。

- **入口**：`1561`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：依据原任务兑换表校验任务、材料和领取条件，扣材料并授予目标奖励，更新任务与背包视图。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:2660](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L2660)；处理入口：[PurifiedSoul.cs:130](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/PurifiedSoul.cs#L130)

#### R-108 教程升级确认

- **优先级／状态**：P0；已有部分 dev 基础或组件证据；本条完整范围仍待逐项闭环。

- **入口**：`475`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：先应答C475，按教程条件把不足2级角色补到原经验门槛，再刷新经验、技能和可接任务；非教程不虚构额外经验。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:2858](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L2858)；处理入口：`AddExp`（见主分发原调用），[CharStore.cs:585](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/CharStore.cs#L585)，[GameServer.SkillTraining.cs:9](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.SkillTraining.cs#L9)

#### R-111 往期任务操作

- **优先级／状态**：P0；已有部分 dev 基础或组件证据；本条完整范围仍待逐项闭环。

- **入口**：`1422`；`1449`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：分别按1422、1449处理往期任务查询或变更，遵守角色等级、完成状态和原任务目录。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:2956](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L2956)；处理入口：[GameServer.PastQuests.cs:7](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.PastQuests.cs#L7)

#### R-136 接受任务

- **优先级／状态**：P0；已有部分 dev 基础或组件证据；本条完整范围仍待逐项闭环。

- **入口**：`31`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：验证任务存在、可接条件、互斥、上限及活动分支，按源分别保存已接任务、账号共享和剧情状态，发送任务及背包变化。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:3649](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L3649)；处理入口：[GameServer.ActivityReceipts.cs:22](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.ActivityReceipts.cs#L22)，[GameServer.cs:293](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L293)，[GameServer.QuestRewards.cs:206](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.QuestRewards.cs#L206)，[GameServer.WeddingTrial.cs:44](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.WeddingTrial.cs#L44)，[WorldTreeStory.cs:44](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/WorldTreeStory.cs#L44)，[LevelStory.cs:66](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/LevelStory.cs#L66)，[LevelStory.cs:47](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/LevelStory.cs#L47)

#### R-137 放弃任务

- **优先级／状态**：P0；已有部分 dev 基础或组件证据；本条完整范围仍待逐项闭环。

- **入口**：`32`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：校验任务当前已接和可放弃条件，移除允许的任务及相关临时状态，保留源要求的任务物品变化和同步顺序。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:3747](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L3747)；处理入口：[QuestObjectives.cs:201](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/QuestObjectives.cs#L201)，[GameServer.QuestRewards.cs:206](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.QuestRewards.cs#L206)，[GameServer.cs:293](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L293)

#### R-138 NPC与剧情交互

- **优先级／状态**：P0；已有部分 dev 基础或组件证据；本条完整范围仍待逐项闭环。

- **入口**：`33`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：按C33的具体任务、NPC和场景分流，推进原剧情、问答、称号、试炼及任务对话；禁止一次通用确认跳过阶段。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:3793](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L3793)；处理入口：[GameServer.FactionQuestion.cs:15](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.FactionQuestion.cs#L15)，[GameServer.cs:2434](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L2434)，[GameServer.DazzlementBox.cs:112](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.DazzlementBox.cs#L112)，[GameServer.SirocoQuestChain.cs:124](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.SirocoQuestChain.cs#L124)，[TitleBook.cs:258](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/TitleBook.cs#L258)，[SiroccoTrials.cs:95](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/SiroccoTrials.cs#L95)，[GameServer.EnlightenmentScroll.cs:7](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.EnlightenmentScroll.cs#L7)，[GameServer.AwakeningDialogue.cs:15](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.AwakeningDialogue.cs#L15)，[GameServer.NpcQuests.cs:166](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.NpcQuests.cs#L166)，[CharStore.Wisdom.cs:7](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/CharStore.Wisdom.cs#L7)

#### R-139 完成任务

- **优先级／状态**：P0；已有部分 dev 基础或组件证据；本条完整范围仍待逐项闭环。

- **入口**：`34`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：按当前任务目标、材料、等级和原分支完成任务，消费任务条件并发放奖励，保存完成记录、后续剧情和技能变化。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:3903](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L3903)；处理入口：[LevelStory.cs:47](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/LevelStory.cs#L47)，[GameServer.ActivityReceipts.cs:15](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.ActivityReceipts.cs#L15)，[GameServer.EnlightenmentScroll.cs:18](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.EnlightenmentScroll.cs#L18)，[GameServer.AwakeningDialogue.cs:26](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.AwakeningDialogue.cs#L26)，[GameServer.SirocoStory.cs:26](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.SirocoStory.cs#L26)，[GameServer.QuestRewards.cs:11](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.QuestRewards.cs#L11)

#### R-144 过场完成与教程药剂

- **优先级／状态**：P0；已有部分 dev 基础或组件证据；本条完整范围仍待逐项闭环。

- **入口**：`143`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：按C143请求区分教程药剂、动画已读及账号标记，成功后发送对应回执及首轮就绪通知，重复回报保持幂等。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:4087](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L4087)；处理入口：[GameServer.Tutorials.cs:15](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.Tutorials.cs#L15)，[CharStore.Cutscenes.cs:23](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/CharStore.Cutscenes.cs#L23)，[CharStore.Cutscenes.cs:75](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/CharStore.Cutscenes.cs#L75)

#### R-162 教程Boss检查

- **优先级／状态**：P0；已有部分 dev 基础或组件证据；本条完整范围仍待逐项闭环。

- **入口**：`117`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：根据实际教程房间和Boss状态处理C117，完成原允许的教程步骤或回复原检查结果，不重复发放完成奖励。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:6191](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L6191)；处理入口：[GameServer.Tutorials.cs:78](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.Tutorials.cs#L78)

### 4.3 商店与兑换

#### R-003 节日商店路由

- **优先级／状态**：P1；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **入口**：`21`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：依据角色位置、商店标识和活动开关打开对应节日商店；后续购买使用该活动的商品、价格和限购规则。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:2549](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L2549)；处理入口：[GameServer.FestivalRoutes.cs:71](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.FestivalRoutes.cs#L71)

#### R-123 购物篮统一结算

- **优先级／状态**：P1；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **入口**：`64`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：按购物篮商品类型分别进入原Cera、金币、服务、改名、外观、礼包、缝纫和活动购买流程；数量、价格、限购及满包反馈一致。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:3346](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L3346)；处理入口：[GameServer.Sewing.cs:12](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.Sewing.cs#L12)，[GameServer.cs:857](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L857)，[GameServer.CashCart.cs:12](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.CashCart.cs#L12)，[GameServer.CollectionMall.cs:58](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.CollectionMall.cs#L58)，[CharStore.DevilService.cs:204](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/CharStore.DevilService.cs#L204)，[CharStore.DanjinSale.cs:61](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/CharStore.DanjinSale.cs#L61)，[CharStore.KingContractBox.cs:45](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/CharStore.KingContractBox.cs#L45)，[CharStore.ElfResolveOrb.cs:159](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/CharStore.ElfResolveOrb.cs#L159)，[GameServer.FestivalPrivilege.cs:254](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.FestivalPrivilege.cs#L254)，[CharStore.GoldContracts.cs:38](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/CharStore.GoldContracts.cs#L38)

#### R-183 出售物品

- **fd72实际范围（#403）**：临时圣物非正售价、同槽craft.Item及严格未来GrowthUntil的零价例外、准备失败反馈和C22新鲜读取已通过。Source/NativeSQL51（29保存/114帧）、实际IO7/并发单胜者、完整TCP15/523帧及69元数据/27数字键均有本地与Actions证据，保留整单/锁/数量和失败前缀。其它出售模式及快捷出售F-247不由本范围推定通过；本父路由不增加613叶计数。

- **优先级／状态**：P1；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **入口**：`22`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：按真实实例与原售价计算金币，校验禁止出售和数量，移除物品并增加钱包，回传背包和金币变化。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:6580](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L6580)；处理入口：[AuctionHouse.cs:7271](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/AuctionHouse.cs#L7271)

### 4.4 装备打造

#### R-004 装备组装

- **优先级／状态**：P1；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **入口**：`25`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：执行原版Assembly操作，消耗指定材料并生成对应装备或组装结果，刷新涉及的背包及属性。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:2550](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L2550)；处理入口：[LostLandCN.Assembly.cs:81](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/LostLandCN.Assembly.cs#L81)

#### R-013 图鉴史诗制作

- **优先级／状态**：P1；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **入口**：`780`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：验证图鉴制作条件和材料，按原目录生成目标史诗，扣除材料并刷新图鉴与背包。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:2563](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L2563)；处理入口：[EpicPieceCN.cs:74](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/EpicPieceCN.cs#L74)

#### R-014 史诗制作机操作

- **优先级／状态**：P1；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **入口**：`1409`；`1411`；`1412`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：分别实现制作机的打开、加工及结果操作，保存原版进度、材料和产出，不用一次通用成功应答替代。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:2564](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L2564)；处理入口：[EpicProductionCN.cs:229](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/EpicProductionCN.cs#L229)

#### R-016 奥兹玛变换

- **优先级／状态**：P1；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **入口**：`874`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：按原奥兹玛装备变换配方、资格和消耗生成结果，更新装备实例及背包，失败不制造额外产物。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:2566](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L2566)；处理入口：[GameServer.OzmaChange.cs:87](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.OzmaChange.cs#L87)

#### R-017 奥兹玛纹样操作

- **优先级／状态**：P1；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **入口**：`1902`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：按1902的子操作读取或修改装备纹样，保持原版纹样限制、消耗和属性回传。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:2567](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L2567)；处理入口：[GameServer.OzmaChange.cs:112](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.OzmaChange.cs#L112)

#### R-018 奥兹玛合成

- **优先级／状态**：P1；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **入口**：`1903`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：验证参与合成的装备及材料，按原组合规则生成结果并刷新装备、材料和相关草稿。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:2568](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L2568)；处理入口：[GameServer.OzmaCompound.cs:150](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.OzmaCompound.cs#L150)

#### R-027 徽章合成

- **优先级／状态**：P1；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **入口**：`256`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：校验全部徽章实例、数量及费用，按原合成池产出徽章，物品删除和结果入包保持原存储边界。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:2584](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L2584)；处理入口：[GameServer.EmblemRecipes.cs:67](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.EmblemRecipes.cs#L67)

#### R-028 勋章与守护珠操作

- **优先级／状态**：P1；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **入口**：`823`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：按C823子操作处理勋章及守护珠的佩戴、镶嵌或变更，刷新对应槽位和属性，不与普通装备徽章混用。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:2585](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L2585)；处理入口：[GameServer.MedalDaphne.cs:30](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.MedalDaphne.cs#L30)

#### R-029 装备徽章操作

- **优先级／状态**：P1；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **入口**：`907`；`908`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：分别实现907与908的原版请求，验证装备可用镶嵌位、徽章适配和费用，回传完整装备及背包变化。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:2586](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L2586)；处理入口：[GameServer.MedalDaphne.cs:217](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.MedalDaphne.cs#L217)

#### R-030 灿烂徽章相关操作

- **优先级／状态**：P1；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **入口**：`1788`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：按原BrightEmblem规则使用材料、选择目标及生成结果，保存操作记录并显示原版反馈。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:2587](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L2587)；处理入口：[GameServer.BrightEmblem.cs:53](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.BrightEmblem.cs#L53)

#### R-031 装备品级与属性调整

- **最新父条目补充（2026-12-29 暂停，不重复计入613叶）**：#347 普通已持有工具 C44 不消费菜单实际通过；不等同实际 C81 品级修改。

- **优先级／状态**：P1；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **入口**：`81`；`1538`；`1733`；`1826`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：分别处理81、1538、1733、1826对应的调整方式；保留各自材料、随机池、适用装备及结果编码。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:2588](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L2588)；处理入口：[GameServer.Adjustments.cs:4](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.Adjustments.cs#L4)

#### R-055 装备铭刻

- **优先级／状态**：P1；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **入口**：`1721`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：验证源装备与目标装备、部位及材料，按原规则转移可铭刻属性，保存双方实例及消耗。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:2658](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L2658)；处理入口：[GameServer.Carving.cs:24](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.Carving.cs#L24)

#### R-056 装备继承

- **优先级／状态**：P1；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **入口**：`1722`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：验证继承关系、等级和所需材料，正确转移原版允许的打造字段并更新两件装备状态。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:2659](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L2659)；处理入口：[GameServer.Inheritance.cs:27](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.Inheritance.cs#L27)

#### R-058 装备融合操作

- **优先级／状态**：P1；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **入口**：`1738`；`1739`；`1740`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：分别处理1738、1739、1740的原融合分支，包括适配、合并或解除所需状态、消耗及结果。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:2661](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L2661)；处理入口：[GameServer.Amalgamation.cs:33](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.Amalgamation.cs#L33)

#### R-059 异界气息净化

- **优先级／状态**：P1；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **入口**：`204`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：验证净化对象与净化材料，按原版生成净化后装备属性，扣除材料并回传完整实例。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:2662](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L2662)；处理入口：[GameServer.EquipmentCraft.cs:40](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.EquipmentCraft.cs#L40)

#### R-060 增幅书使用

- **优先级／状态**：P1；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **入口**：`205`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：按书类型和目标装备检查适用条件，消费书并设置原版允许的增幅或异次元属性。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:2664](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L2664)；处理入口：[GameServer.EquipmentCraft.cs:35](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.EquipmentCraft.cs#L35)

#### R-061 装备升级

- **优先级／状态**：P1；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **入口**：`80`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：验证升级配方、部位与所需材料，保留原规则允许继承的打造字段并生成升级结果。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:2666](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L2666)；处理入口：[GameServer.EquipmentCraft.cs:67](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.EquipmentCraft.cs#L67)

#### R-062 武器锻造

- **优先级／状态**：P1；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **入口**：`430`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：校验可锻造武器、当前阶段及费用，按原概率和上限更新锻造状态，成功失败都返回对应材料及装备变化。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:2668](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L2668)；处理入口：[GameServer.Forging.cs:72](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.Forging.cs#L72)

#### R-068 装备改造

- **优先级／状态**：P1；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **入口**：`1734`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：按原改造等级、材料、金币和失败规则更新装备，保留实例关联属性及原版结果展示。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:2681](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L2681)；处理入口：[GameServer.BlackCrow.cs:309](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.BlackCrow.cs#L309)

#### R-069 神话转换

- **优先级／状态**：P1；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **入口**：`1908`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：校验神话装备与转换材料，按原目录及规则生成转换结果，更新实例和背包，拒绝非法目标。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:2683](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L2683)；处理入口：[GameServer.MythConversion.cs:43](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.MythConversion.cs#L43)

#### R-070 丹青史诗选择

- **优先级／状态**：P1；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **入口**：`1937`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：只在具备原版资格的丹青选择流程中授予所选史诗，消费选择凭据并防止重复选取。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:2685](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L2685)；处理入口：[EpicChoiceCN.cs:95](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/EpicChoiceCN.cs#L95)

#### R-071 随机属性变更

- **优先级／状态**：P1；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **入口**：`1854`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：校验可变更对象和材料，按原随机属性池及条数产生新属性，返回随机结果并保存。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:2687](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L2687)；处理入口：[CharStore.BlackCrowRemodel.cs:190](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/CharStore.BlackCrowRemodel.cs#L190)

#### R-072 套装属性变更

- **优先级／状态**：P1；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **入口**：`1855`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：按原版套装变更规则改变目标装备的可变字段，正确消费材料并刷新装备与套装显示。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:2689](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L2689)；处理入口：[CharStore.BlackCrowRemodel.cs:228](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/CharStore.BlackCrowRemodel.cs#L228)

#### R-073 指定装备升级（LightUpgrade）

- **优先级／状态**：P1；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **入口**：`1856`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：严格使用LightUpgrade的目标、配方和产出定义；升级后对应实例和客户端展示与原版一致。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:2691](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L2691)；处理入口：[CharStore.LightUpgrade.cs:135](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/CharStore.LightUpgrade.cs#L135)

#### R-074 产物转换

- **优先级／状态**：P1；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **入口**：`1857`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：验证ProductConversion所支持的产品与数量，按照原转换配方消费输入并增加输出，满包和材料不足保持原失败结果。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:2693](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L2693)；处理入口：[CharStore.FallenProducts.cs:82](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/CharStore.FallenProducts.cs#L82)

#### R-079 指定属性选择

- **优先级／状态**：P1；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **入口**：`1923`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：验证已解锁的属性选择、装备和材料，保存指定结果并使后续属性展示使用新值。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:2703](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L2703)；处理入口：[CharStore.BlackCrowRemodel.cs:258](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/CharStore.BlackCrowRemodel.cs#L258)

#### R-080 属性转移

- **优先级／状态**：P1；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **入口**：`1924`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：校验原版允许的属性源、目标及消耗，保持转移后两件装备和材料的正确状态。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:2705](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L2705)；处理入口：[CharStore.BlackCrowRemodel.cs:288](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/CharStore.BlackCrowRemodel.cs#L288)

#### R-083 引导护石盒使用

- **优先级／状态**：P1；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **入口**：`27`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：校验引导护石盒与角色资格，按原目录生成护石，消费盒子并刷新背包。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:2761](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L2761)；处理入口：[GameServer.TalismanBoxes.cs:60](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.TalismanBoxes.cs#L60)

#### R-084 符文合成

- **优先级／状态**：P1；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **入口**：`1650`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：校验原版符文合成输入与材料，生成合法符文并更新库存；随机结果与原池一致。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:2763](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L2763)；处理入口：[GameServer.TalismanBoxes.cs:110](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.TalismanBoxes.cs#L110)

#### R-085 符文装卸

- **优先级／状态**：P1；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **入口**：`1651`；`1652`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：分别处理1651、1652，验证符文、槽位和护石关系，完成装备或卸下后刷新相关栏位。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:2765](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L2765)；处理入口：[GameServer.TalismanBoxes.cs:154](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.TalismanBoxes.cs#L154)

#### R-086 符文工坊操作

- **优先级／状态**：P1；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **入口**：`1766`；`1818`；`1819`；`1820`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：逐一处理1766、1818、1819、1820的原工坊子流程，费用、输入、随机或升级结果及回执均保持各自规则。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:2768](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L2768)；处理入口：[CharStore.RuneWorkshop.cs:62](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/CharStore.RuneWorkshop.cs#L62)

#### R-087 符文自动合成

- **优先级／状态**：P1；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **入口**：`1817`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：按原自动筛选、批次数与停止条件合成符文，库存和消耗可逐批核对，不超出可用材料。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:2773](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L2773)；处理入口：[GameServer.TalismanBoxes.cs:132](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.TalismanBoxes.cs#L132)

#### R-099 装备修理

- **优先级／状态**：P1；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **入口**：`23`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：根据目标装备或全修请求计算原版费用，校验金币并恢复耐久，返回装备耐久和钱包变化。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:2833](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L2833)；处理入口：[GameServer.cs:1040](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L1040)

#### R-184 装备分解

- **最新父条目补充（2026-12-29 暂停，不重复计入613叶）**：#355 普通提取数量独立纯组件；未证明实际分解入口、材料到账和状态写入。

- **优先级／状态**：P1；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **入口**：`26`；`235`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：分别按26与235的请求执行对应分解，校验机器或资格、费用、实例和锁定，按原产物规则生成材料。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:6583](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L6583)；处理入口：[AuctionHouse.cs:7390](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/AuctionHouse.cs#L7390)

#### R-190 原生宝珠表单

- **优先级／状态**：P1；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **入口**：`338`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：按338原表单显示可选宝珠和目标，选择及确认均校验库存、装备适配与费用，不信任客户端商品描述。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:6602](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L6602)；处理入口：[GameServer.NativeOrbForms.cs:16](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.NativeOrbForms.cs#L16)

#### R-202 装备解封

- **优先级／状态**：P1；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **入口**：`393`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：按393原规则校验装备封印、材料和目标，更新解封相关实例字段并刷新装备与背包。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:6638](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L6638)；处理入口：[GameServer.cs:876](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L876)

### 4.5 社交与NPC

#### R-005 NPC好感度操作

- **优先级／状态**：P2；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **入口**：`806`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：按NPC、赠礼或好感度子操作更新角色关系和赠送材料，返回正确好感度及阶段结果。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:2551](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L2551)；处理入口：[GameServer.NpcFavor.cs:36](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.NpcFavor.cs#L36)

#### R-006 宝箱城镇好感度对话

- **优先级／状态**：P2；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **入口**：`17 when ChestTownFavorInput(s,body)`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：仅匹配原版专用聊天格式时进入宝箱城镇好感度逻辑，更新对应访问或赠送状态，不落入普通聊天。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:2552](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L2552)；处理入口：[GameServer.LucilleFavor.cs:27](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.LucilleFavor.cs#L27)

#### R-022 普通聊天及聊天指令

- **优先级／状态**：P2；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **入口**：`17`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：正确解析文本、频道和目标；先识别已注册的本地指令，其余按原聊天范围发送，保留禁言及黑名单限制。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:2575](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L2575)；处理入口：[GameServer.Chat.cs:68](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.Chat.cs#L68)

#### R-023 好友添加与移除

- **优先级／状态**：P2；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **入口**：`290`；`291`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：分别处理角色好友建立和解除，刷新双方可见的名单或在线状态，并持久化关系。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:2578](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L2578)；处理入口：[CharStore.RoleFriends.cs:89](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/CharStore.RoleFriends.cs#L89)

#### R-113 玩家菜单操作

- **优先级／状态**：P2；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **入口**：`10`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：按目标角色与菜单子操作打开或执行原玩家菜单功能，身份、距离或在线条件按源校验。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:2963](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L2963)；处理入口：[GameServer.PlayerMenu.cs:27](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.PlayerMenu.cs#L27)

#### R-125 黑名单编辑

- **优先级／状态**：P2；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **入口**：`118`；`119`；`1530`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：按118、119、1530的原操作增加或移除屏蔽对象，保存账号范围设置并返回新名单或结果。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:3612](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L3612)；处理入口：[GameServer.Social.cs:71](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.Social.cs#L71)

#### R-126 黑名单读取及待开始教程

- **优先级／状态**：P2；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **入口**：`120`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：返回当前账号黑名单，并仅在原条件满足时启动尚未开始的教程，不把查询重复当教程奖励触发。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:3614](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L3614)；处理入口：[GameServer.Social.cs:64](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.Social.cs#L64)，[GameServer.Tutorials.cs:67](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.Tutorials.cs#L67)

### 4.6 宠物

#### R-008 宠物宝珠镶嵌

- **优先级／状态**：P1；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **入口**：`272`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：验证宠物装备、宝珠实例和适用部位，消耗宝珠并写入对应属性，刷新宠物装备和背包。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:2558](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L2558)；处理入口：[PetBeads.cs:34](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/PetBeads.cs#L34)

#### R-100 宠物皮肤解锁

- **优先级／状态**：P1；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **入口**：`857`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：校验对应道具与解锁状态，保存宠物皮肤可用记录并更新相关界面，重复解锁按原规则处理。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:2838](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L2838)；处理入口：[GameServer.PetSkin.cs:19](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.PetSkin.cs#L19)

#### R-179 宠物改名

- **优先级／状态**：P1；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **入口**：`100`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：校验宠物实例、名字及原费用，保存名字并刷新宠物资料；错误或重复请求不能改到其他宠物。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:6568](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L6568)；处理入口：[GameServer.PetItems.cs:14](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.PetItems.cs#L14)

### 4.7 活动与奖励

#### R-009 丹青罐操作

- **fd72实际范围（#401/#404）**：普通城镇经典C1956已接入整份奖励入包或寄信、Pending/receipt/展平三阶段、付款及未付款恢复、真实排队字节和原发布。Source18/IO6、NativeSQL18/生产TCP4次付费及两类新server恢复、原2544放置/192分发均通过；满级已有批次再以类型读24、只读Grave和完整C8/C4的134帧/全SQL验证。详见[交付证据](PRD_LOCAL_DELIVERIES_20261230.md)。其它活动组合/畸形Pending仍开放；本条是父路由，不将活动615的A-071至A-075计作完成。

- **优先级／状态**：P1；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **入口**：`1956`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：按罐子请求执行原版开罐、选择或领取分支，物品与活动记录保持一致，并返回原版罐子界面反馈。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:2559](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L2559)；处理入口：[GameServer.DanjinExchange.cs:141](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.DanjinExchange.cs#L141)

#### R-024 突击成长礼包领取

- **优先级／状态**：P1；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **入口**：`1405`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：按角色、活动和领取阶段验证资格，保存领取凭据及奖励，重复请求不重复到账。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:2581](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L2581)；处理入口：[GameServer.AssaultGift.cs:58](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.AssaultGift.cs#L58)

#### R-035 统一活动窗口请求

- **优先级／状态**：P1；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **入口**：`680`；`1107`；`1285`；`1286`；`1287`；`1288`；`1953`；`1954`；`1955`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：分别处理Journey312/389、罐子商店615、成长礼包320/368/851/2107及活动03路由；每种活动保留独立进度、窗口和领取规则。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:2592](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L2592)；处理入口：[GameServer.JourneyWindow.cs:221](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.JourneyWindow.cs#L221)，[GameServer.JarWindow.cs:77](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.JarWindow.cs#L77)，[GameServer.AssaultGift.cs:51](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.AssaultGift.cs#L51)，[GameServer.BladeSong.cs:658](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.BladeSong.cs#L658)

#### R-036 活动领取请求

- **优先级／状态**：P1；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **入口**：`613`；`614`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：分别处理613和614的原活动领取；未匹配活动时按原版返回对应失败，不修改进度和奖励。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:2631](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L2631)

#### R-044 等级加速入场操作

- **优先级／状态**：P1；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **入口**：`1593`；`1594`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：分别处理1593、1594的加速入口或选择请求，按角色等级、资格及次数显示有效目标。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:2647](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L2647)；处理入口：[GameServer.LevelAccelerationEntry.cs:89](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.LevelAccelerationEntry.cs#L89)

#### R-045 节日后续操作路由

- **优先级／状态**：P1；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **入口**：`681`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：按活动标识和子操作转发C681，实际购买、任务、兑换或领取由该活动处理，错误目标不得串用状态。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:2648](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L2648)；处理入口：[GameServer.FestivalRoutes.cs:35](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.FestivalRoutes.cs#L35)

#### R-046 每周按钮奖励领取

- **优先级／状态**：P1；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **入口**：`1919`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：校验原版周周期与领取资格，保存领取凭据和奖励，跨周按原切点恢复可领取状态。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:2649](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L2649)；处理入口：[GameServer.WeeklyWindow.cs:85](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.WeeklyWindow.cs#L85)

#### R-052 战令任务操作

- **优先级／状态**：P1；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **入口**：`1767`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：按任务、周期和状态处理战令任务页及进度请求，进度来自原版业务事实，不允许请求任意增加进度。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:2655](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L2655)；处理入口：[GameServer.BattlePass.cs:306](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.BattlePass.cs#L306)

#### R-053 战令奖励领取

- **优先级／状态**：P1；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **入口**：`1768`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：校验战令等级、奖励轨道及凭据，保存领取记录与奖励，重复、越级和无资格领取按原版处理。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:2656](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L2656)；处理入口：[GameServer.BattlePass.cs:417](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.BattlePass.cs#L417)

#### R-054 战令社区操作

- **优先级／状态**：P1；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **入口**：`1772`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：处理社区战令相关展示和操作，按账号、活动版本及周期使用正确社区状态。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:2657](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L2657)；处理入口：[GameServer.BattlePass.cs:516](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.BattlePass.cs#L516)

#### R-092 祈愿尘埃操作

- **优先级／状态**：P1；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **入口**：`1443`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：按原祈愿消耗、进度和奖励规则处理，界面显示当前尘埃、结果及领取状态。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:2783](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L2783)；处理入口：[Activities03/GameServer.GoldenDust.cs:161](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/Activities03/GameServer.GoldenDust.cs#L161)

#### R-103 出勤石使用

- **优先级／状态**：P1；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **入口**：`549`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：校验出勤石实例和当前状态，按原物品定义执行出勤或传送效果并消费对应物品。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:2844](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L2844)；处理入口：[GameServer.AttendanceStone.cs:90](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.AttendanceStone.cs#L90)

#### R-222 战斗技能活动事实

- **优先级／状态**：P1；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **入口**：`38`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：按原C38技能事件登记活动所需事实；事实归属和去重依当前运行，不能从任意请求制造任务进度。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:6724](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L6724)；处理入口：[EventSkillUseCN.cs:41](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/EventSkillUseCN.cs#L41)

### 4.8 角色与名册

#### R-010 选择名册展示图像

- **优先级／状态**：P0；已有部分 dev 基础或组件证据；本条完整范围仍待逐项闭环。

- **入口**：`1724`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：保存账号或角色当前选用的名册图片，重开角色页和重登后仍显示该选择。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:2560](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L2560)；处理入口：[GameServer.DestinyBackground.cs:96](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.DestinyBackground.cs#L96)

#### R-115 角色排序与偏好

- **优先级／状态**：P0；已有部分 dev 基础或组件证据；本条完整范围仍待逐项闭环。

- **入口**：`295`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：校验本账号角色和目标排序，保存原角色偏好及位置，重开名单后顺序一致，不改变角色归属。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:2969](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L2969)；处理入口：[GameServer.CharacterOrder.cs:8](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.CharacterOrder.cs#L8)

#### R-118 创建角色

- **优先级／状态**：P0；已有部分 dev 基础或组件证据；本条完整范围仍待逐项闭环。

- **入口**：`5`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：校验账号、名字、职业分支、槽位和长度，创建原始存档、起始技能和装备所需状态，返回成功或具体拒绝后刷新名单。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:3001](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L3001)；处理入口：[GameServer.SoloLogin.cs:102](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.SoloLogin.cs#L102)，[CharStore.cs:585](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/CharStore.cs#L585)，[CharStore.cs:2700](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/CharStore.cs#L2700)，[GameServer.cs:478](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L478)

#### R-119 删除角色

- **优先级／状态**：P0；已有部分 dev 基础或组件证据；本条完整范围仍待逐项闭环。

- **入口**：`6`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：按原身份确认、角色状态及特殊职业限制删除指定角色，不能按过期序号删除其他角色，随后刷新本账号名单。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:3071](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L3071)；处理入口：[CharStore.cs:585](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/CharStore.cs#L585)，[CharStore.BladeSong.cs:184](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/CharStore.BladeSong.cs#L184)，[CharStore.cs:2836](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/CharStore.cs#L2836)，[GameServer.cs:478](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L478)

#### R-120 完整选角与进城初始化

- **优先级／状态**：P0；已有部分 dev 基础或组件证据；本条完整范围仍待逐项闭环。

- **入口**：`4`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：按原SharedState、Selected、旧角色注销、各独立角色与文档保存、成功回执、场景、任务、背包、Arad、公会和尾通知顺序进入城镇。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:3101](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L3101)；处理入口：[GameServer.SoloLogin.cs:102](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.SoloLogin.cs#L102)，[GameServer.Mailbox.cs:17](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.Mailbox.cs#L17)，`BladeSongConvertIfNeeded`（见主分发原调用），[GameServer.NeoDimension.cs:28](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.NeoDimension.cs#L28)，[CharStore.RoleFriends.cs:100](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/CharStore.RoleFriends.cs#L100)，`EnsureStarterEquipment`（见主分发原调用），`AddExp`（见主分发原调用），[CharStore.cs:585](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/CharStore.cs#L585)，[CharStore.Growth.cs:75](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/CharStore.Growth.cs#L75)，[GuideQuestRewards.cs:14](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GuideQuestRewards.cs#L14)

#### R-121 返回角色列表

- **优先级／状态**：P0；已有部分 dev 基础或组件证据；本条完整范围仍待逐项闭环。

- **入口**：`7`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：记录活动与公共城镇状态，退出原队伍和在线角色，保留或清理原规定的房间、翻牌、休息及缓存，再回执并发送名单。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:3269](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L3269)；处理入口：[GameServer.FestivalTime.cs:34](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.FestivalTime.cs#L34)，[GameServer.PartyInvites.cs:159](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.PartyInvites.cs#L159)，[CharStore.RoleFriends.cs:100](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/CharStore.RoleFriends.cs#L100)，[GameServer.cs:478](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L478)

#### R-168 角色名字可用性

- **优先级／状态**：P0；已有部分 dev 基础或组件证据；本条完整范围仍待逐项闭环。

- **入口**：`684`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：按原名字编码、字节数和重名规则检查可用性，只返回检查结果，不创建角色或占用名字。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:6475](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L6475)；处理入口：[GameServer.Adventure.cs:51](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.Adventure.cs#L51)

#### R-181 保存原生角色选项

- **新版 c1 补充要求（2026-12-29）**：C1417 以精确 2 字节保存跳过剧情 ID，拒绝 65535、最多 4096 项，重复零写；C498 按字节数量及精确 `4×数量` 的 u32 列表保存跟踪任务，最多 32 项，拒绝 0、最大值和重复项，保留顺序并支持清空。两入口限当前选中角色，成功和无效输入静默，保存异常按源反馈。C1438 接受不超过 32 字节正文但只采用当前角色等级，按实际 `client-view-settings.HideStory` 决定是否写入单调剧情等级；保存异常直接传播，客户端正文不构成等级依据。原有五入口和作用域要求继续适用。实际进度见本轮恢复记录，新增要求不单独重复计叶。

- **优先级／状态**：P0；已有部分 dev 基础或组件证据；本条完整范围仍待逐项闭环。

- **入口**：`197`；`198`；`368`；`439`；`1932`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：按197、198、368、439、1932分别保存原选项数据及长度限制，按账号和角色隔离，重登后原位置读回。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:6574](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L6574)；处理入口：[GameServer.NativeOptions.cs:254](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.NativeOptions.cs#L254)

#### R-195 角色改名

- **优先级／状态**：P0；已有部分 dev 基础或组件证据；本条完整范围仍待逐项闭环。

- **入口**：`135`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：校验改名资格、名字和当前角色，保存新名字并刷新相关列表、在线显示和引用，不创建第二角色。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:6617](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L6617)；处理入口：[CharacterRename.cs:113](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/CharacterRename.cs#L113)

#### R-196 启用改名资格

- **优先级／状态**：P0；已有部分 dev 基础或组件证据；本条完整范围仍待逐项闭环。

- **入口**：`501`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：按原请求激活或检查改名服务，后续改名消费该资格，重复激活不额外授予物品或货币。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:6620](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L6620)；处理入口：[CharacterRename.cs:103](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/CharacterRename.cs#L103)

### 4.9 时装与外观

#### R-011 巨兽套装城镇动作

- **优先级／状态**：P1；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **入口**：`1786`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：仅当前城镇角色持有完整适配套装时接受1—3动作；按原动作冷却保存Beast状态并向本人和同城玩家更新外观，卸装后清理状态。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:2561](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L2561)；处理入口：[GameServer.UniqueBeasts.cs:37](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.UniqueBeasts.cs#L37)

#### R-025 时装分解

- **优先级／状态**：P1；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **入口**：`202`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：验证被分解的时装实例、锁定及可分解条件，移除实例并给予原版分解产物，刷新时装栏与背包。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:2582](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L2582)；处理入口：[GameServer.EmblemRecipes.cs:35](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.EmblemRecipes.cs#L35)

#### R-063 缝纫机材料使用

- **优先级／状态**：P1；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **入口**：`208`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：使用原缝纫相关道具或票据，按来源区分使用与购买，不混用购物篮结算及产物发放。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:2670](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L2670)；处理入口：[GameServer.Sewing.cs:25](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.Sewing.cs#L25)

#### R-091 展示即时表情

- **优先级／状态**：P1；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **入口**：`1551`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：验证已拥有或可使用的表情，向原范围的玩家发布正确表情和角色标识。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:2781](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L2781)；处理入口：[GameServer.InstantEmotes.cs:63](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.InstantEmotes.cs#L63)

#### R-093 皮肤选择

- **优先级／状态**：P1；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **入口**：`1565`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：从当前角色可用皮肤中选择并保存，刷新外观及相关槽位，重登后保持一致。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:2785](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L2785)；处理入口：[GameServer.SkinStorage.cs:152](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.SkinStorage.cs#L152)

#### R-187 时装可选属性修改

- **优先级／状态**：P1；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **入口**：`451`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：验证时装实例、可选属性目录及费用，保存属性选择并发送完整时装变化。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:6593](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L6593)；处理入口：[AvatarChangeCN.cs:133](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/AvatarChangeCN.cs#L133)

#### R-188 时装合成

- **优先级／状态**：P1；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **入口**：`99`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：按原合成方式验证输入时装和材料，生成正确品类与属性的产物，消耗与产物保存及失败提示一致。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:6596](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L6596)；处理入口：[GameServer.AvatarCraft.cs:30](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.AvatarCraft.cs#L30)

#### R-189 绝版时装表单

- **优先级／状态**：P1；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **入口**：`1113`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：按1113原生表单流程处理部位、职业、品类和可用选项，确认时使用同一商品和成本规则。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:6599](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L6599)；处理入口：[GameServer.NativeAvatarForms.cs:16](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.NativeAvatarForms.cs#L16)

#### R-191 时装染色

- **优先级／状态**：P1；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **入口**：`490`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：校验可染色时装、染色道具和颜色，保存原颜色记录并刷新外观，重登不丢色。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:6605](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L6605)；处理入口：[CharStore.AvatarDye.cs:149](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/CharStore.AvatarDye.cs#L149)

#### R-192 心情或动作选择

- **优先级／状态**：P1；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **入口**：`254`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：校验可用心情与选择参数，保存或发布对应原版显示状态，不把该请求当资产授予入口。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:6608](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L6608)；处理入口：[GameServer.Mood.cs:23](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.Mood.cs#L23)

### 4.10 特殊副本

#### R-012 未央玩法数据与操作

- **优先级／状态**：P2；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **入口**：`1782`；`1783`；`1784`；`1822`；`1823`；`1891`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：按1782、1783、1784、1822、1823、1891分开实现未央票据、属性、入场和运行相关操作，正确刷新票据及玩法视图。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:2562](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L2562)；处理入口：[GameServer.Miang.cs:291](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.Miang.cs#L291)

#### R-037 遗忘之地召唤

- **优先级／状态**：P2；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **入口**：`520 when s.Land!=null`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：仅存在Land运行时处理召唤，消耗及召唤结果作用于该次运行，并向客户端发布原版状态。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:2640](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L2640)；处理入口：[GameServer.LostLand.cs:119](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.LostLand.cs#L119)

#### R-038 冥灵之塔结束与退出

- **优先级／状态**：P2；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **入口**：`1892`；`1893`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：按1892、1893区分原版结束方式，结算当前塔进度和待交付奖励，关闭正确运行态。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:2641](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L2641)；处理入口：[GameServer.GraveTower.cs:284](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.GraveTower.cs#L284)

#### R-039 命运玩法结束

- **优先级／状态**：P2；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **入口**：`1894`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：验证本次Destiny运行，保存结果、阶段奖励和后续状态，重复结束不重复发奖。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:2642](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L2642)；处理入口：[GameServer.DestinyRun.cs:225](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.DestinyRun.cs#L225)

#### R-040 命运遗物佩戴

- **优先级／状态**：P2；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **入口**：`1895`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：验证拥有的遗物与槽位，修改当前命运配置，客户端获得与该配置一致的属性或展示。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:2643](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L2643)；处理入口：[GameServer.DestinyRelics.cs:49](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.DestinyRelics.cs#L49)

#### R-041 命运选项选择

- **优先级／状态**：P2；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **入口**：`1896`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：记录原版允许的命运选项，仅修改相应选择运行态，后续入场与结算使用该选择。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:2644](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L2644)

#### R-042 命运运行准备

- **优先级／状态**：P2；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **入口**：`1920`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：按1920请求准备本次命运玩法，包括原版资格、选项和阶段状态，不提前发送结束奖励。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:2645](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L2645)；处理入口：[GameServer.DestinyRun.cs:103](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.DestinyRun.cs#L103)

#### R-043 命运运行汇报

- **优先级／状态**：P2；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **入口**：`1921`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：接收1921的原版运行汇报，只更新允许由客户端汇报的字段，结果及奖励仍由服务端规则核定。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:2646](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L2646)；处理入口：[GameServer.DestinyRun.cs:185](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.DestinyRun.cs#L185)

#### R-047 魂异界遗物穿戴

- **优先级／状态**：P2；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **入口**：`1938`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：1938的15字节请求指定遗物和槽位；验证次元等级、拥有数量、未锁定和特殊组不重复后穿戴，更新账号遗物库存与该角色配置。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:2650](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L2650)；处理入口：[GameServer.NeoDimension.cs:87](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.NeoDimension.cs#L87)

#### R-048 魂异界遗物批量出售

- **优先级／状态**：P2；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **入口**：`1939`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：1939按编号数量对批量出售遗物并将次元精髓碎片计入账号；任一项锁定、重复编号或数量不足时整次不扣遗物。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:2651](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L2651)；处理入口：[GameServer.NeoDimension.cs:87](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.NeoDimension.cs#L87)

#### R-049 魂异界遗物锁定

- **优先级／状态**：P2；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **入口**：`1940`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：1940按15字节请求设置或解除指定已有遗物锁定；通过N2144刷新，锁定后出售及穿戴遵循原限制。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:2652](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L2652)；处理入口：[GameServer.NeoDimension.cs:87](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.NeoDimension.cs#L87)

#### R-050 魂异界遗物筛选

- **优先级／状态**：P2；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **入口**：`1941`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：1941的14字节请求保存原遗物过滤选项并刷新N2144，不扣遗物、不增加碎片或奖励。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:2653](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L2653)；处理入口：[GameServer.NeoDimension.cs:87](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.NeoDimension.cs#L87)

#### R-051 魂异界能力分配与免费重置

- **优先级／状态**：P2；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **入口**：`1942`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：1942按19字节请求保存五项能力或免费重置，累计点数价格不得超出次元等级乘5；保存后显示实际剩余点数。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:2654](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L2654)；处理入口：[GameServer.NeoDimension.cs:87](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.NeoDimension.cs#L87)

#### R-064 特殊地下城启动

- **优先级／状态**：P2；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **入口**：`1644`；`1736`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：分别实现1644与1736的原版特殊入场请求，校验门票、次数、队伍和目标，进入正确运行状态。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:2672](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L2672)；处理入口：[GameServer.SpecialDungeons.cs:11](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.SpecialDungeons.cs#L11)

#### R-065 流放者山脉启动

- **优先级／状态**：P2；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **入口**：`1816`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：按原流放者入口资格、门票、队伍和运行规则开始副本，并保持失败时的消耗及状态边界。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:2674](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L2674)；处理入口：[GameServer.Exile.cs:41](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.Exile.cs#L41)

#### R-066 黑鸦之境启动

- **优先级／状态**：P2；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **入口**：`1851`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：按黑鸦入口及运行配置检查资格，初始化本次路线、阶段和结算数据，正确发出入场包。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:2676](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L2676)；处理入口：[GameServer.BlackCrow.cs:33](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.BlackCrow.cs#L33)

#### R-067 黑鸦运行操作

- **优先级／状态**：P2；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **入口**：`1852`；`1853`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：分别处理1852、1853的运行交互，修改对应救援、路线或阶段状态，并只发布当前运行允许的信息。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:2678](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L2678)；处理入口：[GameServer.CrowRescue.cs:51](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.CrowRescue.cs#L51)

#### R-094 眩惑之塔奖励操作

- **优先级／状态**：P2；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **入口**：`1584`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：按原眩惑之塔记录及奖励资格领取对应奖励或箱子，周期、次数及凭据正确。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:2787](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L2787)；处理入口：[GameServer.DazzlementBox.cs:147](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.DazzlementBox.cs#L147)

#### R-150 祭坛操作

- **优先级／状态**：P2；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **入口**：`255`；`258`；`317`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：分别实现255、258、317的原祭坛交互或阶段请求，保存祭坛进度与对应奖励凭据。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:5109](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L5109)；处理入口：[BloodAltar.cs:168](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/BloodAltar.cs#L168)

#### R-154 灵魂玩法时钟汇报

- **优先级／状态**：P2；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **入口**：`1519`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：按原SoulRush运行及计时规则处理C1519，显示正确剩余时间，不允许回退或伪造结算时间。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:5792](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L5792)；处理入口：[GameServer.SoulRush.cs:246](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.SoulRush.cs#L246)

#### R-156 锦标赛翻牌操作

- **优先级／状态**：P2；候选或局部证据已有；未计入 dev 完成交付，需完成宿主接入与独立验收。

- **入口**：`449`；`450`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：分别处理449、450的锦标赛专用牌局和奖励，不能共用普通副本未对应的奖励凭据。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:6080](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L6080)；处理入口：[GameServer.SoulTournament.cs:90](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.SoulTournament.cs#L90)

#### R-172 加载精英队伍

- **优先级／状态**：P2；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **入口**：`1810`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：读取当前账号精英队伍或阵型，在客户端显示原字段和席位，不误用普通队伍成员。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:6508](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L6508)；处理入口：[AdventureElite.cs:273](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/AdventureElite.cs#L273)

#### R-173 保存精英队伍

- **优先级／状态**：P2；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **入口**：`1718`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：校验队伍成员归属、数量及位置，保存账号精英配置并返回原确认，重登可读回。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:6511](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L6511)；处理入口：[AdventureElite.cs:251](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/AdventureElite.cs#L251)

#### R-174 选择红玉奖励箱

- **优先级／状态**：P2；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **入口**：`1719`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：按本次红玉运行、可选奖励及次数保存箱子选择，已选或过期的运行不得重新制造奖励。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:6514](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L6514)；处理入口：[Activities03/GameServer.RubyWindow.cs:98](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/Activities03/GameServer.RubyWindow.cs#L98)

#### R-175 红玉奖励箱合成

- **优先级／状态**：P2；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **入口**：`1875`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：校验已拥有的红玉箱子与合成输入，按原合成规则消费并生成结果，保存凭据和库存。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:6517](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L6517)；处理入口：[Activities03/GameServer.RubyMix.cs:11](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/Activities03/GameServer.RubyMix.cs#L11)

#### R-214 连续地下城信息查询

- **优先级／状态**：P2；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **入口**：`863`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：返回当前连续副本的合法阶段、次数、进度和可选项，不凭查询启动新轮次或重复发奖。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:6674](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L6674)；处理入口：[GameServer.SiroccoChallenge.cs:81](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.SiroccoChallenge.cs#L81)

#### R-215 团本入口与通知信息

- **优先级／状态**：P2；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **入口**：`1361`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：按1361原路由返回相应通知和团本入口信息，使用当前频道、角色和活动资格。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:6677](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L6677)；处理入口：[GameServer.CosmoFiendWar.cs:193](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.CosmoFiendWar.cs#L193)

#### R-216 奥兹玛理智更新

- **优先级／状态**：P2；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **入口**：`1898`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：仅对当前奥兹玛运行中的角色接受原理智变更流程，保持上下限及对应玩法反馈。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:6681](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L6681)；处理入口：[GameServer.OzmaSanity.cs:30](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.OzmaSanity.cs#L30)

#### R-217 团本信息查询

- **优先级／状态**：P2；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **入口**：`1353`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：按1353原参数返回当前团本、成员或运行信息，身份与频道限制同源。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:6684](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L6684)；处理入口：[GameServer.Anton.cs:62](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.Anton.cs#L62)

#### R-220 旧版团本启动兼容

- **优先级／状态**：P2；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **入口**：`667`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：仅原允许的空请求和频道进入超时空、普雷、希洛克或奥兹玛启动流程；非空体、错误运行及无资格保留原拒绝。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:6699](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L6699)；处理入口：[GameServer.CosmoFiendWar.cs:11](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.CosmoFiendWar.cs#L11)，[GameServer.PreyRaid.cs:9](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.PreyRaid.cs#L9)，[GameServer.SiroccoRaid.cs:12](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.SiroccoRaid.cs#L12)，[GameServer.OzmaRaid.cs:9](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.OzmaRaid.cs#L9)

### 4.11 技能与职业

#### R-015 保存或应用切装方案

- **优先级／状态**：P0；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **入口**：`1421`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：校验方案槽位及角色持有的装备和技能记录，保存原版切装数据，重新打开、换角和重登后可读回。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:2565](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L2565)；处理入口：[GameServer.SkillSwitch.cs:60](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.SkillSwitch.cs#L60)

#### R-127 低等级转职

- **优先级／状态**：P0；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **入口**：`777`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：校验等级、原职业、目标职业及技能规则，保存职业、起始技能与相关状态后更新客户端。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:3618](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L3618)；处理入口：[GameServer.CareerChange.cs:81](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.CareerChange.cs#L81)

#### R-128 分支职业切换

- **优先级／状态**：P0；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **入口**：`1880`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：按C1880原分支切换规则更新角色分支及配套技能，保持已有合法资产和无关字段。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:3620](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L3620)；处理入口：[GameServer.Branch.cs:7](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.Branch.cs#L7)

#### R-129 职业书使用

- **优先级／状态**：P0；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **入口**：`494`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：校验职业书实例和角色资格，消费后执行原职业变化与技能修复，返回正确职业及背包信息。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:3622](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L3622)；处理入口：[GameServer.NeoCareer.cs:148](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.NeoCareer.cs#L148)

#### R-130 技能重置

- **优先级／状态**：P0；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **入口**：`483`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：按原技能树和费用重置允许的技能，恢复技能点及客户端技能页，不能重置职业固定授予的受保护技能。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:3624](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L3624)；处理入口：[GameServer.SkillTraining.cs:17](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.SkillTraining.cs#L17)

#### R-132 技能槽变更

- **优先级／状态**：P0；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **入口**：`28`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：校验技能槽及技能可用性，保存槽位设置并反馈原版技能栏布局。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:3637](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L3637)；处理入口：[GameServer.cs:1201](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L1201)

#### R-133 技能命令集

- **优先级／状态**：P0；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **入口**：`331`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：按C331内部操作分别执行原技能相关查询或设置，保留各子命令的参数及状态限制。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:3640](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L3640)；处理入口：[GameServer.SkillCommands.cs:79](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.SkillCommands.cs#L79)

#### R-134 技能学习与训练

- **优先级／状态**：P0；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **入口**：`29`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：校验等级、前置技能、技能点及等级上限，扣除原技能点并保存学习等级，刷新技能和剩余点数。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:3643](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L3643)；处理入口：[GameServer.SkillTraining.cs:25](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.SkillTraining.cs#L25)

### 4.12 拍卖与竞拍

#### R-019 副本奖励竞拍请求

- **优先级／状态**：P1；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **入口**：`1901`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：验证当前奖励竞拍场景、出价者和金额，更新竞拍运行态，并向有权参与的会话发布结果。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:2569](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L2569)；处理入口：[GameServer.AssaultAuction.cs:145](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.AssaultAuction.cs#L145)

#### R-020 聊天格式竞拍

- **优先级／状态**：P1；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **入口**：`17 when LocalBid(s,body,out int offerRaid)`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：把符合LocalBid格式的聊天输入交给对应团本竞拍，沿用原金额、轮次和参与者校验。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:2570](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L2570)；处理入口：[GameServer.AssaultAuction.cs:145](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.AssaultAuction.cs#L145)

#### R-203 拍卖服务关闭时拒绝

- **优先级／状态**：P1；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **入口**：`>=182 and <=190 or 334 when !AuctionServicesEnabled`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：当拍卖服务未启用时，182—190及334均走源拒绝分支；不创建订单、托管物品或扣钱。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:6641](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L6641)；处理入口：[AuctionHouse.cs:33](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/AuctionHouse.cs#L33)

#### R-204 查询拍卖参考价

- **优先级／状态**：P1；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **入口**：`182`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：C182按原商品标识查询参考价格及对应结果；查询不扣钱、不创建订单、不修改库存。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:6644](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L6644)；处理入口：[AuctionHouse.cs:7725](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/AuctionHouse.cs#L7725)

#### R-205 拍卖上架

- **优先级／状态**：P1；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **入口**：`183`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：校验卖家实例、数量、价格、时长和手续费，将商品托管并保存订单，发送上架结果和背包变更。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:6647](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L6647)；处理入口：[AuctionHouse.cs:7749](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/AuctionHouse.cs#L7749)

#### R-206 拍卖撤单

- **优先级／状态**：P1；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **入口**：`184`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：验证订单归属和可撤状态，按原流程退回物品或邮件，订单关闭与退还不重复发生。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:6650](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L6650)；处理入口：[AuctionHouse.cs:7894](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/AuctionHouse.cs#L7894)

#### R-207 拍卖竞价

- **优先级／状态**：P1；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **入口**：`185`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：校验订单、当前价格和竞价金额，按原规则扣留或退还资金，更新买家竞价及原竞拍结果。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:6653](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L6653)；处理入口：[AuctionHouse.cs:7938](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/AuctionHouse.cs#L7938)

#### R-208 按物品搜索拍卖

- **优先级／状态**：P1；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **入口**：`186`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：使用原物品、品类和分页条件查询有效订单，返回稳定的字段、页数和顺序，不泄漏已关闭订单。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:6656](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L6656)；处理入口：[AuctionHouse.cs:8001](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/AuctionHouse.cs#L8001)

#### R-209 综合搜索拍卖

- **优先级／状态**：P1；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **入口**：`187`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：按原多条件过滤、排序与分页返回市场列表，未知过滤条件使用原版默认或拒绝行为。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:6659](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L6659)；处理入口：[AuctionHouse.cs:8002](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/AuctionHouse.cs#L8002)

#### R-210 查询本人上架

- **优先级／状态**：P1；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **入口**：`188`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：仅返回当前账号或角色原版归属范围的上架记录，包含正确价格、数量、剩余期限和状态。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:6662](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L6662)；处理入口：[AuctionHouse.cs:8020](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/AuctionHouse.cs#L8020)

#### R-211 查询本人竞价

- **优先级／状态**：P1；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **入口**：`189`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：返回本人竞拍中的订单及相关资金状态，已结束与退还状态正确，不显示其他买家的私有记录。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:6665](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L6665)；处理入口：[AuctionHouse.cs:8038](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/AuctionHouse.cs#L8038)

#### R-212 查询本人拍卖历史

- **优先级／状态**：P1；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **入口**：`190`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：返回当前归属的成交、撤销或过期记录，保留原分页、排序及字段。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:6668](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L6668)；处理入口：[AuctionHouse.cs:8071](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/AuctionHouse.cs#L8071)

#### R-213 拍卖直接购买

- **优先级／状态**：P1；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **入口**：`334`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：按原即时购买价格锁定有效订单，买家扣款、商品交付、卖家货款及邮件凭据只执行一次，竞争买家只有一个成交。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:6671](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L6671)；处理入口：[AuctionHouse.cs:8096](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/AuctionHouse.cs#L8096)

### 4.13 城镇与频道

#### R-026 城镇效果请求

- **优先级／状态**：P0；已有部分 dev 基础或组件证据；本条完整范围仍待逐项闭环。

- **入口**：`251`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：按原C251的场景条件显示对应城镇效果；不符合场景或参数时保留原静默或拒绝行为。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:2583](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L2583)；处理入口：[GameServer.TownEffects.cs:29](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.TownEffects.cs#L29)

#### R-104 光环传送

- **优先级／状态**：P0；已有部分 dev 基础或组件证据；本条完整范围仍待逐项闭环。

- **入口**：`462`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：验证持有的光环、可选目标和场景条件，发送原落点和场景通知，非法目的地不移动角色。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:2846](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L2846)；处理入口：[GameServer.AuraTravel.cs:19](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.AuraTravel.cs#L19)

#### R-140 移动采样与赛丽亚门

- **优先级／状态**：P0；已有部分 dev 基础或组件证据；本条完整范围仍待逐项闭环。

- **入口**：`35`；`623`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：接收35/623位置方向和交互状态，处理剧情重试及原门口停留计时，在正确时点出门并抑制过期的跨场景移动广播。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:3920](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L3920)；处理入口：[GameServer.SirocoQuestChain.cs:103](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.SirocoQuestChain.cs#L103)，[GameServer.TownResume.cs:159](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.TownResume.cs#L159)，[GameServer.ActivityReceipts.cs:15](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.ActivityReceipts.cs#L15)

#### R-141 城镇区域预检查

- **优先级／状态**：P0；已有部分 dev 基础或组件证据；本条完整范围仍待逐项闭环。

- **入口**：`745`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：按当前区域和请求目标执行原预检查，返回相应许可或限制，不提前扣除入场资源或改变位置。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:3956](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L3956)；处理入口：[GameServer.Wuling.cs:31](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.Wuling.cs#L31)

#### R-142 城镇区域切换

- **优先级／状态**：P0；已有部分 dev 基础或组件证据；本条完整范围仍待逐项闭环。

- **入口**：`36`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：按原公共城镇、登录房间、特殊频道及职业限制解析目的地，保存必要落点和发布N23/在场成员信息，队伍与活动入口同步。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:3959](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L3959)；处理入口：[GameServer.ActivityReceipts.cs:22](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.ActivityReceipts.cs#L22)，[GameServer.TownParty.cs:15](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.TownParty.cs#L15)，[GameServer.Guild.cs:66](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.Guild.cs#L66)，[GameServer.BattlePass.cs:132](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.BattlePass.cs#L132)，[GameServer.Aeterna.cs:27](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.Aeterna.cs#L27)，[Sanctuary.cs:199](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/Sanctuary.cs#L199)，[GameServer.SiroccoChallenge.cs:69](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.SiroccoChallenge.cs#L69)，[GameServer.PlayerMenu.cs:8](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.PlayerMenu.cs#L8)，[GameServer.cs:318](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L318)

#### R-143 城镇区域重发

- **优先级／状态**：P0；已有部分 dev 基础或组件证据；本条完整范围仍待逐项闭环。

- **入口**：`132`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：C132按原版发送当前城镇区域信息，不重复执行传送、扣费或入场计次。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:4081](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L4081)；处理入口：[GameServer.TownParty.cs:15](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.TownParty.cs#L15)

#### R-185 原生休息恢复

- **优先级／状态**：P0；已有部分 dev 基础或组件证据；本条完整范围仍待逐项闭环。

- **入口**：`9`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：按当前角色、城镇状态和休息资源恢复生命或休息值，保存与显示原恢复结果，不接受旧角色或非法场景写入。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:6587](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L6587)；处理入口：[GameServer.NativeStamina.cs:44](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.NativeStamina.cs#L44)

### 4.14 权益与租赁

#### R-032 领取权益奖励

- **优先级／状态**：P0；已有部分 dev 基础或组件证据；本条完整范围仍待逐项闭环。

- **入口**：`1632`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：按当前权益、角色和领取周期检查奖励，保存领取状态与实物奖励，更新权益界面。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:2589](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L2589)；处理入口：[GameServer.FestivalPrivilege.cs:297](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.FestivalPrivilege.cs#L297)

#### R-033 权益传送

- **优先级／状态**：P0；已有部分 dev 基础或组件证据；本条完整范围仍待逐项闭环。

- **入口**：`1633`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：验证权益有效期、目标及场景，按原限制执行传送并返回场景通知，未获权益时不改变位置。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:2590](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L2590)；处理入口：[GameServer.FestivalPrivilege.cs:323](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.FestivalPrivilege.cs#L323)

#### R-034 权益装备租赁

- **优先级／状态**：P0；已有部分 dev 基础或组件证据；本条完整范围仍待逐项闭环。

- **入口**：`1769`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：按租赁槽位、角色资格、装备目录及租期生成租赁实例，保存到期信息并更新装备视图。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:2591](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L2591)；处理入口：[GameServer.PrivilegeRentals.cs:103](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.PrivilegeRentals.cs#L103)

#### R-095 网吧权益奖励

- **优先级／状态**：P0；已有部分 dev 基础或组件证据；本条完整范围仍待逐项闭环。

- **入口**：`1542`；`1629`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：分别处理1542、1629的原奖励路径，按权益、角色和领取记录更新奖励及权益页。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:2789](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L2789)；处理入口：[PremiumContracts.cs:114](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/PremiumContracts.cs#L114)

#### R-131 网吧武器租赁

- **优先级／状态**：P0；已有部分 dev 基础或组件证据；本条完整范围仍待逐项闭环。

- **入口**：`485`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：校验真实网吧资格及租赁目标，生成符合目录和期限的武器，失败返回原拒绝，不将普通装备误作租赁装备。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:3627](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L3627)；处理入口：[GameServer.PcRoomWeapon.cs:97](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.PcRoomWeapon.cs#L97)

#### R-186 Devil服务道具使用

- **优先级／状态**：P0；已有部分 dev 基础或组件证据；本条完整范围仍待逐项闭环。

- **入口**：`897`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：校验服务资格、目标角色及消费物，按原服务期限或效果更新，刷新对应服务状态。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:6590](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L6590)；处理入口：[GameServer.DevilBuffs.cs:106](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.DevilBuffs.cs#L106)

### 4.15 常驻进度

#### R-075 远征等级奖励领取

- **优先级／状态**：P2；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **入口**：`1859`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：按远征等级与已领取记录授予对应奖励，保存账号或角色归属及领取凭据。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:2695](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L2695)；处理入口：[GameServer.Aeterna.cs:39](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.Aeterna.cs#L39)

#### R-076 远征每日奖励领取

- **优先级／状态**：P2；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **入口**：`1860`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：按原服务日、远征状态和领取次数发放每日奖励，跨日与重复请求结果一致。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:2697](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L2697)；处理入口：[GameServer.AeternaDaily.cs:49](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.AeternaDaily.cs#L49)

#### R-077 远征工坊

- **优先级／状态**：P2；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **入口**：`1861`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：实现工坊的原版材料、制作、兑换和结果子操作，使用同一远征账本并刷新工坊页。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:2699](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L2699)；处理入口：[GameServer.AeternaWorkshop.cs:17](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.AeternaWorkshop.cs#L17)

#### R-078 远征图鉴奖励

- **优先级／状态**：P2；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **入口**：`1862`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：按图鉴达成度与凭据领取奖励，未达成不得领取，已领取不会因换角色再次到账。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:2701](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L2701)；处理入口：[GameServer.AeternaBook.cs:44](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.AeternaBook.cs#L44)

#### R-089 选择远征伪装

- **优先级／状态**：P2；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **入口**：`211`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：按已解锁伪装和当前状态设置远征外观，刷新当前角色的相应表现。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:2777](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L2777)；处理入口：[GameServer.AeternaDisguise.cs:21](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.AeternaDisguise.cs#L21)

#### R-090 清除远征伪装

- **优先级／状态**：P2；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **入口**：`212`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：清除当前远征伪装并恢复原版默认表现；重复清除保持幂等。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:2779](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L2779)；处理入口：[GameServer.AeternaDisguise.cs:33](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.AeternaDisguise.cs#L33)

#### R-169 每周地下城账本操作

- **优先级／状态**：P2；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **入口**：`781`；`782`；`783`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：分别实现781、782、783的每周状态、选择或奖励操作，正确按周期和账号角色归属读写账本。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:6478](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L6478)；处理入口：[GameServer.Arad.cs:22](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.Arad.cs#L22)

#### R-176 精选挑战操作

- **优先级／状态**：P2；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **入口**：`1723`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：处理精选挑战的查询或选择请求，按角色、账号、已完成及已领取状态更新原挑战显示。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:6520](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L6520)；处理入口：[GameServer.AdventureChallenges.cs:118](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.AdventureChallenges.cs#L118)

#### R-223 回城称号6539进度查询

- **优先级／状态**：P2；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **入口**：`409`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：仅允许原指定的Town、等级及10字节输入查询剩余次数；此接口不增加称号次数或代交称号。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:6727](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L6727)

### 4.16 连接与生命周期

#### R-081 基础检查回执

- **优先级／状态**：P0；已有部分 dev 基础或组件证据；本条完整范围仍待逐项闭环。

- **入口**：`0`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：C0按原版仅回确认包，不改变账号、角色、位置或资产。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:2707](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L2707)

#### R-082 SPO1兼容握手

- **优先级／状态**：P0；已有部分 dev 基础或组件证据；本条完整范围仍待逐项闭环。

- **入口**：`65534`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：分别按20、28、30字节请求生成原固定布局回复或保持静默，角色标识和计数器使用原字段，不额外赋予业务权限。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:2710](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L2710)

#### R-096 频道重连与UDP地址报告

- **优先级／状态**：P0；已有部分 dev 基础或组件证据；本条完整范围仍待逐项闭环。

- **入口**：`2`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：支持原19/31字节地址报告及相应身份绑定、队伍端点刷新、背包初始化和C2回执；错误报告不保存端点。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:2793](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L2793)；处理入口：[GameServer.SoloLogin.cs:91](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.SoloLogin.cs#L91)，[GameServer.cs:335](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L335)，[GameServer.cs:857](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L857)

#### R-106 通知预取

- **优先级／状态**：P0；已有部分 dev 基础或组件证据；本条完整范围仍待逐项闭环。

- **入口**：`469`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：收到C469时发送原N402通知，保留未选角、角色替换和连接状态下的原允许范围。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:2852](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L2852)

#### R-107 第二阶段通知

- **优先级／状态**：P0；已有部分 dev 基础或组件证据；本条完整范围仍待逐项闭环。

- **入口**：`495`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：按HandleSecondNoticeAsync的原时序发送第二阶段通知，不能越过首次准备条件重复初始化。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:2855](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L2855)；处理入口：[GameServer.InformNotices.cs:6](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.InformNotices.cs#L6)

#### R-110 游戏连接账号确认

- **优先级／状态**：P0；已有部分 dev 基础或组件证据；本条完整范围仍待逐项闭环。

- **入口**：`1`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：校验已绑定的登录账号与C1声明，正确发送欢迎、失败或重试信息，并在原时点发送角色名单。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:2931](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L2931)；处理入口：[GameServer.SoloLogin.cs:102](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.SoloLogin.cs#L102)，[GameServer.SoloLogin.cs:91](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.SoloLogin.cs#L91)

#### R-114 角色名单请求

- **优先级／状态**：P0；已有部分 dev 基础或组件证据；本条完整范围仍待逐项闭环。

- **入口**：`8`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：已完成身份绑定时返回本账号角色及必要账号信息；绑定未完成则按原等待或重试时序，不泄漏其他账号。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:2966](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L2966)；处理入口：[GameServer.SoloLogin.cs:75](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.SoloLogin.cs#L75)

#### R-116 名单状态检查

- **优先级／状态**：P0；已有部分 dev 基础或组件证据；本条完整范围仍待逐项闭环。

- **入口**：`637`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：C637仅在原允许的名单或未选角状态应答成功，其余状态返回原失败；本身不改变业务状态。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:2972](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L2972)

#### R-117 注销连接

- **优先级／状态**：P0；已有部分 dev 基础或组件证据；本条完整范围仍待逐项闭环。

- **入口**：`3`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：刷新好友和城镇在线状态，清理本会话并按原版发送注销回执，旧连接不能继续修改角色。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:2981](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L2981)；处理入口：[CharStore.RoleFriends.cs:100](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/CharStore.RoleFriends.cs#L100)，[GameServer.cs:6822](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L6822)

#### R-177 心跳与运行后置刷新

- **优先级／状态**：P0；已有部分 dev 基础或组件证据；本条完整范围仍待逐项闭环。

- **入口**：`1715`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：按1715空体与真实心跳体分别处理回执，执行原条件下的首次任务同步、活动时间、待领奖、定时玩法和周期刷新，重复心跳不重复奖励。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:6523](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L6523)；处理入口：[GameServer.OculusLobby.cs:8](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.OculusLobby.cs#L8)，[GameServer.cs:809](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L809)，[GameServer.GiteeLoginGift.cs:236](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.GiteeLoginGift.cs#L236)，[GameServer.ForestSpice.cs:72](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.ForestSpice.cs#L72)，[GameServer.OzmaSanity.cs:52](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.OzmaSanity.cs#L52)，[GameServer.PreyFlight.cs:10](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.PreyFlight.cs#L10)，[GameServer.FestivalTime.cs:34](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.FestivalTime.cs#L34)，[GameServer.FestivalRoutes.cs:115](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.FestivalRoutes.cs#L115)，[GameServer.WeeklyWindow.cs:71](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.WeeklyWindow.cs#L71)，[BattlePassLedger.cs:110](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/BattlePassLedger.cs#L110)

#### R-178 登录报告与一次性绑定

- **优先级／状态**：P0；已有部分 dev 基础或组件证据；本条完整范围仍待逐项闭环。

- **入口**：`585`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：按原585报告解析本次登录凭据和客户端观察信息，完成一次性身份绑定、拒绝重放，并在原时序放行名单。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:6565](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L6565)；处理入口：[GameServer.SoloLogin.cs:58](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.SoloLogin.cs#L58)

### 4.17 道具与背包

#### R-088 使用普通消耗品

- **优先级／状态**：P0；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **入口**：`44`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：根据真实物品类型执行恢复、契约、传送、礼包或活动分支；校验槽位和实例，只有源允许的时点消费物品。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:2775](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L2775)；处理入口：[GameServer.cs:1518](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L1518)

#### R-097 背包整理

- **优先级／状态**：P0；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **入口**：`20`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：按原分类和排序规则重排允许整理的栏位，锁定物品、实例属性及期限不丢失，回传新的槽位布局。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:2821](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L2821)；处理入口：[GameServer.InventorySort.cs:119](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.InventorySort.cs#L119)

#### R-098 物品跨栏移动

- **优先级／状态**：P0；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **入口**：`19`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：按原28字节请求识别源栏、目标栏、槽位、数量和实例；背包、装备、仓库等分别校验后移动或交换并同步任务及属性。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:2823](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L2823)；处理入口：[GameServer.cs:1278](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L1278)

#### R-122 商店关闭或后置初始化

- **优先级／状态**：P0；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **入口**：`63`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：按C63原阶段执行关闭回执和待补任务同步；不因重复关闭再次领取或初始化物品。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:3337](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L3337)；处理入口：[GameServer.cs:809](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L809)

#### R-124 礼包打开与Cera包使用

- **优先级／状态**：P0；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **入口**：`160`；`510`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：分别按160、510及真实包类型执行开包，消费原实例并发放原奖励，失败或重复请求不复制资产。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:3608](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L3608)；处理入口：[GameServer.Gifts.cs:46](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.Gifts.cs#L46)

#### R-161 特殊票据与表情道具使用

- **优先级／状态**：P0；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **入口**：`507`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：按507的实际物品区分远征精华、表情、宠物皮肤和票据，执行相应消耗、资格和刷新。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:6185](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L6185)；处理入口：[GameServer.AeternaEssence.cs:86](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.AeternaEssence.cs#L86)，[GameServer.InstantEmotes.cs:14](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.InstantEmotes.cs#L14)，[GameServer.PetSkin.cs:19](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.PetSkin.cs#L19)，[GameServer.cs:902](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L902)

#### R-182 删除或丢弃物品

- **优先级／状态**：P0；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **入口**：`18`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：校验实例、槽位、数量、锁定及任务限制，移除允许删除的内容并刷新任务搜集和背包，非法请求不删除其他物品。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:6577](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L6577)；处理入口：[AuctionHouse.cs:7322](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/AuctionHouse.cs#L7322)

### 4.18 仓库

#### R-101 开通账号仓库

- **优先级／状态**：P0；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **入口**：`305`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：检查账号仓库未开通、费用和资格，保存共享容量与扣费，两个角色均能读到同一新仓库。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:2840](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L2840)；处理入口：[CharStore.AccountCargo.cs:40](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/CharStore.AccountCargo.cs#L40)

#### R-102 扩容账号仓库

- **优先级／状态**：P0；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **入口**：`306`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：根据当前档位和原价格表升级容量；材料、货币和容量保持原保存关系，达到上限时返回原结果。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:2842](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L2842)；处理入口：[CharStore.AccountCargo.cs:45](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/CharStore.AccountCargo.cs#L45)

### 4.19 协议兼容

#### R-105 放弃信号静默

- **优先级／状态**：P2；保留源语义；逐入口核对回包或静默及零业务副作用。

- **入口**：`682`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：C682按C#仅记录诊断并不回复、不改角色或资产，不扩展为新的领奖或重置功能。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:2849](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L2849)

#### R-180 宠物查询回执

- **优先级／状态**：P2；保留源语义；逐入口核对回包或静默及零业务副作用。

- **入口**：`105`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：保留C105原版固定拒绝或兼容应答，不补造源未开放的宠物操作。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:6571](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L6571)

#### R-218 未开放团本命令663

- **优先级／状态**：P2；保留源语义；逐入口核对回包或静默及零业务副作用。

- **入口**：`663`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：保留C#明确的原拒绝回执，不声称该入口已经实现完整团本操作。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:6689](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L6689)

#### R-219 未开放团本命令组

- **优先级／状态**：P2；保留源语义；逐入口核对回包或静默及零业务副作用。

- **入口**：`668`；`669`；`670`；`696`；`867`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：668、669、670、696、867按原固定失败返回，不伪造本版不存在的团本管理能力。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:6692](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L6692)

#### R-221 未知命令静默

- **优先级／状态**：P2；保留源语义；逐入口核对回包或静默及零业务副作用。

- **入口**：`default`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：未注册opcode按原版仅记录并无回复，不更改身份、运行态或资产，也不返回通用成功。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:6721](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L6721)

#### R-226 源明确静默的保留命令

- **优先级／状态**：P2；保留源语义；逐入口核对回包或静默及零业务副作用。

- **入口**：`1256`；`1270`；`1314`；`1929`；`1957`；`1959`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：1256、1270、1314、1929、1957、1959保持原无操作及无回包，不增加新的状态变更。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:6777](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L6777)

### 4.20 普通副本与战斗

#### R-109 用户状态及教程完成通知

- **优先级／状态**：P0；已有部分 dev 基础或组件证据；本条完整范围仍待逐项闭环。

- **入口**：`191`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：处理C191状态，按当前城镇/选择/副本阶段发布N170及允许的N3；特殊教程按原避免重复用户状态的完成路径处理。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:2889](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L2889)；处理入口：[GameServer.ElfForest.cs:75](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.ElfForest.cs#L75)，[GameServer.Tutorials.cs:78](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.Tutorials.cs#L78)

#### R-135 复活次数补充

- **优先级／状态**：P0；已有部分 dev 基础或组件证据；本条完整范围仍待逐项闭环。

- **入口**：`30`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：按原复活资源与补充规则更新次数或资源余额，失败时不改变死亡、次数或钱包状态。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:3646](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L3646)；处理入口：[GameServer.RevivalRefill.cs:36](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.RevivalRefill.cs#L36)

#### R-145 打开地下城选择页

- **优先级／状态**：P0；已有部分 dev 基础或组件证据；本条完整范围仍待逐项闭环。

- **入口**：`15`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：根据区域、等级、任务、门票及特殊玩法展示原可进入副本和各玩法剩余次数；仅开页不提前启动运行。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:4120](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L4120)；处理入口：[RaidSelection.cs:100](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/RaidSelection.cs#L100)，[GameServer.Anton.cs:501](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.Anton.cs#L501)，[GameServer.SkyCastle.cs:11](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.SkyCastle.cs#L11)，[GameServer.StoryEntry.cs:123](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.StoryEntry.cs#L123)，[GameServer.Ekern.cs:61](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.Ekern.cs#L61)，[GameServer.AltarEntries.cs:51](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.AltarEntries.cs#L51)，[LukeNormal.cs:154](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/LukeNormal.cs#L154)，[GameServer.DazzlementBox.cs:63](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.DazzlementBox.cs#L63)，[GameServer.SoulRush.cs:212](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.SoulRush.cs#L212)，[GameServer.LostLand.cs:33](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.LostLand.cs#L33)

#### R-146 地下城入场

- **优先级／状态**：P0；已有部分 dev 基础或组件证据；本条完整范围仍待逐项闭环。

- **入口**：`1858`；`16`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：按16/1858及目标类型分开校验角色、队伍、门票、疲劳、次数、名望和活动要求，按原时点扣除并初始化唯一运行态。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:4145](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L4145)；处理入口：[GameServer.AeternaBattle.cs:99](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.AeternaBattle.cs#L99)，[GameServer.RubyTransition.cs:80](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.RubyTransition.cs#L80)，[GameServer.ActivityReceipts.cs:22](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.ActivityReceipts.cs#L22)，[GameServer.Anton.cs:525](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.Anton.cs#L525)，[GameServer.Gathering.cs:165](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.Gathering.cs#L165)，[GameServer.Ekern.cs:40](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.Ekern.cs#L40)，[LukeNormal.cs:161](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/LukeNormal.cs#L161)，[CharStore.CollectBox.cs:57](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/CharStore.CollectBox.cs#L57)，[Sanctuary.cs:199](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/Sanctuary.cs#L199)，[GameServer.ElfForest.cs:50](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.ElfForest.cs#L50)

#### R-147 房间加载完成

- **优先级／状态**：P0；已有部分 dev 基础或组件证据；本条完整范围仍待逐项闭环。

- **入口**：`37`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：按本次运行生成角色、怪物、掉落、用户状态及权益通知，重置或保留原计时和次数，拒绝过期房间或旧会话回报。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:4985](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L4985)；处理入口：[BloodAltar.cs:156](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/BloodAltar.cs#L156)，[GameServer.SoulRush.cs:218](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.SoulRush.cs#L218)，[GameServer.GraveTower.cs:134](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.GraveTower.cs#L134)，[GameServer.DestinyRun.cs:171](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.DestinyRun.cs#L171)，[GameServer.ElfForest.cs:75](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.ElfForest.cs#L75)，[AdventureElite.cs:208](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/AdventureElite.cs#L208)，[GameServer.SpecialDungeons.cs:381](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.SpecialDungeons.cs#L381)，[GameServer.OzmaSanity.cs:40](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.OzmaSanity.cs#L40)，[GameServer.PreyFlight.cs:10](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.PreyFlight.cs#L10)，[GameServer.SkillSwitch.cs:37](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.SkillSwitch.cs#L37)

#### R-148 玩家死亡汇报

- **优先级／状态**：P0；已有部分 dev 基础或组件证据；本条完整范围仍待逐项闭环。

- **入口**：`40`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：按当前角色和房间状态发布死亡或生命变化，不凭客户端伪造身份或对非当前运行修改死亡标记。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:5092](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L5092)；处理入口：[GameServer.SpecialDungeons.cs:410](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.SpecialDungeons.cs#L410)

#### R-149 复活请求

- **优先级／状态**：P0；已有部分 dev 基础或组件证据；本条完整范围仍待逐项闭环。

- **入口**：`41`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：校验死亡状态、可用复活资源和副本规则，按原扣资源时点复活并发送生命及资源状态。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:5101](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L5101)；处理入口：[GameServer.AdventureRevival.cs:30](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.AdventureRevival.cs#L30)

#### R-151 击杀与清图判定

- **优先级／状态**：P0；已有部分 dev 基础或组件证据；本条完整范围仍待逐项闭环。

- **入口**：`39`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：核验本房怪物、被动对象及重复击杀，按原顺序产生掉落、经验、磨损、任务和玩法事实，满足条件后进入结算状态。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:5114](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L5114)；处理入口：[GameServer.Gathering.cs:180](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.Gathering.cs#L180)，[GameServer.SoulRush.cs:239](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.SoulRush.cs#L239)，[GameServer.GraveTower.cs:244](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.GraveTower.cs#L244)，[GameServer.Dazzlement.cs:96](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.Dazzlement.cs#L96)，[GameServer.LostLandChest.cs:95](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.LostLandChest.cs#L95)，[GameServer.DestinyRun.cs:163](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.DestinyRun.cs#L163)，[GameServer.ElfForest.cs:110](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.ElfForest.cs#L110)，[GameServer.AwakeningTrial.cs:15](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.AwakeningTrial.cs#L15)，[GameServer.EnlightenmentScene.cs:12](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.EnlightenmentScene.cs#L12)，[GameServer.SirocoStory.cs:8](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.SirocoStory.cs#L8)

#### R-152 切换地下城房间

- **优先级／状态**：P0；已有部分 dev 基础或组件证据；本条完整范围仍待逐项闭环。

- **入口**：`45`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：校验原出口、角色位置、门状态及目标房间，执行普通与特殊玩法各自的切房、剧情和载入流程。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:5579](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L5579)；处理入口：[GameServer.AwakeningTrial.cs:38](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.AwakeningTrial.cs#L38)，[BloodAltar.cs:251](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/BloodAltar.cs#L251)，[GameServer.SoulRush.cs:228](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.SoulRush.cs#L228)，[GameServer.GraveTower.cs:176](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.GraveTower.cs#L176)，[GameServer.LostLand.cs:141](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.LostLand.cs#L141)，[GameServer.ElfForest.cs:85](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.ElfForest.cs#L85)，[GameServer.Miang.cs:628](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.Miang.cs#L628)，[GameServer.SirocoQuestChain.cs:139](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.SirocoQuestChain.cs#L139)，[GameServer.Wisdom.cs:5](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.Wisdom.cs#L5)，[GameServer.ExtendedRooms.cs:44](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.ExtendedRooms.cs#L44)

#### R-153 地面物品拾取

- **优先级／状态**：P0；已有部分 dev 基础或组件证据；本条完整范围仍待逐项闭环。

- **入口**：`43`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：校验地面键、拾取者和容量，先处理原资产与凭据保存，再独立记录活动或Journey事实，发布原金币或物品增量及地面移除。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:5738](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L5738)；处理入口：[GameServer.ModCoins.cs:93](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.ModCoins.cs#L93)，[GameServer.NeoDrops.cs:85](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.NeoDrops.cs#L85)，[Activities03/GameServer.Ruby03.cs:70](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/Activities03/GameServer.Ruby03.cs#L70)，[GameServer.DungeonRewards.cs:18](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.DungeonRewards.cs#L18)，[GameServer.Tutorials.cs:41](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.Tutorials.cs#L41)

#### R-155 地下城结算

- **优先级／状态**：P0；已有部分 dev 基础或组件证据；本条完整范围仍待逐项闭环。

- **入口**：`46`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：依据当前运行的真实清怪、计时和玩法条件计算经验、评分、牌局及奖励，保留复活发送失败后仍发生的源规定保存。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:5796](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L5796)；处理入口：[GameServer.Gathering.cs:220](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.Gathering.cs#L220)，[BloodAltar.cs:266](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/BloodAltar.cs#L266)，[GameServer.SoulRush.cs:246](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.SoulRush.cs#L246)，[GameServer.Dazzlement.cs:136](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.Dazzlement.cs#L136)，[GameServer.LostLand.cs:211](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.LostLand.cs#L211)，[GameServer.ElfForest.cs:211](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.ElfForest.cs#L211)，[GameServer.LevelAcceleration.cs:36](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.LevelAcceleration.cs#L36)，[Revelation.cs:111](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/Revelation.cs#L111)，[GameServer.GriefTower.cs:195](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.GriefTower.cs#L195)，[GameServer.Abaddon.cs:131](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.Abaddon.cs#L131)

#### R-157 结算牌页预备

- **优先级／状态**：P0；候选或局部证据已有；未计入 dev 完成交付，需完成宿主接入与独立验收。

- **入口**：`69`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：C69按原结算状态准备牌页或滚动布局，保持牌局已冻结的选择和剩余时间，不能额外奖励或重复抽牌。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:6084](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L6084)

#### R-158 结算牌页发布

- **优先级／状态**：P0；候选或局部证据已有；未计入 dev 完成交付，需完成宿主接入与独立验收。

- **入口**：`70`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：C70按原规则返回牌页、费用、数量和所有者信息；发布集合的创建与拥有者确认保持源发送前后顺序。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:6095](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L6095)；处理入口：[GameServer.AutomaticCards.cs:89](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.AutomaticCards.cs#L89)

#### R-159 选择并领取结算牌

- **优先级／状态**：P0；候选或局部证据已有；未计入 dev 完成交付，需完成宿主接入与独立验收。

- **入口**：`71`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：按免费/付费选择校验牌局和金额，分别保存资产、保留标记、邮件与确认状态，背包满时按源寄信或拒绝。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:6118](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L6118)；处理入口：[GameServer.AutomaticCards.cs:105](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.AutomaticCards.cs#L105)

#### R-160 翻牌完成及后续回城

- **优先级／状态**：P0；候选或局部证据已有；未计入 dev 完成交付，需完成宿主接入与独立验收。

- **入口**：`72`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：按C72当前牌局先补原免费牌，再发布原确认并执行对应回城或续关，不把本次请求擅自改成其他opcode。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:6124](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L6124)；处理入口：[GameServer.cs:2507](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L2507)，[GameServer.AutomaticCards.cs:136](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.AutomaticCards.cs#L136)，[GameServer.AutomaticCards.cs:89](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.AutomaticCards.cs#L89)，[LukeNormal.cs:135](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/LukeNormal.cs#L135)，[GameServer.RubyTransition.cs:45](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.RubyTransition.cs#L45)，[GameServer.cs:2334](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L2334)

#### R-163 离开地下城与回城

- **优先级／状态**：P0；已有部分 dev 基础或组件证据；本条完整范围仍待逐项闭环。

- **入口**：`42`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：按当前普通或特殊运行结算待领奖、免费牌、门票或欠账，按源顺序写入休息、称号及落点并发布回城、退出确认和后续外观。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:6225](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L6225)；处理入口：[GameServer.SoulRush.cs:246](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.SoulRush.cs#L246)，[GameServer.LostLandChest.cs:62](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.LostLandChest.cs#L62)，[GameServer.GraveTower.cs:94](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.GraveTower.cs#L94)，[GameServer.ActivityReceipts.cs:22](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.ActivityReceipts.cs#L22)，[GameServer.Abaddon.cs:131](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.Abaddon.cs#L131)，[BloodAltar.cs:266](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/BloodAltar.cs#L266)，[GameServer.cs:2507](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L2507)，[GameServer.AutomaticCards.cs:223](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.AutomaticCards.cs#L223)，[GameServer.MiangReturns.cs:168](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.MiangReturns.cs#L168)，[GameServer.Anton.cs:594](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.Anton.cs#L594)

### 4.21 组队与公会

#### R-112 组队邀请回复

- **优先级／状态**：P1；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **入口**：`11`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：识别邀请及被邀请者，按接受或拒绝更新队伍及邀请运行态，发送双方需要的队伍信息。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:2960](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L2960)；处理入口：[GameServer.PartyInvites.cs:53](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.PartyInvites.cs#L53)

#### R-164 创建或邀请组队

- **优先级／状态**：P1；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **入口**：`12`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：按C12原格式识别目标和创建方式，建立正确队伍及邀请状态，客户端看到成员、队长和原副本限制。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:6458](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L6458)；处理入口：[GameServer.PartyInvites.cs:109](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.PartyInvites.cs#L109)

#### R-165 离队与队长处理

- **优先级／状态**：P1；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **入口**：`13`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：移除正确成员并按源转移队长或解散队伍，刷新成员状态、邀请及副本相关限制。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:6461](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L6461)；处理入口：[GameServer.PartyInvites.cs:123](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.PartyInvites.cs#L123)

#### R-166 队伍实时位置

- **优先级／状态**：P1；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **入口**：`166`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：按原队伍成员构造N153实时信息，成员身份和坐标来自当前会话，不泄露或混入其他队伍。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:6464](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L6464)

#### R-225 月度公会排名空榜兼容

- **优先级／状态**：P1；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **入口**：`1499`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：仅原合法筛选和页码返回未结算空榜；当前本地公会贡献不冒充已结算月排名。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:6766](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L6766)

### 4.22 冒险团与Arad

#### R-167 冒险团名称请求

- **优先级／状态**：P1；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **入口**：`1430`；`1436`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：分别按1430、1436验证并设置或查询账号冒险团名称，重名、长度、字符及已命名限制与源一致。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:6471](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L6471)；处理入口：[GameServer.Adventure.cs:68](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.Adventure.cs#L68)

#### R-170 阿拉德冒险操作集

- **优先级／状态**：P1；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **入口**：`1793`；`1794`；`1795`；`1798`；`1799`；`1800`；`1801`；`1802`；`1803`；`1804`；`1805`；`1833`；`1834`；`1835`；`1836`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：逐一实现1793—1805及1833—1836中源实际登记的队员、队伍、派遣、领取、阵容和探险操作，保持每项独立成本与时钟。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:6483](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L6483)；处理入口：[GameServer.Arad.cs:105](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.Arad.cs#L105)

#### R-171 冒险团操作集

- **优先级／状态**：P1；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **入口**：`1395`；`1406`；`1468`；`1469`；`1470`；`1491`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：分别实现1395、1406、1468、1469、1470、1491的冒险团状态、商店或奖励请求，使用实际账号账本和原子消费边界。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:6500](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L6500)；处理入口：[GameServer.Adventure.cs:306](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.Adventure.cs#L306)

#### R-224 旧版远征在途查询兼容

- **优先级／状态**：P1；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **入口**：`433`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：校验2—7字节、地区1—6且不重复，原版未承接派遣时返回空队伍；不得伪造在途队伍或奖励。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:6747](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L6747)

### 4.23 副职业

#### R-193 副职业操作集

- **最新父条目补充（2026-12-29 暂停，不重复计入613叶）**：#351 普通已持有提取器 C44 菜单实际通过；#355 仅静态数量公式，不等同六项实际副职业操作完成。

- **优先级／状态**：P1；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **入口**：`236`；`238`；`239`；`240`；`593`；`603`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：分别实现236、238、239、240、593、603的原副职业请求，按副职业类型、等级、材料和服务状态分流。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:6611](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L6611)；处理入口：[GameServer.ExpertJobs.cs:42](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.ExpertJobs.cs#L42)

#### R-194 开设副职业商店

- **优先级／状态**：P1；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **入口**：`590`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：验证角色副职业、当前位置、可摆摊条件和设置，创建原商店会话并让周围玩家看到正确机器或服务。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:6614](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L6614)；处理入口：[ExpertShop.cs:40](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/ExpertShop.cs#L40)

#### R-197 关闭副职业商店

- **优先级／状态**：P1；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **入口**：`592`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：关闭当前拥有的副职业商店，清理访问和摆摊运行态，并向相关会话撤下机器显示。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:6623](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L6623)；处理入口：[ExpertShop.cs:64](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/ExpertShop.cs#L64)

#### R-198 进入他人副职业商店

- **优先级／状态**：P1；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **入口**：`591`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：验证目标商店仍在线且可访问，打开对应服务窗口；后续交易绑定真实店主及当前服务价格。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:6626](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L6626)；处理入口：[ExpertShop.cs:75](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/ExpertShop.cs#L75)

### 4.24 邮件

#### R-199 领取邮件资产

- **优先级／状态**：P0；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **入口**：`95`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：验证收件人、邮件状态和附件，分别按原领取金币、Cera或物品的规则处理，资产与已领取标记一致，背包满保持原可重试状态。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:6629](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L6629)；处理入口：[AuctionHouse.cs:8209](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/AuctionHouse.cs#L8209)

#### R-200 打开和阅读邮件

- **优先级／状态**：P0；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **入口**：`96`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：读取当前收件人的邮件内容并更新原已读状态，返回正文、附件、期限和领取状态，不能读取其他角色邮件。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:6632](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L6632)；处理入口：[AuctionHouse.cs:8182](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/AuctionHouse.cs#L8182)

#### R-201 邮件状态修改

- **优先级／状态**：P0；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **入口**：`134`。同 opcode 可能存在更早的预分发拦截。

- **必须达到的效果**：按134子操作处理源允许的邮件状态或删除，已领取、未领取、过期及无权限分别保留原处理。

- **实现与交付范围**：在原生宿主接通本入口与原全部参数/阶段分支；复用现有目录和领域实现，补齐角色缓存、存储及客户端通知；第 3 节契约全部适用。

- **验收**：使用本条正常请求及每个独立 case 条件，核对回包、存储和会话；增加错长度、错状态、重复与保存/发送失败，源静默分支验证零回包及对应零副作用。

- **C# 依据**：[GameServer.cs:6635](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs#L6635)；处理入口：[AuctionHouse.cs:8314](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/AuctionHouse.cs#L8314)

<a id="functions"></a>

## 5. 核心链路与业务内部操作逐项需求

这些 F 项展开父路由中不能用一个成功 ACK 代替的行为，尤其是账号/角色作用域、独立保存、发包前后状态和隐式触发。与对应 R 项一起交付。

### 5.1 连接与生命周期

#### F-001 认证HTTP账号注册

- **最新验收状态（2026-12-29 暂停）**：实际窄范围已验；整项其余场景未当然闭环。

- **优先级／状态**：P0；已有部分 dev 基础或组件证据；本条完整范围仍待逐项闭环。

- **触发与前置**：AuthHttpHost注册入口

- **功能效果与规则**：按原字段校验账号和密码格式、重复账号和请求体；成功后账号可使用原登录器登录，失败返回同结构原因。

- **持久、异常与验收重点**：使用原cn100账号结构；并发同名只有一次注册成功；数据库失败不得生成内存空账号或回退其他数据库。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[AuthHttpHost.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/AuthHttpHost.cs)

#### F-002 认证HTTP登录

- **最新验收状态（2026-12-29 暂停）**：实际窄范围已验；整项其余场景未当然闭环。

- **优先级／状态**：P0；已有部分 dev 基础或组件证据；本条完整范围仍待逐项闭环。

- **触发与前置**：AuthHttpHost登录入口

- **功能效果与规则**：使用原账号密码校验和返回结构，成功后产生与游戏连接绑定的一次性登录状态；失败不得产生有效票据。

- **持久、异常与验收重点**：票据与账号、原观察信息及有效期绑定；错误密码、过期、重复消费、不同账号不能通过。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[AuthHttpHost.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/AuthHttpHost.cs)

#### F-003 登录前过早请求名单

- **最新验收状态（2026-12-29 暂停）**：实际窄范围已验；整项其余场景未当然闭环。

- **优先级／状态**：P0；已有部分 dev 基础或组件证据；本条完整范围仍待逐项闭环。

- **触发与前置**：C8先于585/1

- **功能效果与规则**：按源延迟窗口等待身份报告；在允许时间内绑定后发送正确名单，超时发送原重试信息。

- **持久、异常与验收重点**：未认证不读出其他账号名单；重复请求不创建多个可消费身份，也不阻塞整服命令循环。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[GameServer.SoloLogin.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.SoloLogin.cs)

#### F-004 一次性票据重放拒绝

- **最新验收状态（2026-12-29 暂停）**：实际窄范围已验；整项其余场景未当然闭环。

- **优先级／状态**：P0；已有部分 dev 基础或组件证据；本条完整范围仍待逐项闭环。

- **触发与前置**：重复585报告

- **功能效果与规则**：同一个已消费报告不能再次取得角色控制权；客户端得到源规定的重试或拒绝。

- **持久、异常与验收重点**：成功消费与并发消费关系正确；旧连接的凭据不因断线自动重新变成有效。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[AuthPending.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/AuthPending.cs)

#### F-005 不同频道重连

- **最新验收状态（2026-12-30 #524）**：实际窄范围已验；F005 实际原版与原生独立本地本人普通认证角色，已合并 #524 原版/原生专项 [52680409016](https://github.com/panliming666/dof100-rust/actions/runs/52680409016)/job163032857703 全绿：真实既有合法频道离开/回连及一次性授权使用，正常退出后无授权、已消费/实际过期拒绝，三次真认证、零额外持久写、当前本人在线归属及重新认证恢复；仅测试既有规则，不更改认证或授权逻辑。open→narrow，未证明真实跨实例、全部频道、UDP 中继或 F049/F055，整项仍未闭环。

- **优先级／状态**：P0；已有部分 dev 基础或组件证据；本条完整范围仍待逐项闭环。

- **触发与前置**：C2重连及频道绑定

- **功能效果与规则**：支持源允许的不经过585的频道重连；角色控制、名单、UDP报告和背包初始化按对应时序恢复。

- **持久、异常与验收重点**：不把任意账号字符串当身份；仅消费匹配本次重连的授权，并清理原频道权威。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[GameServer.SoloLogin.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.SoloLogin.cs)

#### F-006 连接分包与半包

- **最新验收状态（2026-12-29 暂停）**：实际窄范围已验；整项其余场景未当然闭环。

- **优先级／状态**：P0；已有部分 dev 基础或组件证据；本条完整范围仍待逐项闭环。

- **触发与前置**：TCP读写循环

- **功能效果与规则**：客户端按字节或分段发送同一帧仍能正常操作；已消费部分帧后断开应结束连接，不能把后半段当新包头。

- **持久、异常与验收重点**：有界请求长度、读写超时及关闭流程与源互通；慢连接不永久占用全局业务锁。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[GameServer.Transport.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.Transport.cs)

#### F-007 同一角色在线唯一

- **最新验收状态（2026-12-29 暂停）**：实际窄范围已验；整项其余场景未当然闭环。

- **优先级／状态**：P0；已有部分 dev 基础或组件证据；本条完整范围仍待逐项闭环。

- **触发与前置**：两个连接选择同角色

- **功能效果与规则**：仅当前在线持有者可修改该角色；替换或拒绝行为采用源规则，旧会话的后续业务得到原拒绝。

- **持久、异常与验收重点**：账号、角色、peer三者对应；旧会话不能领取、交易、移动资产或替新角色清理状态。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[GameServer.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs)

#### F-008 完整预分发优先级

- **最新验收状态（2026-12-29 暂停）**：仅独立组件或静态证据；真实入口/整项验收未闭环。

- **优先级／状态**：P0；已有部分 dev 基础或组件证据；本条完整范围仍待逐项闭环。

- **触发与前置**：每个命令进入DispatchCoreAsync

- **功能效果与规则**：先执行源当前玩家检查、交易、决斗、剧情设置、拍卖、自动翻牌、Oculus电影、特殊队伍、普通队伍、公会与专用聊天拦截，再进入主switch。

- **持久、异常与验收重点**：同一opcode在不同阶段有不同处理者，不能只按数值生成静态表覆盖前置路径；拦截返回后不再执行通用分支。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[GameServer.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs)

#### F-009 Terranium交互窗口

- **最新验收状态（2026-12-29 暂停）**：实际窄范围已验；整项其余场景未当然闭环。

- **优先级／状态**：P0；已有部分 dev 基础或组件证据；本条完整范围仍待逐项闭环。

- **触发与前置**：C4/36/37与21/707/885

- **功能效果与规则**：换角、换区、切房清理原窗口；对应商店命令按当前窗口和角色处理。

- **持久、异常与验收重点**：旧窗口状态不得使新角色或新区域继续兑换，不把普通商店拦截全部转成Terranium。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[GameServer.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs)

#### F-010 特殊连接后续状态

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P0；已有部分 dev 基础或组件证据；本条完整范围仍待逐项闭环。

- **触发与前置**：原SpecialConnectionStep

- **功能效果与规则**：按当前角色与原允许连接阶段完成特殊连接的步骤和刷新，不抢在正常初始包前重复初始化。

- **持久、异常与验收重点**：重复报告和断线重选不继续旧角色步骤，保持Source发送与采用的原时点。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[GameServer.SpecialConnections.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.SpecialConnections.cs)

### 5.2 角色与名册

#### F-011 新角色全职业初始状态

- **最新验收状态（2026-12-29 暂停）**：实际窄范围已验；整项其余场景未当然闭环。

- **优先级／状态**：P0；已有部分 dev 基础或组件证据；本条完整范围仍待逐项闭环。

- **触发与前置**：C5各支持职业和分支

- **功能效果与规则**：每个源支持职业都生成正确名称、职业分支、等级、初始技能和起始存档；在原客户端可列出并选中。

- **持久、异常与验收重点**：按完整职业目录覆盖，包含名字字节边界、同名、满槽、无效分支；不以仅job9通过代替全职业。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[SkillCatalog.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/SkillCatalog.cs)

#### F-012 同连接同角色重选

- **最新验收状态（2026-12-29 暂停）**：实际窄范围已验；整项其余场景未当然闭环。

- **优先级／状态**：P0；已有部分 dev 基础或组件证据；本条完整范围仍待逐项闭环。

- **触发与前置**：Town中再次C4

- **功能效果与规则**：不经C7重复选同角色时，按源注销与休息保存顺序继续，正确保留HUD和共享文档缓存。

- **持久、异常与验收重点**：真实TCP逐帧及数据库对照；必须证明进入分段选角路径，不能仅收到回复或全部回落旧入口。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[GameServer.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs)

#### F-013 同连接跨角色选角

- **最新验收状态（2026-12-29 暂停）**：实际窄范围已验；整项其余场景未当然闭环。

- **优先级／状态**：P0；已有部分 dev 基础或组件证据；本条完整范围仍待逐项闭环。

- **触发与前置**：A角色直接C4选B

- **功能效果与规则**：保存和注销旧角色A所需状态，再按源已经采用B的时点继续初始化；B不得继承A的背包、任务、休息和角色私有状态。

- **持久、异常与验收重点**：同账号共享材料、冒险团、共享邮箱保持共享；角色私有数据不串号，旧角色失败保存遵循源继续或终止规则。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[GameServer.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs)

#### F-014 旧名单与当前角色存档不一致

- **最新验收状态（2026-12-29 暂停）**：实际窄范围已验；整项其余场景未当然闭环。

- **优先级／状态**：P0；已有部分 dev 基础或组件证据；本条完整范围仍待逐项闭环。

- **触发与前置**：C4前另一合法操作已改存档

- **功能效果与规则**：按源使用缓存Roster、Selected及当前物理行的真实顺序处理；不能先用新行冒充旧Selected，隐藏固定材料版号也须保持。

- **持久、异常与验收重点**：逐项覆盖钱包变化、JSON格式变化、Name/Level/Job头部变化、正池和余额归零但版号变更。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[CharStore.Gifts.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/CharStore.Gifts.cs)

#### F-015 选角各保存阶段失败

- **最新验收状态（2026-12-29 暂停）**：实际窄范围已验；整项其余场景未当然闭环。

- **优先级／状态**：P0；候选或局部证据已有；未计入 dev 完成交付，需完成宿主接入与独立验收。

- **触发与前置**：C4每个独立存储点

- **功能效果与规则**：按Source在Starter、等级、技能、任务、日刷新、共享任务、邮箱、Arad、公会等阶段的分支继续、重读或断开。

- **持久、异常与验收重点**：早期真实提交保留；尚未执行的阶段不能提前提交。不能把整个C4重新包装成一次大事务。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[GameServer.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs)

#### F-016 选角各发送边界断开

- **最新验收状态（2026-12-29 暂停）**：实际窄范围已验；整项其余场景未当然闭环。

- **优先级／状态**：P0；已有部分 dev 基础或组件证据；本条完整范围仍待逐项闭环。

- **触发与前置**：ACK/Select/Area/Adventure/Details/AfterMail/Ready

- **功能效果与规则**：断线时仅有真实成功前缀；客户端没有收到的包不补记为成功；源已保存的角色和文档仍保留。

- **持久、异常与验收重点**：重新登录后从实际存档恢复；pending任务与外观标记只在源规定的成功写入时点更新。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[GameServer.Transport.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.Transport.cs)

#### F-017 第一次Arad尚未初始化的选角

- **最新验收状态（2026-12-29 暂停）**：实际窄范围已验；整项其余场景未当然闭环。

- **优先级／状态**：P0；已有部分 dev 基础或组件证据；本条完整范围仍待逐项闭环。

- **触发与前置**：全新账号首次C4

- **功能效果与规则**：生产宿主使用真实随机完成Arad初始化，所有非随机进度、目录、通知及存储次序仍与源一致。

- **持久、异常与验收重点**：现有预初始化Arad的TCP样例不替代此项；合法随机集合、唯一性和持久化均校验，重登不得重新抽同一周期。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[GameServer.Arad.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.Arad.cs)

#### F-018 初始展示完整性

- **最新验收状态（2026-12-29 暂停）**：实际窄范围已验；整项其余场景未当然闭环。

- **优先级／状态**：P0；已有部分 dev 基础或组件证据；本条完整范围仍待逐项闭环。

- **触发与前置**：C4全部通知

- **功能效果与规则**：覆盖背包、装备、时装、宠物、勋章、符文、仓库、任务、技能、主题、公会、活动、称号和账号名册的源通知顺序。

- **持久、异常与验收重点**：对有数据、空数据、旧档案和特殊角色逐场景验证；字段未接入时不能静默发空列表冒充完成。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[GameServer.EntryState.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.EntryState.cs)

#### F-019 选角期间的共享邮箱缓存

- **最新验收状态（2026-12-29 暂停）**：实际窄范围已验；整项其余场景未当然闭环。

- **优先级／状态**：P0；已有部分 dev 基础或组件证据；本条完整范围仍待逐项闭环。

- **触发与前置**：第一次载入及后续C4

- **功能效果与规则**：同GameServer的共享auction缓存按源加载与复用，缓存修订为0但无物理文档也是有效状态。

- **持久、异常与验收重点**：SQL同版本内容与内存缓存可不同；不得为让测试相等而强制重载或凭空插入文档。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[GameServer.Mailbox.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.Mailbox.cs)

#### F-020 删除特殊职业角色

- **后续范围扩展（2026-12-30）**：#438经真实原C681报名历史取得输入，主控3条C6/21帧与最终Actions通过；仅可信无操作员文件的固定关闭配置下保留旧报名不额外禁删。配置文件环境/开放活动/其它绑定独立开放，不新增需求计数。[原输入与边界](BLADE_DELETE_REGISTERED_OFF_20261230.md)。

- **最新验收状态（2026-12-30）**：实际窄范围已验。#435固定fd72，在活动master关闭/新成长注册缺省的旧角色范围，主控实际C6共40命令/273帧、名单转换保存失败、删除事务零ACK回滚/重登，以及独立旧保护全流程通过；三套最终Actions通过。[首批范围](BLADE_DELETE_FD72_20261230.md)、[转换失败](BLADE_DELETE_SAVE_FAILURE_20261230.md)、[事务回滚](BLADE_DELETE_STORAGE_20261230.md)。未外推开放活动注册、多在线及所有角色组合。

- **优先级／状态**：P0；已有旧角色实际宿主证据，未覆盖的活动注册与其它组合继续逐项闭环。

- **触发与前置**：C6与BladeSong限制

- **功能效果与规则**：按源校验特殊职业账号资料与删除条件，删除后更新名单及相关可见状态。

- **持久、异常与验收重点**：按身份而非过期名单序号执行；无资格、在线或条件不满足时保留原角色及资产。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[GameServer.BladeSong.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.BladeSong.cs)

### 5.3 城镇与频道

#### F-021 保存公共城镇落点

- **最新验收状态（2026-12-29 暂停）**：实际窄范围已验；整项其余场景未当然闭环。

- **优先级／状态**：P0；已有部分 dev 基础或组件证据；本条完整范围仍待逐项闭环。

- **触发与前置**：C7、断线、确认进副本

- **功能效果与规则**：在源要求的离城点保存last_public_town及坐标方向，保持保存发生在清Selected或切阶段之前。

- **持久、异常与验收重点**：每个保存点独立验证；单独完成C7保存不足以覆盖断线与进副本。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[GameServer.TownResume.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.TownResume.cs)

#### F-022 从登录房间恢复公共城镇

- **最新验收状态（2026-12-29 暂停）**：实际窄范围已验；整项其余场景未当然闭环。

- **优先级／状态**：P0；候选或局部证据已有；未计入 dev 完成交付，需完成宿主接入与独立验收。

- **触发与前置**：C36或赛丽亚房间出口

- **功能效果与规则**：读取合法保存落点和真实Regions目录，恢复原区域、门和坐标，不能一律落到艾尔文防线。

- **持久、异常与验收重点**：保存值缺失、null、错误类型、未知Town/Area与坏方向采用源默认处理，不能据此拒绝整个角色。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[GameServer.TownResume.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.TownResume.cs)

#### F-023 直接与停留后出赛丽亚房间

- **最新验收状态（2026-12-29 暂停）**：实际窄范围已验；整项其余场景未当然闭环。

- **优先级／状态**：P0；已有部分 dev 基础或组件证据；本条完整范围仍待逐项闭环。

- **触发与前置**：C35/C623及门计时

- **功能效果与规则**：保留原门区判定、移动计时、迟到包保护和目标门；直接出门与C36的保存和N23发送先后分别实现。

- **持久、异常与验收重点**：第一或第二个区域包失败时保存结果按源保留；旧房间坐标不广播到新区域。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[GameServer.TownResume.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.TownResume.cs)

#### F-024 公共地区域完整目录

- **最新验收状态（2026-12-29 暂停）**：实际窄范围已验；整项其余场景未当然闭环。

- **优先级／状态**：P0；已有部分 dev 基础或组件证据；本条完整范围仍待逐项闭环。

- **触发与前置**：所有源公共区域

- **功能效果与规则**：支持源合法街区和出口，不只支持38区；越界、特权区域、特殊频道和职业限制使用对应策略。

- **持久、异常与验收重点**：目录从冻结Source原数据生成并校验，不能凭手写少量坐标替代完整区域；后续PVF查询修改经用户插件。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[TownResume.Pvf.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/TownResume.Pvf.cs)

#### F-025 城镇同屏玩家出现与离开

- **最新验收状态（2026-12-29 暂停）**：实际窄范围已验；整项其余场景未当然闭环。

- **优先级／状态**：P0；已有部分 dev 基础或组件证据；本条完整范围仍待逐项闭环。

- **触发与前置**：进入/离开/换频道/断线

- **功能效果与规则**：相同可见城镇中的玩家看到对方出现、移动、外观与消失；不同区域和不可见状态隔离。

- **持久、异常与验收重点**：在线名单清理仅作用本peer；并发选角与旧连接退出不能错误移除新持有者。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[GameServer.ChannelPresence.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.ChannelPresence.cs)

#### F-026 长时间城镇停留称号

- **最新验收状态（2026-12-29 暂停）**：实际窄范围已验；整项其余场景未当然闭环。

- **优先级／状态**：P0；已有部分 dev 基础或组件证据；本条完整范围仍待逐项闭环。

- **触发与前置**：原ObserveTownTitle触发

- **功能效果与规则**：按源连续城镇停留条件记录对应称号事实；离开城镇按源重置或结束计时。

- **持久、异常与验收重点**：使用原单调时钟与5小时条件，短流程没有变化不代表长期计时已实现；领取与记录需持久且去重。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[TitleBook.TownStay.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/TitleBook.TownStay.cs)

#### F-027 休息计时显示和保存

- **最新验收状态（2026-12-29 暂停）**：实际窄范围已验；整项其余场景未当然闭环。

- **优先级／状态**：P0；已有部分 dev 基础或组件证据；本条完整范围仍待逐项闭环。

- **触发与前置**：全资料N2、更新、离城注销

- **功能效果与规则**：只有源指定的全资料模式建立或恢复休息计时；显示增量与实际持久化分开。

- **持久、异常与验收重点**：逐秒重复、同秒、换角色、保存失败、断开均覆盖；不能把任何N2都当成休息初始化。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[GameServer.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs)

#### F-028 米娅通讯器登船

- **最新验收状态（2026-12-30 #551）**：实际窄范围已验；F028 #551 实际原版与原生当前本人普通受控96级角色完成两次真实历史任务与阵营3870，源 C1422/C1449 取得一枚合法持有永久通讯器且12121/12122已完成；实际 C44 登船场景和 ACK/N14/N23/N24 对齐，立即 C507 拒绝、真实 C3 退出与重新认证/C4 后仍拒绝2999ms，源定义边界后 C507 再登船，保留道具、整角色物理状态、旧态/错误/写失败回滚，源原版实际及原生显式受控测试时钟验证毫秒边界，不修改生产时钟。专项 [52689217910](https://github.com/panliming666/dof100-rust/actions/runs/52689217910)/job163061675148 全绿。open→narrow；不含活跃12122使用事实、其他职业角色或其他入口，非全部任务/登船范围。

- **优先级／状态**：P0；已有部分 dev 基础或组件证据；本条完整范围仍待逐项闭环。

- **触发与前置**：C44或C507原通讯器动作

- **功能效果与规则**：96级且完成12121，在普通频道22城镇使用10312154前往原飞艇目标；成功写角色级3000ms使用戳，任务12122已接时登记使用事实。

- **持久、异常与验收重点**：通讯器保留在包内；换连接不能绕过冷却，未来或非法时间戳不缩短冷却；错误请求返回原原因及命令各自ACK。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[GameServer.Airship.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.Airship.cs)

### 5.4 普通副本与战斗

#### F-029 普通副本各难度资格

- **最新验收状态（2026-12-29 暂停）**：实际窄范围已验；整项其余场景未当然闭环。

- **优先级／状态**：P0；已有部分 dev 基础或组件证据；本条完整范围仍待逐项闭环。

- **触发与前置**：C15/C16

- **功能效果与规则**：显示与原等级、任务、难度、门票和疲劳规则一致的可选项目，入场时再次验证实时条件。

- **持久、异常与验收重点**：拒绝不得误扣资源；成功入场按原保存点扣除并初始化单一RoomRuntime。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[GameServer.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs)

#### F-030 入场与先前牌局清理

- **最新验收状态（2026-12-29 暂停）**：实际窄范围已验；整项其余场景未当然闭环。

- **优先级／状态**：P0；已有部分 dev 基础或组件证据；本条完整范围仍待逐项闭环。

- **触发与前置**：新16/直接42/退场

- **功能效果与规则**：在源要求时补领未领取免费牌或结束旧牌局，然后进入新的运行；不能复制上一场牌或把新运行覆盖掉。

- **持久、异常与验收重点**：牌局与Session成员映射保持；C4/C7的保留规则与C16成功重置规则分别处理。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[GameServer.AutomaticCards.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.AutomaticCards.cs)

#### F-031 首次加载与重复加载

- **最新验收状态（2026-12-29 暂停）**：实际窄范围已验；整项其余场景未当然闭环。

- **优先级／状态**：P0；已有部分 dev 基础或组件证据；本条完整范围仍待逐项闭环。

- **触发与前置**：C37当前房间

- **功能效果与规则**：角色、怪物、属性、特殊对象、掉落和用户状态按原首次与重报行为发布。

- **持久、异常与验收重点**：错误房间、过期包、已退场及非拥有者不改变运行；合法重报不重复扣疲劳或生成奖励。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[GameServer.Loading.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.Loading.cs)

#### F-032 普通对象与机关

- **最新验收状态（2026-12-29 暂停）**：实际窄范围已验；整项其余场景未当然闭环。

- **优先级／状态**：P0；已有部分 dev 基础或组件证据；本条完整范围仍待逐项闭环。

- **触发与前置**：C39及对应交互

- **功能效果与规则**：按原被动对象、箱子、怪物及门的区别登记事实，正确完成机关、剧情条件和后续开门。

- **持久、异常与验收重点**：未知对象、重复对象与旧地图目标保留源拒绝或静默，不把所有对象都当可发经验的怪物。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[GameServer.QuestObjects.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.QuestObjects.cs)

#### F-033 击杀经验与耐久独立保存

- **最新验收状态（2026-12-29 暂停）**：实际窄范围已验；整项其余场景未当然闭环。

- **优先级／状态**：P0；已有部分 dev 基础或组件证据；本条完整范围仍待逐项闭环。

- **触发与前置**：C39

- **功能效果与规则**：先发送原掉落或目标通知，再按源独立提交经验、采用死亡集合、提交磨损及发布对应增量。

- **持久、异常与验收重点**：经验失败、磨损失败、N38/N37/N14断开分别保留实际已完成提交；拒绝与继续规则不得统一。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[GameServer.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs)

#### F-034 满级经验与账号精通

- **最新验收状态（2026-12-29 暂停）**：实际窄范围已验；整项其余场景未当然闭环。

- **优先级／状态**：P0；已有部分 dev 基础或组件证据；本条完整范围仍待逐项闭环。

- **触发与前置**：100级C39/C46

- **功能效果与规则**：满级经验按源计入冒险团或精通权威；角色经验公式、旧Selected和当前物理行的使用时点一致。

- **持久、异常与验收重点**：权威总量与显示缓存分开，饱和上限、显示更新时点和发包失败均对照，不要求总量永远严格增加。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[GameServer.Adventure.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.Adventure.cs)

#### F-035 金币拾取新领取

- **最新验收状态（2026-12-29 暂停）**：实际窄范围已验；整项其余场景未当然闭环。

- **优先级／状态**：P0；已有部分 dev 基础或组件证据；本条完整范围仍待逐项闭环。

- **触发与前置**：C43金币地面项

- **功能效果与规则**：按原金币值及修正得到实际增量，先保存角色资产及回执，再记录独立玩法事实，发布钱包和地面移除。

- **持久、异常与验收重点**：旧Selected原串CAS、固定池临时视图及竞争领取正确；保存失败返回源拒绝，不能把旧钱包写回。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[GameServer.DungeonRewards.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.DungeonRewards.cs)

#### F-036 物品拾取新领取

- **最新验收状态（2026-12-29 暂停）**：实际窄范围已验；整项其余场景未当然闭环。

- **优先级／状态**：P0；已有部分 dev 基础或组件证据；本条完整范围仍待逐项闭环。

- **触发与前置**：C43物品地面项

- **功能效果与规则**：按物品堆叠、槽位、属性、期限和背包容量增加库存，发出原完整增量、提示和地面状态。

- **持久、异常与验收重点**：未知地面键、满包、锁定和已经领取按源处理；同实例和期限元数据不丢失。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[GameServer.DungeonRewards.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.DungeonRewards.cs)

#### F-037 已有拾取凭据重报

- **最新验收状态（2026-12-29 暂停）**：实际窄范围已验；整项其余场景未当然闭环。

- **优先级／状态**：P0；已有部分 dev 基础或组件证据；本条完整范围仍待逐项闭环。

- **触发与前置**：C43 receipt已存在

- **功能效果与规则**：按原ReplayedDungeonReceipt读取当前角色；仅返回实际已有的领取结果，不进行第二次资产写入。

- **持久、异常与验收重点**：当前凭据被删除、钱包变化、堆叠增加或移槽分别验证；必要可见增量与Journey事实按源产生，不将重报简单统一成静默。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[GameServer.DungeonRewards.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.DungeonRewards.cs)

#### F-038 结算复活通知失败

- **最新验收状态（2026-12-29 暂停）**：仅独立组件或静态证据；真实入口/整项验收未闭环。

- **优先级／状态**：P0；已有部分 dev 基础或组件证据；本条完整范围仍待逐项闭环。

- **触发与前置**：C46的N32发送失败

- **功能效果与规则**：按源SendToSession捕获自发送失败后继续冻结牌局及经验提交，下一直接发送才因传输失败结束。

- **持久、异常与验收重点**：不得回滚已保存经验，也不得继续写后续包；保留caught与终止的不同状态。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[GameServer.AutomaticCards.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.AutomaticCards.cs)

#### F-039 结算牌局生成和冻结

- **最新验收状态（2026-12-29 暂停）**：实际窄范围已验；整项其余场景未当然闭环。

- **优先级／状态**：P0；候选或局部证据已有；未计入 dev 完成交付，需完成宿主接入与独立验收。

- **触发与前置**：C46

- **功能效果与规则**：使用源奖励等级、权益、增益、难度、职业及活动公式抽牌并冻结；重复打开不重新抽奖。

- **持久、异常与验收重点**：随机取值通过真实目录校验；生产使用实际随机，测试只重放已验证随机输入而不回放预制整包。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[GameServer.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs)

#### F-040 免费牌资产领取

- **最新验收状态（2026-12-29 暂停）**：实际窄范围已验；整项其余场景未当然闭环。

- **优先级／状态**：P0；已有部分 dev 基础或组件证据；本条完整范围仍待逐项闭环。

- **触发与前置**：C71/C72/自动补领

- **功能效果与规则**：按原免费次数、奖励、容量和回执发放资产，保留奖励资产、预留、文档与确认的独立阶段。

- **持久、异常与验收重点**：中途任何失败不重复发放先前已到账物品；重复领、换角色和重登后的凭据有效。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[GameServer.AutomaticCards.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.AutomaticCards.cs)

#### F-041 付费牌购买与领取

- **最新验收状态（2026-12-29 暂停）**：实际窄范围已验；整项其余场景未当然闭环。

- **优先级／状态**：P0；已有部分 dev 基础或组件证据；本条完整范围仍待逐项闭环。

- **触发与前置**：付费牌选择

- **功能效果与规则**：按当前牌局和玩家实际金币校验费用，发放原付费奖励并发布所有者信息。

- **持久、异常与验收重点**：扣款与领奖关系、金币不足、存档原串变化、重复确认、满包转邮件及文档失败逐项验收。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[GameServer.AutomaticCards.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.AutomaticCards.cs)

#### F-042 牌局发布集合时序

- **最新验收状态（2026-12-29 暂停）**：仅独立组件或静态证据；真实入口/整项验收未闭环。

- **优先级／状态**：P0；已有部分 dev 基础或组件证据；本条完整范围仍待逐项闭环。

- **触发与前置**：C71确认发送

- **功能效果与规则**：发送前建立Source要求的viewer空集合，成功写入确认后再并入实际所有者。

- **持久、异常与验收重点**：写失败保留已创建的空集合与已发资产，但不能提前采用尚未成功发布的拥有者。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[GameServer.AutomaticCards.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.AutomaticCards.cs)

#### F-043 自动牌局领取

- **最新验收状态（2026-12-29 暂停）**：实际窄范围已验；整项其余场景未当然闭环。

- **优先级／状态**：P0；候选或局部证据已有；未计入 dev 完成交付，需完成宿主接入与独立验收。

- **触发与前置**：每命令前后及空闲到期

- **功能效果与规则**：按原到期时钟自动处理符合条件的牌局；空闲计时和手动操作使用同一状态和锁序。

- **持久、异常与验收重点**：完整wrapper保留前后两次auto；空闲auto不擅自执行整套命令后缀或重复邮件和冒险团同步。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[GameServer.AutomaticCards.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.AutomaticCards.cs)

#### F-044 满包翻牌邮件

- **最新验收状态（2026-12-29 暂停）**：实际窄范围已验；整项其余场景未当然闭环。

- **优先级／状态**：P0；候选或局部证据已有；未计入 dev 完成交付，需完成宿主接入与独立验收。

- **触发与前置**：翻牌奖励无法直接入包

- **功能效果与规则**：按原寄信流程创建奖励邮件、投递凭据和确认状态；客户端收到正确未读及奖励提示。

- **持久、异常与验收重点**：每封邮件时间独立采样；已建邮件但后续标记失败按源保留，重试不多寄；NextId和部分成功一致。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[AuctionHouse.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/AuctionHouse.cs)

#### F-045 完整普通战斗派发外壳

- **最新验收状态（2026-12-29 暂停）**：实际窄范围已验；整项其余场景未当然闭环。

- **优先级／状态**：P0；已有部分 dev 基础或组件证据；本条完整范围仍待逐项闭环。

- **触发与前置**：39/43/46/69/70/71/72/1715

- **功能效果与规则**：依源顺序执行pre-auto、Core、城镇称号与休息、恢复牌、post-auto、邮件、205和冒险团，最后执行socket场景和外观后置。

- **持久、异常与验收重点**：原opcode保持；旧post_dispatch不得重复执行已处理的后缀；控时和每次保存使用单一权威。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[GameServer.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs)

#### F-046 回城两次保存与外观就绪

- **最新验收状态（2026-12-29 暂停）**：实际窄范围已验；整项其余场景未当然闭环。

- **优先级／状态**：P0；已有部分 dev 基础或组件证据；本条完整范围仍待逐项闭环。

- **触发与前置**：C42及后续143/1715/35/623

- **功能效果与规则**：按源分别写回城休息和称号，先发布场景与完整资料，再在规定确认点发布最终外观。

- **持久、异常与验收重点**：第一成功第二失败、旧Selected头部变化、发送中断及重复就绪分别验收；不把物理新元数据提前替换旧Selected。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[GameServer.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs)

#### F-047 普通队伍同步战斗

- **最新验收状态（2026-12-29 暂停）**：仅独立组件或静态证据；真实入口/整项验收未闭环。

- **优先级／状态**：P0；已有部分 dev 基础或组件证据；本条完整范围仍待逐项闭环。

- **触发与前置**：组队普通副本

- **功能效果与规则**：队长、成员、地图、加载、怪物、掉落和结算按源同步；离线、退出和补入限制一致。

- **持久、异常与验收重点**：同一运行的多个成员共享事实，角色资产与贡献仍独立；不能用单人副本测试代表组队完成。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[GameServer.OrdinaryParty.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.OrdinaryParty.cs)

#### F-048 死亡与复活资源

- **最新验收状态（2026-12-29 暂停）**：仅独立组件或静态证据；真实入口/整项验收未闭环。

- **优先级／状态**：P0；已有部分 dev 基础或组件证据；本条完整范围仍待逐项闭环。

- **触发与前置**：C40/C41/C30

- **功能效果与规则**：玩家死亡标记、可用复活方式、复活币或冒险团次数与回传生命状态按原版处理。

- **持久、异常与验收重点**：活人重复复活、无币、无次数、已退出房间、旧peer及并发请求均不多扣或多恢复。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[GameServer.AdventureRevival.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.AdventureRevival.cs)

#### F-049 UDP战斗中继

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P0；已有部分 dev 基础或组件证据；本条完整范围仍待逐项闭环。

- **触发与前置**：原UDP报告和Relay

- **功能效果与规则**：按源房间、队伍、角色及端点转发原战斗数据，合法玩家能完成依赖UDP的交互。

- **持久、异常与验收重点**：只实现原中继和互通校验，保留错误端点、过期成员、断线清理及数据包边界；不得开放跨队伍广播。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[GameServer.Relay.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.Relay.cs)

#### F-050 场景能量物件掉材料

- **最新验收状态（2026-12-29 暂停）**：实际窄范围已验；整项其余场景未当然闭环。

- **优先级／状态**：P0；已有部分 dev 基础或组件证据；本条完整范围仍待逐项闭环。

- **触发与前置**：原PowerObjectCount覆盖地图

- **功能效果与规则**：仅实际地图中的合法物件报告消耗本次入场物件次数；前四图按1500/10000给3341，其他源图按2600/10000给10099829。

- **持久、异常与验收重点**：未命中仍耗该次物件；回到同房不返次数，不冒充16位怪物发N38；真实入包凭据和满材料栏反馈保持。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[GameServer.PowerMaterials.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.PowerMaterials.cs)

### 5.5 组队与公会

#### F-051 组队邀请发起

- **最新验收状态（2026-12-29 暂停）**：实际窄范围已验；整项其余场景未当然闭环。

- **优先级／状态**：P1；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **触发与前置**：玩家菜单及C12

- **功能效果与规则**：校验邀请人与目标在线状态、距离或频道、已有队伍和互斥运行，向目标显示原邀请。

- **持久、异常与验收重点**：邀请有效期、重复邀请、目标换角或退出需正确失效，不提前把目标加入成员表。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[GameServer.PartyInvites.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.PartyInvites.cs)

#### F-052 组队邀请接受

- **最新验收状态（2026-12-29 暂停）**：实际窄范围已验；整项其余场景未当然闭环。

- **优先级／状态**：P1；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **触发与前置**：C11接受

- **功能效果与规则**：只有原邀请的目标可接受，成功加入正确队伍并更新双方及已有成员视图。

- **持久、异常与验收重点**：原邀请被消费一次，过期及身份变化按源拒绝，不能出现同一角色属于两个队伍。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[GameServer.PartyInvites.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.PartyInvites.cs)

#### F-053 组队邀请拒绝与取消

- **最新验收状态（2026-12-29 暂停）**：实际窄范围已验；整项其余场景未当然闭环。

- **优先级／状态**：P1；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **触发与前置**：C11拒绝/原取消

- **功能效果与规则**：撤销对应邀请并通知原参与者，保留原已有队伍状态。

- **持久、异常与验收重点**：重复或迟到拒绝不取消新的邀请；断线清理不误删其他会话邀请。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[GameServer.PartyInvites.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.PartyInvites.cs)

#### F-054 队长和成员管理

- **最新验收状态（2026-12-29 暂停）**：实际窄范围已验；整项其余场景未当然闭环。

- **优先级／状态**：P1；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **触发与前置**：原队伍菜单

- **功能效果与规则**：实现源提供的成员处理及队长规则，变更后所有成员看到同一队长、成员顺序及状态。

- **持久、异常与验收重点**：权限、目标归属、入场阶段及并发变更检查与源一致。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[PartyHub.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/PartyHub.cs)

#### F-055 组队网络端点同步

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **触发与前置**：C2及成员状态变化

- **功能效果与规则**：队伍成员得到当前合法的地址和网络类型，用于原UDP连接或房间建立。

- **持久、异常与验收重点**：端点绑定角色和peer，换角或离队清除旧端点，不把客户端任意地址发布到无关队伍。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[PartyUdp.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/PartyUdp.cs)

#### F-056 检查公会名称

- **最新验收状态（2026-12-29 暂停）**：实际窄范围已验；整项其余场景未当然闭环。

- **优先级／状态**：P1；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **触发与前置**：C156

- **功能效果与规则**：校验会名、重名、格式和原NPC上下文，返回许可并建立有时效的建会意图。

- **持久、异常与验收重点**：失败和取消必须清意图；不能把查询名称当成已创建公会。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[GameServer.Guild.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.Guild.cs)

#### F-057 确认创建公会

- **最新验收状态（2026-12-29 暂停）**：实际窄范围已验；整项其余场景未当然闭环。

- **优先级／状态**：P1；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **触发与前置**：C733/C68及聊天确认

- **功能效果与规则**：先匹配同会名及原NPC确认，再按源费用、资格创建公会和会长成员，发布成员和公会页。

- **持久、异常与验收重点**：未经检查、意图过期、名字被占、费用不足及重复确认不能创建第二公会。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[GameServer.Guild.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.Guild.cs)

#### F-058 取消建会

- **最新验收状态（2026-12-29 暂停）**：实际窄范围已验；整项其余场景未当然闭环。

- **优先级／状态**：P1；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **触发与前置**：C158/C735及聊天取消

- **功能效果与规则**：清理当前建会意图并返回原确认，不扣费用、不保留幽灵公会。

- **持久、异常与验收重点**：错误体长度或迟到取消按原拒绝，不影响其他已完成公会。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[GameServer.Guild.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.Guild.cs)

#### F-059 公会申请列表与投递

- **最新验收状态（2026-12-29 暂停）**：实际窄范围已验；整项其余场景未当然闭环。

- **优先级／状态**：P1；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **触发与前置**：原申请相关命令

- **功能效果与规则**：查询有权看到的申请或提交入会申请，显示正确申请角色、状态和时间。

- **持久、异常与验收重点**：资格、申请上限、重复申请及已入会状态检查，申请不能自动变成正式成员。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[GameServer.GuildApplications.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.GuildApplications.cs)

#### F-060 批准与拒绝入会申请

- **最新验收状态（2026-12-29 暂停）**：实际窄范围已验；整项其余场景未当然闭环。

- **优先级／状态**：P1；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **触发与前置**：原申请管理子操作

- **功能效果与规则**：有权限成员可批准或拒绝目标申请，批准后新成员和公会成员页同时更新。

- **持久、异常与验收重点**：会长权限、剩余人数、申请有效性和并发批准保持一致，只入会一次。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[GameServer.GuildApplications.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.GuildApplications.cs)

#### F-061 公会邀请与答复

- **最新验收状态（2026-12-29 暂停）**：实际窄范围已验；整项其余场景未当然闭环。

- **优先级／状态**：P1；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **触发与前置**：C151/C152

- **功能效果与规则**：向合法目标发起邀请，只有对应被邀请人可接受或拒绝，显示原版邀请与入会结果。

- **持久、异常与验收重点**：有效期、成员上限、重复邀请、换角及同人已有公会分别处理。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[GameServer.GuildInvitations.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.GuildInvitations.cs)

#### F-062 退出公会

- **最新验收状态（2026-12-29 暂停）**：实际窄范围已验；整项其余场景未当然闭环。

- **优先级／状态**：P1；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **触发与前置**：C153本人及聊天确认

- **功能效果与规则**：按源确认、限制和费用离开公会，清除成员关系并更新本人及其他成员可见状态。

- **持久、异常与验收重点**：不删除角色资产；重复或旧连接退出不影响新成员关系。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[GameServer.Guild.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.Guild.cs)

#### F-063 踢出公会成员

- **最新验收状态（2026-12-29 暂停）**：实际窄范围已验；整项其余场景未当然闭环。

- **优先级／状态**：P1；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **触发与前置**：C153他人分支

- **功能效果与规则**：验证管理权限及目标成员，移除目标并推送原退出通知，更新名单和相关权限。

- **持久、异常与验收重点**：禁止踢出不允许的等级或自身，目标已离会时按原结果处理。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[GameServer.Guild.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.Guild.cs)

#### F-064 公会公告

- **最新验收状态（2026-12-29 暂停）**：实际窄范围已验；整项其余场景未当然闭环。

- **优先级／状态**：P1；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **触发与前置**：C154

- **功能效果与规则**：按文本编码与长度修改公会公告，成员重新打开页可见新内容。

- **持久、异常与验收重点**：无权限、非法字节和保存失败保留原公告并显示对应失败。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[GameServer.Guild.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.Guild.cs)

#### F-065 会长转移

- **最新验收状态（2026-12-29 暂停）**：实际窄范围已验；整项其余场景未当然闭环。

- **优先级／状态**：P1；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **触发与前置**：C155

- **功能效果与规则**：校验目标成员及会长权限，按原规则将会长身份移交并通知相关成员。

- **持久、异常与验收重点**：身份变更和持久化一致，重复、目标离会及并发管理不形成双会长。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[GameServer.Guild.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.Guild.cs)

#### F-066 成员备注

- **最新验收状态（2026-12-29 暂停）**：实际窄范围已验；整项其余场景未当然闭环。

- **优先级／状态**：P1；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **触发与前置**：C224

- **功能效果与规则**：有权限用户修改原版允许的成员或公会备注，页面和重登后记录一致。

- **持久、异常与验收重点**：目标、文本限制和权限检查与源保持，不改公告或其他备注。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[GameServer.Guild.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.Guild.cs)

#### F-067 解散公会

- **最新验收状态（2026-12-29 暂停）**：实际窄范围已验；整项其余场景未当然闭环。

- **优先级／状态**：P1；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **触发与前置**：C303及聊天确认

- **功能效果与规则**：按原权限和确认流程解散公会，清理成员归属及源规定的场景或邀请状态。

- **持久、异常与验收重点**：未经确认、非会长或不符合限制不得解散；失败保留原公会。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[GameServer.Guild.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.Guild.cs)

#### F-068 公会资料与成员分页

- **最新验收状态（2026-12-29 暂停）**：实际窄范围已验；整项其余场景未当然闭环。

- **优先级／状态**：P1；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **触发与前置**：C74/339/67/139/140/141/1447/1448

- **功能效果与规则**：各接口返回原字段、排序、页码、在线状态和等级信息，支持跨账号成员。

- **持久、异常与验收重点**：分页边界和无权限不返回其他公会数据；查询本身不创建贡献或领奖记录。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[GameServer.Guild.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.Guild.cs)

#### F-069 成员职级分配

- **最新验收状态（2026-12-29 暂停）**：实际窄范围已验；整项其余场景未当然闭环。

- **优先级／状态**：P1；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **触发与前置**：C126

- **功能效果与规则**：验证目标成员、地区和管理权限，按源设置职级并刷新成员的权限与列表。

- **持久、异常与验收重点**：不得越权提升、调整不允许的成员或因重复请求消耗资源。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[GameServer.GuildExtension.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.GuildExtension.cs)

#### F-070 职级权限设置

- **最新验收状态（2026-12-29 暂停）**：实际窄范围已验；整项其余场景未当然闭环。

- **优先级／状态**：P1；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **触发与前置**：C740

- **功能效果与规则**：保存指定公会职级的权限位，随后相关管理操作按新权限核验。

- **持久、异常与验收重点**：无效职级、位掩码或管理者权限不足拒绝；不会修改其他职级。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[GameServer.GuildExtension.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.GuildExtension.cs)

#### F-071 职级名称修改

- **最新验收状态（2026-12-29 暂停）**：实际窄范围已验；整项其余场景未当然闭环。

- **优先级／状态**：P1；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **触发与前置**：C741

- **功能效果与规则**：校验原文本长度及职级，保存自定义名称并刷新公会职级页。

- **持久、异常与验收重点**：错误编码、无效级别及失败保存保留旧名称。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[GameServer.GuildExtension.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.GuildExtension.cs)

#### F-072 公会大厅初始化

- **最新验收状态（2026-12-29 暂停）**：实际窄范围已验；整项其余场景未当然闭环。

- **优先级／状态**：P1；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **触发与前置**：C1761

- **功能效果与规则**：读取大厅、设施、福利和制作完成状态，按源在需要时交付已到期制作奖励后发布大厅页。

- **持久、异常与验收重点**：查询完成制作只发生一次；邮件或存档失败按源保留待恢复状态。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[GameServer.GuildExtension.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.GuildExtension.cs)

#### F-073 公会设施操作

- **最新验收状态（2026-12-30）**：#476 本人真实建会、6万普通捐款与3千公会资金指定Lv1设施契约，原版实际事务/回包构造与原生实际TCP/SQL、回滚/重放/重选隔离专项通过（[52670921065](https://github.com/panliming666/dof100-rust/actions/runs/52670921065)，job163001763186）；计窄范围证据，其他设施与成员/权限未闭环。

- **优先级／状态**：P1；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **触发与前置**：C1762 action1/2

- **功能效果与规则**：按NPC或设施及操作参数建立、升级或操作源支持设施，扣除原费用并保存设施等级与进度。

- **持久、异常与验收重点**：原权限、前置等级、资金、冷却与重复操作分别验证。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[GameServer.GuildExtension.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.GuildExtension.cs)

#### F-074 公会福利与制作

- **最新验收状态（2026-12-30）**：实际窄范围已验；#491 原版事务及原生 TCP/SQL [52673810647](https://github.com/panliming666/dof100-rust/actions/runs/52673810647)，job 163011156899：本人普通会长真实建会、捐款、有效契约后首次公共结晶体制作1004支付1万公会资金与到期前取消不退款，失败回滚/回执重放及重选验证；未完成定时制作、结晶体或物品奖励、其他福利与权限，整项未闭环。

- **优先级／状态**：P1；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **触发与前置**：C1762其他action

- **功能效果与规则**：按原福利、持续时间、制作输入和角色范围保存公会效果或制作任务，完成后显示或投递对应产物。

- **持久、异常与验收重点**：含12槽输入的请求须完整校验，成本、结束时间与凭据一致，不能用空输入绕过。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[GameServer.GuildExtension.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.GuildExtension.cs)

#### F-075 公会小组列表与成员管理

- **最新验收状态（2026-12-29 暂停）**：卡级专项已有证据；最终全量回归待做。

- **优先级／状态**：P1；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **触发与前置**：C1774各action

- **功能效果与规则**：分别实现小组列表、建立或改名、成员变更等源支持操作，按原固定字段编码返回结果。

- **持久、异常与验收重点**：每个action校验实际管理权限和成员身份；超长或填充错误不改变小组。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[GameServer.GuildExtension.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.GuildExtension.cs)

#### F-076 公会小组详情

- **最新验收状态（2026-12-29 暂停）**：实际窄范围已验；整项其余场景未当然闭环。

- **优先级／状态**：P1；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **触发与前置**：C1775

- **功能效果与规则**：按小组ID返回原名称、成员和状态，已删除或无权查看时采用原失败行为。

- **持久、异常与验收重点**：查询不创建新小组或变更成员，其他公会的小组隔离。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[GameServer.GuildExtension.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.GuildExtension.cs)

#### F-077 公会红包列表

- **最新验收状态（2026-12-29 暂停）**：实际窄范围已验；整项其余场景未当然闭环。

- **优先级／状态**：P1；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **触发与前置**：C1294

- **功能效果与规则**：显示当前可领取红包、原有效期和当日领取或花费统计。

- **持久、异常与验收重点**：过期红包及账号日限按原处理，查询不实际扣发红包资金。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[GameServer.GuildExtension.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.GuildExtension.cs)

#### F-078 公会红包历史

- **最新验收状态（2026-12-29 暂停）**：实际窄范围已验；整项其余场景未当然闭环。

- **优先级／状态**：P1；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **触发与前置**：C1296

- **功能效果与规则**：显示所选红包的原领取者、金额和状态，严格按有权查看的公会范围返回。

- **持久、异常与验收重点**：无效或跨公会红包不泄漏记录，重复查询不增加领取数。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[GameServer.GuildExtension.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.GuildExtension.cs)

#### F-079 发放公会红包

- **最新验收状态（2026-12-30 #540）**：实际窄范围已验；F079 #540 真实原版与原生同跑：受控当前本人普通单成员会长，合法测试余额5000，实际原版 C64 固定 SKU103941 支付5000取得一枚合法持有红包，真实 C1297 消耗一枚并按原版锁定4000、5份/24小时，三次正常持久写、两次回滚、错误/重复/重选及原版 list/history 对齐，未领取红包。合并时仅保留另已验 F095 与 F079 不同固定 SKU 两条互斥 C64 入口，本地对应两个目标 fmt/check 通过，合并冲突后的实际原版/原生专项 [52686909195](https://github.com/panliming666/dof100-rust/actions/runs/52686909195)/job163054128428 全绿。open→narrow；不含多成员、其他档位/钱包路径、领取 F080 或跨实例，不宣称全部功能。

- **优先级／状态**：P1；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **触发与前置**：C1297

- **功能效果与规则**：校验红包类型、金额及日限制，扣除发放者资源并创建可领取记录，刷新列表。

- **持久、异常与验收重点**：红包资金守恒；保存失败和重复请求不多扣、多建或超日限。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[GameServer.GuildExtension.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.GuildExtension.cs)

#### F-080 领取公会红包

- **最新验收状态（2026-12-30 #534/#542/#558）**：仍未闭环；原版领取真实验证及原生普通本人双成员合法入会、支付持有后发送已验，原生领取 C1298 尚待实际专项。

- **优先级／状态**：P1；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **触发与前置**：C1298

- **功能效果与规则**：验证成员、红包有效性及领取上限，发放原随机或固定金额并记录本账号领取。

- **持久、异常与验收重点**：同红包并发只领取一次，过期、领完和已领均使用原失败与刷新。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[GameServer.GuildExtension.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.GuildExtension.cs)

#### F-081 公会排名及搜索

- **最新验收状态（2026-12-29 暂停）**：卡级专项已有证据；最终全量回归待做。

- **优先级／状态**：P1；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **触发与前置**：C1498/1499

- **功能效果与规则**：区分原实时公会排行与明确未结算的月榜，按原排序和分页返回数据。

- **持久、异常与验收重点**：本地贡献不得冒充已结算月榜；合法空结果与参数失败分开。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[GameServer.GuildExtension.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.GuildExtension.cs)

#### F-082 公会商店与消耗品

- **最新验收状态（2026-12-30 #517）**：实际窄范围已验；F082 原真实公会贡献后，以原版服务显式周界时间在独立 SQL 中验证本人周领奖300枚公会硬币（#510 [52677355665](https://github.com/panliming666/dof100-rust/actions/runs/52677355665)/job163022825589），真实本人普通会长原契约、原版与原生认证入厅及安全返回零写（#514 [52678416558](https://github.com/panliming666/dof100-rust/actions/runs/52678416558)/job163026308465）；#517 以原真实领奖所得本人硬币独立原版/原生服务 SQL 完成五次固定490001533兑换，每次60枚、300→0且产物5，旧凭据、错误/耗尽/写失败无额外写 [52678820604](https://github.com/panliming666/dof100-rust/actions/runs/52678820604)/job163027652516 全绿，open→narrow。显式服务测试周界不视为实际运行时自然周界；尚无真实客户端 C17 周领奖/C21 商品兑换，其他商品/币种、礼包或道具效果、退会及完整功能未闭环。

- **优先级／状态**：P1；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **触发与前置**：公会商店及公会道具

- **功能效果与规则**：按贡献、金币或原币种支付并取得公会商品，公会药剂、礼包或宠物的使用分别验证。

- **持久、异常与验收重点**：兑换扣除和产物按原存储关系处理，退会与贡献变化不造成旧视图重复购买。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[GameServer.Guild.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.Guild.cs)

#### F-083 现代团本招募邀请

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **触发与前置**：原RaidInvite/Reply

- **功能效果与规则**：按现代团本容量、原等待包、成员资格与真正入场费用组织邀请、回复和离开招募。

- **持久、异常与验收重点**：源同团成员顺序及共享运行一致；过期邀请、队伍变化和成员不足按源拒绝，不能复用普通队伍票据。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[GameServer.RaidInvites.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.RaidInvites.cs)

### 5.6 社交与NPC

#### F-084 公开与附近聊天

- **最新验收状态（2026-12-29 暂停）**：实际窄范围已验；整项其余场景未当然闭环。

- **优先级／状态**：P2；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **触发与前置**：C17普通频道

- **功能效果与规则**：按原显示范围和文本编码发送聊天，发言人ID、姓名和频道字段真实。

- **持久、异常与验收重点**：长度、禁言、黑名单和当前身份限制按源执行，空文本和错误编码使用原拒绝。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[GameServer.Chat.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.Chat.cs)

#### F-085 私聊

- **最新验收状态（2026-12-29 暂停）**：实际窄范围已验；整项其余场景未当然闭环。

- **优先级／状态**：P2；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **触发与前置**：C17目标聊天

- **功能效果与规则**：按目标名称或身份找到原可达角色，双方收到符合原布局的私聊或错误提示。

- **持久、异常与验收重点**：离线、屏蔽、禁言和目标换角情形不泄漏错误身份，也不广播为公开消息。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[GameServer.Chat.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.Chat.cs)

#### F-086 队伍聊天

- **最新验收状态（2026-12-29 暂停）**：实际窄范围已验；整项其余场景未当然闭环。

- **优先级／状态**：P2；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **触发与前置**：C17队伍频道

- **功能效果与规则**：只向当前队伍成员发布消息，成员离队后立即停止接收该队聊天。

- **持久、异常与验收重点**：当前队伍关系从服务端读取，不能由客户端指定任意队伍收件人。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[GameServer.Chat.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.Chat.cs)

#### F-087 公会聊天

- **最新验收状态（2026-12-29 暂停）**：实际窄范围已验；整项其余场景未当然闭环。

- **优先级／状态**：P2；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **触发与前置**：C17公会频道

- **功能效果与规则**：仅当前公会成员接收源允许的公会消息，显示当前角色与公会信息。

- **持久、异常与验收重点**：退出、踢出或换公会后旧关系不得继续收消息；权限限制按源。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[GameServer.Chat.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.Chat.cs)

#### F-088 喇叭发言

- **最新验收状态（2026-12-29 暂停）**：仅独立组件或静态证据；真实入口/整项验收未闭环。

- **优先级／状态**：P2；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **触发与前置**：C17/C416特定分支

- **功能效果与规则**：识别源喇叭格式并验证所需道具或资格，按原范围发送广播。

- **持久、异常与验收重点**：消耗与发布时序保持原版，错误、重复和断线不产生额外道具消耗或伪广播。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[GameServer.Chat.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.Chat.cs)

#### F-089 好友在线状态推送

- **最新验收状态（2026-12-29 暂停）**：实际窄范围已验；整项其余场景未当然闭环。

- **优先级／状态**：P2；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **触发与前置**：登录选角退出换线

- **功能效果与规则**：好友名单显示准确在线或离线、角色和频道，不能把已退休连接当在线。

- **持久、异常与验收重点**：登录、C4、C7、注销和断线均更新源要求的对象，其他账号关系不改变。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[GameServer.Social.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.Social.cs)

#### F-090 黑名单增删与持久化

- **最新验收状态（2026-12-29 暂停）**：实际窄范围已验；整项其余场景未当然闭环。

- **优先级／状态**：P2；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **触发与前置**：C118/119/1530

- **功能效果与规则**：分别新增、移除或编辑原账号黑名单，重登及换角色继续生效。

- **持久、异常与验收重点**：重复、名单上限、自身目标、无效名字及并发更新按原规则处理。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[GameServer.Social.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.Social.cs)

#### F-091 专用耳环聊天兑换

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P2；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **触发与前置**：C17原TryEarringTrade

- **功能效果与规则**：只有匹配源文本和场景才执行耳环兑换，正常聊天继续走后续路由。

- **持久、异常与验收重点**：消耗、产物和反馈服从源专用处理，不把任意聊天当兑换确认。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[GameServer.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs)

#### F-092 成长注册专用聊天

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P2；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **触发与前置**：C17原TryGrowthRegistration

- **功能效果与规则**：识别源成长注册文本并进入真实资格确认，其他聊天不修改成长登记。

- **持久、异常与验收重点**：登记归属、活动开关和重复请求使用原账本，不对普通聊天生成奖励。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[GameServer.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs)

#### F-093 风暴聊天指令

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P2；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **触发与前置**：C17原TryStormChat

- **功能效果与规则**：按源风暴玩法文本更新对应引导或登记，不绕过入场前置。

- **持久、异常与验收重点**：源指令匹配失败继续普通聊天；旧运行不能操作新一轮状态。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[GameServer.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs)

#### F-094 单人教学专用聊天

- **最新验收状态（2026-12-30 #548/#559）**：仍未闭环；真实原版/原生普通教程前置已验，原版动态历史任务和合法移动及本人指引已验；原生 C1449/移动/指引仍待真实专项。

- **优先级／状态**：P2；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **触发与前置**：C17原TrySoloLesson

- **功能效果与规则**：触发源已开放的教学步骤与反馈，按实际教学状态推进。

- **持久、异常与验收重点**：未匹配不得吞掉普通聊天，已完成的教学不能多次发奖。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[GameServer.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs)

#### F-095 喇叭消息

- **最新验收状态（2026-12-30 #536）**：实际窄范围已验；F095 #536 在受控生成的普通当前本人50级及130点合法测试余额，实际原版 C64 SKU105955 支付取得一件喇叭并原生 C17 单次正常消耗，真实原版/原生同运行的当前本地已选普通角色回显与仅一个允许的本地生成收件角色收到 N118，方向屏蔽和名册角色零收到；称号进度+1、写失败回滚、重复/耗尽零写、重选重登、其他物理状态不变，专项 [52685219525](https://github.com/panliming666/dof100-rust/actions/runs/52685219525)/job163048598301 全绿。open→narrow；不含其他频道/地城/消息类型/跨实例或真实外部收件人，无自然等级/余额或全功能结论。

- **优先级／状态**：P2；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **触发与前置**：C17/416类型11/12/61/62/77

- **功能效果与规则**：按源喇叭类型验证资源、消息与发送范围，发布原角色信息与文本。

- **持久、异常与验收重点**：源允许范围和限频保持，未满足消耗条件不发全频道消息。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[GameServer.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs)

### 5.7 玩家交易

#### F-096 发送交易邀请

- **最新验收状态（2026-12-29 暂停）**：实际窄范围已验；整项其余场景未当然闭环。

- **优先级／状态**：P1；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **触发与前置**：C10交易菜单

- **功能效果与规则**：验证双方在同可交易城镇、在线且无冲突交易，目标收到含原token及时间的邀请。

- **持久、异常与验收重点**：邀请30秒期限及双方角色ID绑定；不满足条件返回原拒绝，不能提前扣除报价资产。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[GameServer.PlayerTrade.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.PlayerTrade.cs)

#### F-097 接受或拒绝交易

- **最新验收状态（2026-12-29 暂停）**：实际窄范围已验；整项其余场景未当然闭环。

- **优先级／状态**：P1；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **触发与前置**：C11交易回复

- **功能效果与规则**：被邀请者按原邀请身份接受后建立双方交易窗口，拒绝或过期则取消。

- **持久、异常与验收重点**：票据、角色或peer变化后不能接受旧邀请；双方只能处于一个交易。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[GameServer.PlayerTrade.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.PlayerTrade.cs)

#### F-098 加入交易金币

- **最新验收状态（2026-12-29 暂停）**：实际窄范围已验；整项其余场景未当然闭环。

- **优先级／状态**：P1；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **触发与前置**：C19交易栏金币

- **功能效果与规则**：校验可用钱包和报价范围，在交易窗口显示本方报价并向对方发布变化。

- **持久、异常与验收重点**：报价是本次交易运行态，未最终确认前不把钱转给对方；超余额或非法负数拒绝。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[GameServer.PlayerTrade.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.PlayerTrade.cs)

#### F-099 加入交易物品

- **最新验收状态（2026-12-29 暂停）**：实际窄范围已验；整项其余场景未当然闭环。

- **优先级／状态**：P1；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **触发与前置**：C19背包到交易栏

- **功能效果与规则**：验证可交易实例、锁定、数量和空报价槽，更新双方看到的报价物品及原属性。

- **持久、异常与验收重点**：保留原实例和期限，不接受客户端虚构物品或重复引用同一库存数量。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[GameServer.PlayerTrade.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.PlayerTrade.cs)

#### F-100 撤回或减少交易报价

- **最新验收状态（2026-12-29 暂停）**：实际窄范围已验；整项其余场景未当然闭环。

- **优先级／状态**：P1；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **触发与前置**：C19交易栏到背包

- **功能效果与规则**：按实际报价撤回物品或金币，双方窗口同步，不能撤回并不存在或超数量内容。

- **持久、异常与验收重点**：锁定和确认后的修改限制按原状态机，异常不改变真实库存。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[GameServer.PlayerTrade.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.PlayerTrade.cs)

#### F-101 锁定交易

- **最新验收状态（2026-12-29 暂停）**：实际窄范围已验；整项其余场景未当然闭环。

- **优先级／状态**：P1；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **触发与前置**：C24 state5

- **功能效果与规则**：锁定本方报价并通知对方；双方都锁定后才进入原最终确认阶段。

- **持久、异常与验收重点**：重复锁定不重复确认，未满足双锁不能执行真实资产交换。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[GameServer.PlayerTrade.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.PlayerTrade.cs)

#### F-102 最终确认交易

- **最新验收状态（2026-12-29 暂停）**：实际窄范围已验；整项其余场景未当然闭环。

- **优先级／状态**：P1；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **触发与前置**：C24 state1

- **功能效果与规则**：双方确认后按源一次性提交真实金币和物品交换，返回各自收到物品的目标槽位并刷新背包。

- **持久、异常与验收重点**：两角色、费用、容量和原串版本同时校验；并发或重复确认只成交一次。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[GameServer.PlayerTrade.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.PlayerTrade.cs)

#### F-103 取消与异常退出交易

- **最新验收状态（2026-12-29 暂停）**：实际窄范围已验；整项其余场景未当然闭环。

- **优先级／状态**：P1；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **触发与前置**：C24其他状态/换角/入场/断线

- **功能效果与规则**：取消当前交易和邀请，恢复窗口，不向任一方发出未完成成交的资产。

- **持久、异常与验收重点**：源列出的会影响交易的命令必须先清理交易；迟到取消不影响后续新交易。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[GameServer.PlayerTrade.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.PlayerTrade.cs)

### 5.8 自由决斗

#### F-104 决斗房间列表与创建

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P2；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **触发与前置**：C50及原房间方式

- **功能效果与规则**：按原决斗频道和模式显示可用房间或创建房间，保存房主、座位和规则。

- **持久、异常与验收重点**：非决斗大厅、错误网络条件及冲突运行按源拒绝。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[GameServer.FreeDuel.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.FreeDuel.cs)

#### F-105 加入决斗房间

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P2；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **触发与前置**：C51

- **功能效果与规则**：校验房间仍可加入及空位，加入后同步全体座位、房主和网络端点。

- **持久、异常与验收重点**：并发抢位、房间关闭和重复加入不生成重复成员。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[GameServer.FreeDuel.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.FreeDuel.cs)

#### F-106 离开决斗房间

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P2；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **触发与前置**：原52及注销分支

- **功能效果与规则**：移除当前成员并处理房主转移或房间结束，向剩余成员更新状态。

- **持久、异常与验收重点**：断线与换角清理同一成员一次，不移除新会话。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[GameServer.FreeDuel.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.FreeDuel.cs)

#### F-107 决斗准备与开始

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P2；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **触发与前置**：C53及50—59状态操作

- **功能效果与规则**：实现源支持的准备、开始和状态迁移，网络未就绪或房主条件不满足时返回原错误。

- **持久、异常与验收重点**：每个座位和阶段使用当前服务端权威，不接受其他房间的开始报告。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[GameServer.FreeDuel.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.FreeDuel.cs)

#### F-108 训练模式与专属限制

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P2；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **触发与前置**：原practice创建/退出分支

- **功能效果与规则**：训练房按原允许模式创建，进入后禁止源列出的其他副本或房间操作，退出后恢复大厅。

- **持久、异常与验收重点**：C1279等原静默分支保留，不能把训练状态混入正式决斗奖励。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[GameServer.FreeDuel.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.FreeDuel.cs)

### 5.9 道具与背包

#### F-109 普通堆叠物品移动与合并

- **最新验收状态（2026-12-29 暂停）**：实际窄范围已验；整项其余场景未当然闭环。

- **优先级／状态**：P0；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **触发与前置**：C19普通栏位

- **功能效果与规则**：按原堆叠上限、数量、锁定、有效期和属性移动或合并，保留每条实例信息。

- **持久、异常与验收重点**：不足、越界、目标不适配或同时改动时保持原拒绝及总量守恒。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[GameServer.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs)

#### F-110 装备穿脱与交换

- **最新验收状态（2026-12-29 暂停）**：实际窄范围已验；整项其余场景未当然闭环。

- **优先级／状态**：P0；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **触发与前置**：C19装备栏位

- **功能效果与规则**：验证职业、等级、部位和装备状态，穿上或脱下后更新穿戴、主背包、武器和角色外观属性。

- **持久、异常与验收重点**：背包满和职业不符不产生单边移除；特殊技能切装和过期装备按源处理。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[GameServer.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs)

#### F-111 账号固定材料临时视图

- **最新验收状态（2026-12-29 暂停）**：实际窄范围已验；整项其余场景未当然闭环。

- **优先级／状态**：P0；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **触发与前置**：库存读写及消费者

- **功能效果与规则**：同账号角色共享原固定材料池；客户端显示12固定槽，但物理角色库存不重复持久化这12行。

- **持久、异常与验收重点**：正余额、零余额、hidden revision变化、不同角色和旧JSON串均验收；不能把过期普通物品提前过滤。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[CharStore.AccountFixedMaterials.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/CharStore.AccountFixedMaterials.cs)

#### F-112 物品期限与周期写回

- **最新验收状态（2026-12-29 暂停）**：实际窄范围已验；整项其余场景未当然闭环。

- **优先级／状态**：P0；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **触发与前置**：移动/消费/移除/换仓

- **功能效果与规则**：对剩余实例保留原期限、周期戳和属性；按Source真实写回点清理或重算关联条目。

- **持久、异常与验收重点**：不要用通用规范化提前重写无关角色、过期物品或原始JSON；不同owner隔离。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[CharStore.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/CharStore.cs)

#### F-113 装备与物品锁定

- **fd72调用点增量（2026-12-30，#391/#392）**：唯一有序reader、C1787发布、真实TownSwitch后及Myth/三箱主N13后的原恢复已交付，保留main拒绝与仓库数量重同步的不同规则。Source17/NativeSQL17（86帧与故障前缀）、真实TCP13/80帧及独立完整选角249帧均有证据。四种编辑操作已由#399在已知类别范围交付：原HTTP/C4117帧/3保存、卸装2、编辑15例（10保存/3拒绝/2无操作、23帧）、已锁C19移动零保存拒绝、重选恢复4锁，Source/NativeSQL/TCP与Replay4/故障4全部本地及[Actions52582760047](https://github.com/panliming666/dof100-rust/actions/runs/52582760047)通过。未知类别、其它消费者及C20等调用点继续单独验收，本条未升级为整卡通过。

- **后续调用点（#402/#403）**：普通主背包C19成功N13后两类旧锁恢复、C22出售后原锁恢复已有真实SQL/TCP，C22另有实际发送故障前缀；其它消费者仍待验收，类别不变更。

- **最新验收状态（2026-12-30）**：实际窄范围已验；四编辑及上述恢复链有真实入口证据，整项其余消费者和类别继续开放。

- **优先级／状态**：P0；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **触发与前置**：原物品锁定操作

- **功能效果与规则**：按源保存锁定状态和可解除条件，锁定项在出售、交易、分解和材料消费中受到对应限制。

- **持久、异常与验收重点**：解除失败或重登不能丢失锁定；所有消费者读取同一权威锁状态。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[GameServer.NativeOptions.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.NativeOptions.cs)

#### F-114 普通恢复药品

- **最新验收状态（2026-12-29 暂停）**：实际窄范围已验；整项其余场景未当然闭环。

- **优先级／状态**：P0；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **触发与前置**：C44恢复类物品

- **功能效果与规则**：按原生命/魔法、冷却及城镇副本限制恢复，消费正确槽位实例，反馈数值和冷却。

- **持久、异常与验收重点**：满状态、冷却中、死亡、物品不存在或锁定按源处理，不能重复消费同一实例。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[GameServer.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs)

#### F-115 持续增益与药剂

- **最新验收状态（2026-12-30）**：实际窄范围已验；#493 本人已持原配方2600074实际制作2600020两件，真实 C44 使用一件、冷却354（1200000ms）和称号6579进度1持久化，保存失败回滚、重复与重选拒绝真实原版/原生专项 [52675003121](https://github.com/panliming666/dof100-rust/actions/runs/52675003121)/job163015081979 全绿。未发称号、未涵盖其他药剂和增益效果，整项未闭环。

- **优先级／状态**：P0；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **触发与前置**：C44原增益物品

- **功能效果与规则**：保存或记录正确期限、剩余次数和增益效果，使后续击杀或结算按原加成计算。

- **持久、异常与验收重点**：时间精度、跨图保留、叠加及互斥规则一致，到期后不会继续提供奖励加成。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[GameServer.JoannPotions.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.JoannPotions.cs)

#### F-116 契约和服务开通续期

- **fd72四契约增量（2026-12-30，#394）**：C44使用31/44/2660409/10000388，消费一份、按max(now,旧期限)+259200秒续期，原角色与期限保存后惰性发布ACK/CraftChanges/PremiumContracts，旧raw/hidden和切装语义保留。Source64/24保存与Source同连接32/16保存、NativeSQL64/TCP32、正固定池、重复及后置故障前缀均通过；最终[Actions52570538634](https://github.com/panliming666/dof100-rust/actions/runs/52570538634)通过后合入。其它契约/服务变体仍按原范围分别验收，旧c1 C64不自动重标fd72。

- **最新验收状态（2026-12-29）**：实际窄范围已验；#369 已合入，固定 c1 源的四种金币契约 C64（105770/105771/105772/103061）Source33、parser19、SQL33/并发1、保存后prefix3、真实TCP9/61帧通过。Actions52524877925/job162503306556 同最终 head 全过。此条旧c1证据仅覆盖该商品族；fd72四种C44见上方增量，其它变体继续分别验收。

- **优先级／状态**：P0；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **触发与前置**：C44/购物篮服务商品

- **功能效果与规则**：按原服务类型设置或延长契约期限，立即与重登后的对应功能使用同一有效期。

- **持久、异常与验收重点**：不同契约分别保存，已过期与未来期限的延长起点按源公式，不用统一now覆盖。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[GameServer.Gifts.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.Gifts.cs)

#### F-117 选择型礼包

- **最新验收状态（2026-12-30 #440）**：三种普通父盒10304847/10304848/10155152、六个原选项已取得实际窄范围证据。主控原规划45（30成功）、SQL34/53帧、真实TCP31/50帧及独立旧raw/同值隐藏版本/旁角色外变SQL3/4帧、TCP3/121帧通过；本地验收后已合dev，两套Actions仍作补充核查。

- **优先级／状态**：P0；上述普通父盒保留批量规划、满包整单、堆叠、原保存边界及当前ID缓存采用；嵌套子盒、宠物/成长/活动等其它选择家族继续逐项验收。本条不宣称整个选择目录完成。

- **本批参考与范围**：固定C# fd72e69992bcdf9cf46257469944832420df8a28；[普通选择礼包](ORDINARY_SELECTION_GIFT_20261230.md)、[旧凭据补充](ORDINARY_SELECTION_GIFT_AUTHORITY_20261230.md)。以下原68参考保留历史pin。

- **触发与前置**：C160/C510对应礼包

- **功能效果与规则**：按职业、等级和选项选择原允许的产物，确认后消费礼盒并获得对应实例或材料。

- **持久、异常与验收重点**：不合法选项、满包和重复使用不损失礼盒或发放任意物品，默认选择行为与源一致。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[GameServer.Gifts.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.Gifts.cs)

#### F-118 随机与批量礼包

- **最新验收状态（2026-12-30 #443）**：8111单池普通随机礼包已取得实际窄范围。主控原计划8、SQL29/49帧、真实TCP26/46帧；独立原见证后续不同奖无位时整单回滚，SQL3/7帧、TCP3/7帧通过。两套最终Actions通过，其新随机输入主流程帧数48/45；每次都与本次原Source精确比较，不跨随机运行要求相同结果。

- **优先级／状态**：P0；8111保留原两项权重、1–100批量临时规划后一次提交、容量/锁/实例和ACK/N14；其它池、多池、活动、宠物、装备及本家族外部旧凭据继续开放。[主流程](RANDOM_GIFT_8111_20261230.md)、[后续满包](RANDOM_GIFT_LATE_BAG_20261230.md)固定fd72；原68参考保留历史pin。

- **触发与前置**：C160/C510随机目录

- **功能效果与规则**：从原礼包池按原数量和随机规则生成奖励，批量使用遵守原停止与容量条件。

- **持久、异常与验收重点**：只使用原目录和概率；每个已成功步骤和后续失败的保留结果按源，不伪整批原子化。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[GiftCatalog.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GiftCatalog.cs)

#### F-119 爱丽丝香水特殊使用

- **最新验收状态（2026-12-29 暂停）**：实际窄范围已验；整项其余场景未当然闭环。 #251 普通香水当前合法已持有使用的窄范围实际通过。

- **优先级／状态**：P0；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **触发与前置**：C44物品10162711

- **功能效果与规则**：只在有效Dungeon、未死亡未结算且真实槽位存在时接受，1500ms冷却，ACK后重发原数量的14。

- **持久、异常与验收重点**：道具无限使用不扣数量；使用请求本身不完成遭遇或任务3213，需真实后续场景事实。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[GameServer.AlicePerfume.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.AlicePerfume.cs)

#### F-120 装备槽完成券两种入口

- **最新验收状态（2026-12-30 #442）**：17种Stage0装备槽券C44/C507 action130已取得实际窄范围。主控SQL34/340帧、TCP34/340帧与34重复/33重选，启用战令SQL2/TCP2/25帧，SQL35边界/10发布故障、旧raw/同值hidden TCP4/22帧，以及passSQL34/真实回滚1通过。448已隔离Source活动文件，完整九gate Linux52653507874通过；旧失败保留历史，原生产门禁不变。

- **优先级／状态**：P0；保留旧44与fresh507权威差异、冷却、原任务/槽位、type13同事务及507独立HUD。主控正常TCP为等级100，其余等级/技能/社交组合、所有战令事实及觉醒119/122另行验收。[精确范围](GROWTH_EQUIP_TICKET_FD72_HANDOFF_20261230.md)为fd72，以下原68参考不改pin。

- **触发与前置**：C44及C507 action130

- **功能效果与规则**：两入口调用相同完成券目录，按等级、未开启槽位、未完成末任务及1000ms间隔提交原任务和槽位，刷新14及完成券投影。

- **持久、异常与验收重点**：不能把觉醒券当普通消耗品，原觉醒action119/122独立；两种入口ACK实例字段不同且共享同一领取结果。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[GameServer.GrowthTickets.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.GrowthTickets.cs)

#### F-121 暗黑维度改造装备礼盒

- **最新验收状态（2026-12-30）**：实际窄范围已验。#434固定fd72的35盒C160链主控独立70次保存/70次真实网络及最终Actions通过；五产品各七档、旧同产品/改造记录、唯一新增槽、raw/hidden和失败前缀均核对。[精确范围](DARK_REMODEL_C160_FD72_20261230.md)；不外推C510真实网络或所有上下文。

- **优先级／状态**：P0；已有C160有限原生宿主交付证据，其余入口与组合继续按原源逐项核对。

- **触发与前置**：原490017043—490017077礼盒

- **功能效果与规则**：按每产品7档模板生成唯一正确装备，并同时写入对应改造等级，显示与真实CraftState一致。

- **持久、异常与验收重点**：不能只发同ID白板装备；产物槽必须真实新增且唯一，模板对应错误时保留原失败。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[GameServer.Santorini.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.Santorini.cs)

### 5.10 仓库

#### F-122 个人仓库存入

- **最新验收状态（2026-12-29 暂停）**：实际窄范围已验；整项其余场景未当然闭环。

- **优先级／状态**：P0；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **触发与前置**：C19个人仓库目标栏

- **功能效果与规则**：按真实个人容量和解锁档位从背包存入堆叠品或实例，客户端仓库和背包同时更新。

- **持久、异常与验收重点**：锁定、已满、任务物品、到期和属性限制同源，失败不丢失物品。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[GameServer.PersonalCargo.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.PersonalCargo.cs)

#### F-123 个人仓库取出

- **最新验收状态（2026-12-29 暂停）**：实际窄范围已验；整项其余场景未当然闭环。

- **优先级／状态**：P0；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **触发与前置**：C19个人仓库源栏

- **功能效果与规则**：从当前角色个人仓库取到合法背包槽，保留实例及元数据，原数量正确减少。

- **持久、异常与验收重点**：满包、数量不足、旧请求及并发取出不重复到账。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[GameServer.PersonalCargo.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.PersonalCargo.cs)

#### F-124 个人仓库整理与扩容

- **最新验收状态（2026-12-29 暂停）**：实际窄范围已验；整项其余场景未当然闭环。

- **优先级／状态**：P0；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **触发与前置**：原仓库操作或服务购买

- **功能效果与规则**：按原档位、容量上限、价格和整理规则更新本角色仓库，重登显示新容量与原物品。

- **持久、异常与验收重点**：不影响其他角色个人仓库；到期容量与超容量旧物品处理按源。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[GameServer.PersonalCargo.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.PersonalCargo.cs)

#### F-125 账号仓库存入与取出

- **最新验收状态（2026-12-29 暂停）**：实际窄范围已验；整项其余场景未当然闭环。

- **优先级／状态**：P0；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **触发与前置**：C19账号仓库栏位

- **功能效果与规则**：同账号双角色使用同一共享物品和金币账本，存取后所有相关角色获得原可见更新。

- **持久、异常与验收重点**：身份、共享容量、金币上限和并发版本校验；只读显示组件不等于存取路由完成。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[CharStore.AccountCargo.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/CharStore.AccountCargo.cs)

#### F-126 账号仓库金币操作

- **最新验收状态（2026-12-29 暂停）**：实际窄范围已验；整项其余场景未当然闭环。

- **优先级／状态**：P0；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **触发与前置**：账号仓库钱包子操作

- **功能效果与规则**：按原钱包与共享金币范围存入或取出，两个余额守恒，窗口显示当前值。

- **持久、异常与验收重点**：负数、溢出、余额不足、跨账号及并发重复不造成货币复制。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[CharStore.AccountCargo.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/CharStore.AccountCargo.cs)

#### F-127 拒绝存入后的数量重同步

- **最新验收状态（2026-12-29 暂停）**：实际窄范围已验；整项其余场景未当然闭环。

- **优先级／状态**：P0；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **触发与前置**：原CargoCountResync

- **功能效果与规则**：识别原存仓失败中的数量不匹配条件，按源补发真实当前数量，使客户端消除错误数量缓存。

- **持久、异常与验收重点**：普通拒绝不能一律重发全包或写入存档；同步本身不得消费或复制物品。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[GameServer.CargoCountResync.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.CargoCountResync.cs)

### 5.11 邮件

#### F-128 邮件列表与外溢数

- **最新验收状态（2026-12-29 暂停）**：实际窄范围已验；整项其余场景未当然闭环。

- **优先级／状态**：P0；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **触发与前置**：C96

- **功能效果与规则**：先发送原ACK中的外溢数，再发送列表和未读提示；旧投递凭据、过期邮件清理及可见上限处理一致。

- **持久、异常与验收重点**：不得为腾位置截掉仍有效邮件；列表属于当前收件人。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[AuctionHouse.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/AuctionHouse.cs)

#### F-129 单项与批量领取

- **最新验收状态（2026-12-29 暂停）**：实际窄范围已验；整项其余场景未当然闭环。

- **优先级／状态**：P0；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **触发与前置**：C95 count和claimIds

- **功能效果与规则**：支持1—100项合法领取请求，返回真实成功项的mailId/claimId，再发新列表与未读状态。

- **持久、异常与验收重点**：重复claimId、部分不可领取、满包、已领取和过期项分别按源处理，不能全部伪报成功。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[AuctionHouse.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/AuctionHouse.cs)

#### F-130 领取金币与Cera

- **最新验收状态（2026-12-29 暂停）**：实际窄范围已验；整项其余场景未当然闭环。

- **优先级／状态**：P0；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **触发与前置**：C95对应资产

- **功能效果与规则**：按邮件原币种增加当前角色或账号资产，并保存该部分已领取状态。

- **持久、异常与验收重点**：余额上限或存储失败不丢失待领取资产，重复领取不能再次增加。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[AuctionHouse.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/AuctionHouse.cs)

#### F-131 领取堆叠与实例附件

- **最新验收状态（2026-12-29 暂停）**：实际窄范围已验；整项其余场景未当然闭环。

- **优先级／状态**：P0；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **触发与前置**：C95物品部分

- **功能效果与规则**：按原堆叠、实例属性、期限和目标容量放入背包，保存已领取标记并反馈实际槽位。

- **持久、异常与验收重点**：满背包可重试，不把复杂附件降级为裸物品ID；跨角色不领取其他收件人附件。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[AuctionHouse.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/AuctionHouse.cs)

#### F-132 标记已读与状态编辑

- **最新验收状态（2026-12-29 暂停）**：实际窄范围已验；整项其余场景未当然闭环。

- **优先级／状态**：P0；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **触发与前置**：C134 state2/3

- **功能效果与规则**：按源定义更改邮件状态并返回真实成功记录，列表与未读数随之更新。

- **持久、异常与验收重点**：请求数量、邮件ID、体长和状态校验；不通过状态编辑授予资产。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[AuctionHouse.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/AuctionHouse.cs)

#### F-133 删除邮件

- **最新验收状态（2026-12-29 暂停）**：实际窄范围已验；整项其余场景未当然闭环。

- **优先级／状态**：P0；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **触发与前置**：C134 state0

- **功能效果与规则**：仅删除源允许删除的邮件；含未领取附件或金币的信不被删除。

- **持久、异常与验收重点**：删除后列表更新，重复删除不影响其他信，全部状态与文档修订正确。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[AuctionHouse.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/AuctionHouse.cs)

#### F-134 系统投递与待发队列恢复

- **最新验收状态（2026-12-29 暂停）**：实际窄范围已验；整项其余场景未当然闭环。

- **优先级／状态**：P0；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **触发与前置**：升级/结算/活动/补偿

- **功能效果与规则**：按来源生成标题、正文、附件、时间和投递凭据，容量或文档失败时保留原待发恢复状态。

- **持久、异常与验收重点**：来源凭据按源隔离，重启或重登不重复寄信；玩家资产和队列清理次序一致。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[GameServer.AradMail.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.AradMail.cs)

### 5.12 宠物

#### F-135 宠物穿戴与解除

- **最新验收状态（2026-12-29 暂停）**：实际窄范围已验；整项其余场景未当然闭环。

- **优先级／状态**：P1；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **触发与前置**：C19宠物栏位

- **功能效果与规则**：按角色拥有实例和栏位限制穿脱宠物，角色显示、宠物页及属性同步。

- **持久、异常与验收重点**：保留宠物实例、名字、成长和装备；满包、旧实例和跨角色拒绝。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[GameServer.PetItems.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.PetItems.cs)

#### F-136 宠物战斗成长

- **最新验收状态（2026-12-29 暂停）**：实际窄范围已验；整项其余场景未当然闭环。

- **优先级／状态**：P1；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **触发与前置**：副本入场及原结算成长点

- **功能效果与规则**：记录本次参战宠物实例和已支付宠物疲劳，结算时按PetProgress.Grow增加原经验和等级，发布对应成长数据。

- **持久、异常与验收重点**：源各玩法是否调用成长必须一致；未参战、重复结算和宠物已变化不增加错误实例经验。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[PetProgress.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/PetProgress.cs)

#### F-137 宠物食物使用

- **最新验收状态（2026-12-29 暂停）**：实际窄范围已验；整项其余场景未当然闭环。

- **优先级／状态**：P1；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **触发与前置**：C44宠物食物24

- **功能效果与规则**：在源允许的Town或Dungeon中消费宠物食物并恢复原宠物状态，发出正确物品和宠物增量。

- **持久、异常与验收重点**：宠物栏与主背包来源分别验证，物品不存在、场景不符和重复实例不被消费。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[GameServer.PetItems.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.PetItems.cs)

#### F-138 宠物蛋孵化

- **最新验收状态（2026-12-29 暂停）**：实际窄范围已验；整项其余场景未当然闭环。

- **优先级／状态**：P1；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **触发与前置**：源宠物蛋使用

- **功能效果与规则**：校验蛋及孵化条件，生成对应宠物实例和原初始资料，移除蛋并回传结果。

- **持久、异常与验收重点**：无空间或保存失败不丢蛋；重复使用不能孵出多个宠物。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[GameServer.PetItems.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.PetItems.cs)

#### F-139 宠物进化与变更

- **最新验收状态（2026-12-29 暂停）**：实际窄范围已验；整项其余场景未当然闭环。 #299 及后续普通宠物自动进化窄范围实际通过；不含所有任务进化。

- **优先级／状态**：P1；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **触发与前置**：PetProgress.Evolves对应任务奖励

- **功能效果与规则**：完成源指定的宠物进化任务时，按原PetProgress目录更新目标宠物并保留允许继承的属性。

- **持久、异常与验收重点**：任务条件、目标宠物、重复交付及保存失败按源；不新增源没有的通用进化按钮。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[GameServer.QuestRewards.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.QuestRewards.cs)

#### F-140 宠物装备和宝珠

- **最新验收状态（2026-12-29 暂停）**：实际窄范围已验；整项其余场景未当然闭环。

- **优先级／状态**：P1；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **触发与前置**：C19/C272

- **功能效果与规则**：支持宠物装备装卸、宝珠适配和属性显示，使用原部位与品类目录。

- **持久、异常与验收重点**：目标实例、宝珠种类、属性数量及消费校验，错误请求不改变其他装备。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[GameServer.PetItems.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.PetItems.cs)

### 5.13 时装与外观

#### F-141 时装穿戴和预览

- **c1增量交付（#378）**：四件共享光环401590160..163允许全16职业。384资格、352实际C19请求、160次core及20次独立hero保存、完整SQL/TCP通过。后置失败专项及其他时装变体独立验收。

- **最新验收状态（2026-12-29 暂停）**：实际窄范围已验；整项其余场景未当然闭环。

- **优先级／状态**：P1；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **触发与前置**：C19及原外观选择

- **功能效果与规则**：按职业、部位、期限、模型和皮肤规则穿戴时装，自己与同屏玩家均显示正确外观。

- **持久、异常与验收重点**：到期、染色、隐藏槽和封印数据保留；重登与换角不串用模型。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[GameServer.NativeAvatarForms.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.NativeAvatarForms.cs)

#### F-142 购买时装与套装

- **最新验收状态（2026-12-30 #461）**：实际窄范围已验；仅固定普通单件永久装扮的独立 SQL 服务、扣款与回滚，未证明其它商品、真实 TCP 和完整功能。

- **优先级／状态**：P1；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **触发与前置**：C64对应商品

- **功能效果与规则**：按原职业性别、部位、颜色、期限和价格生成时装实例，购物篮结果与背包、Cera余额一致。

- **持久、异常与验收重点**：不接受客户端伪价；库存容量、可选属性和批量购买上限按源。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[GameServer.CashCart.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.CashCart.cs)

#### F-143 时装属性选择与改换

- **最新验收状态（2026-12-29 暂停）**：实际窄范围已验；整项其余场景未当然闭环。

- **优先级／状态**：P1；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **触发与前置**：C451

- **功能效果与规则**：不同部位按原属性目录选择，修改后客户端实际显示及后续进城读取一致。

- **持久、异常与验收重点**：不把属性编号或等级越界直接保存；费用和变更保存按源。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[GameServer.NativeAvatarForms.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.NativeAvatarForms.cs)

#### F-144 时装合成随机产物

- **fd72新增子行为交付（2026-12-30，#392）**：C1787神器装扮三模式在当前普通频道城镇入口已接入，保留原资格、材料消费、账号能量和角色一次原子保存、保存后采用以及ACK/能量/主背包/旧锁/时装/文字的惰性发布前缀。原Source121与Dispatch40、Native计划121/SQL121（98次保存、490个逐包发送故障）、TCP四族40步/28个完整命令批次、正池旧锁发布7、共享reader30及染色键39均有实际证据；最终head `926ef413173dda3955704e745c5116265cca9ac7` 的[Actions52560924317](https://github.com/panliming666/dof100-rust/actions/runs/52560924317)全部通过。两种概率模式不声称隐藏随机位序列相同；保底TCP范围不替代旧C99或全部特殊频道行为，也不增加613叶计数。详见[整合审查](UNIQUE_AVATAR_INTEGRATION_REVIEW.md)。

- **最新验收状态（2026-12-29 暂停）**：实际窄范围已验；整项其余场景未当然闭环。 #254 生产组件及后续普通既有双时装合成真实窄范围，非所有类别。

- **优先级／状态**：P1；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **触发与前置**：C99

- **功能效果与规则**：按原合成配方、时装等级和可选项计算产出，并正确消耗输入。

- **持久、异常与验收重点**：随机、失败产物及材料保留策略由源定义，不能只发送成功动画而不保存。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[GameServer.AvatarCraft.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.AvatarCraft.cs)

#### F-145 时装染色与持久显示

- **最新验收状态（2026-12-29 暂停）**：实际窄范围已验；整项其余场景未当然闭环。

- **优先级／状态**：P1；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **触发与前置**：C490

- **功能效果与规则**：使用原颜色和染色道具写入正确实例，当前角色、他人视图和重新选角显示一致。

- **持久、异常与验收重点**：锁定、不可染部位、无染料及错误实例拒绝，染色不移除其他时装属性。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[CharStore.AvatarDye.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/CharStore.AvatarDye.cs)

#### F-146 皮肤收藏和选择

- **最新验收状态（2026-12-29 暂停）**：实际窄范围已验；整项其余场景未当然闭环。

- **优先级／状态**：P1；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **触发与前置**：C1565及皮肤道具

- **功能效果与规则**：分别支持获得皮肤、读取已有皮肤及选用皮肤，保存当前选择。

- **持久、异常与验收重点**：未拥有皮肤不能直接选择，重复解锁和到期处理使用原规则。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[GameServer.SkinStorage.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.SkinStorage.cs)

#### F-147 表情获取与使用

- **最新验收状态（2026-12-29 暂停）**：实际窄范围已验；整项其余场景未当然闭环。

- **优先级／状态**：P1；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **触发与前置**：C1551/C507

- **功能效果与规则**：解锁并存储源支持表情，使用时只向原可见范围播放对应表情。

- **持久、异常与验收重点**：解锁消耗、使用间隔和资格、重复解锁处理按源，不能只实现空表情列表。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[GameServer.InstantEmotes.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.InstantEmotes.cs)

### 5.14 技能与职业

#### F-148 学习单个技能

- **最新验收状态（2026-12-29 暂停）**：卡级专项已有证据；最终全量回归待做。

- **优先级／状态**：P0；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **触发与前置**：C29

- **功能效果与规则**：按当前职业、等级、技能前置及SP/TP等原资源学习或升级目标技能，刷新等级和剩余点数。

- **持久、异常与验收重点**：技能ID与上限取全量原目录；不使用客户端提交点数作为可用点数。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[GameServer.SkillTraining.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.SkillTraining.cs)

#### F-149 技能点重置及返还

- **最新验收状态（2026-12-29 暂停）**：卡级专项已有证据；最终全量回归待做。

- **优先级／状态**：P0；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **触发与前置**：C483

- **功能效果与规则**：分别按原技能点和重置类型返还可返部分，保留不可移除的初始、觉醒或职业授予技能。

- **持久、异常与验收重点**：费用、免费重置资格和点数上限一致，失败不得只扣费不重置。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[GameServer.SkillCommands.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.SkillCommands.cs)

#### F-150 技能槽与快捷栏保存

- **c1增量交付（#371/#374/#376/#377）**：有符号旧键、原raw CAS、当前ID名册缓存、非正旧键null分别通过Source/SQL/TCP。Name-only变化按原缓存头写回，旁角色直接C4仍读当前物理行；正技能null严格guard保留。整项最终回归待执行。

- **新版 c1 补充要求（2026-12-29）**：C778 必须是 14 个槽位的精确 28 字节完整排列，只排列角色现有技能，保留技能等级、SP、非快捷栏记录及源支持的旧重复槽数据；拒绝引入或丢失技能。变化时按原 CAS 保存，不变零写；有效城镇上下文按原结果 ACK778 后发送 N19。成功保存只采用当前角色缓存，同户其他角色保留旧凭据；同连接排序后 C483 和退出重选仍保持原状态。新增排序专项与原 C28/C331 验收范围分别记录，不自动扩大整卡完成结论。

- **最新验收状态（2026-12-29 暂停）**：卡级专项已有证据；最终全量回归待做。

- **优先级／状态**：P0；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **触发与前置**：C28/C331原子操作

- **功能效果与规则**：保存原技能槽、快捷栏和技能配置，重新登录后读回同一布局。

- **持久、异常与验收重点**：槽位数、重复和未知技能、非法职业及长度按源，不截断成默认空栏。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[GameServer.SkillCommands.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.SkillCommands.cs)

#### F-151 技能切装方案创建与选择

- **最新验收状态（2026-12-29 暂停）**：实际窄范围已验；整项其余场景未当然闭环。

- **优先级／状态**：P0；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **触发与前置**：C1421

- **功能效果与规则**：按源保存与选择技能切装方案及其绑定实例，切换后战斗和角色页使用对应方案。

- **持久、异常与验收重点**：方案编号、实例归属、未装备及物品移除时的修复规则一致。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[GameServer.SkillSwitch.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.SkillSwitch.cs)

#### F-152 职业转换与原技能修复

- **最新验收状态（2026-12-29 暂停）**：实际窄范围已验；整项其余场景未当然闭环。

- **优先级／状态**：P0；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **触发与前置**：C777/C1880/C494

- **功能效果与规则**：转换职业后按原授予、保留和删除规则修复技能树，更新职业相关外观、装备限制和任务条件。

- **持久、异常与验收重点**：全职业分支覆盖，消耗职业书及资格与存档一致；不能只改job字段。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[GameServer.CareerChange.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.CareerChange.cs)

#### F-153 觉醒剧情与技能授予

- **最新验收状态（2026-12-29 暂停）**：仅独立组件或静态证据；真实入口/整项验收未闭环。 #340 普通技能显示静态响应对齐；非觉醒授予整项。

- **优先级／状态**：P0；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **触发与前置**：原觉醒任务链

- **功能效果与规则**：按原前置任务、等级、NPC和场景步骤完成觉醒，授予对应技能和进度，不跳过故事保存。

- **持久、异常与验收重点**：已完成、重复回报及任务放弃后的恢复行为保持，重登不丢觉醒状态。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[GameServer.AwakeningDialogue.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.AwakeningDialogue.cs)

#### F-154 转职体验入口

- **最新验收状态（2026-12-29 暂停）**：实际窄范围已验；整项其余场景未当然闭环。

- **优先级／状态**：P0；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **触发与前置**：C15/16目标7142

- **功能效果与规则**：当前Town无队伍和特殊运行时打开体验选择页或进入7142/76032；C16没有职业分支字节，客户端本地保存预览分支。

- **持久、异常与验收重点**：成功发送原47字节空选择页及体验入场包；拒绝错误难度、错误状态与队伍，不能真实转职。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[GameServer.CareerPreview.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.CareerPreview.cs)

#### F-155 转职体验加载与本地练习

- **最新验收状态（2026-12-29 暂停）**：实际窄范围已验；整项其余场景未当然闭环。

- **优先级／状态**：P0；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **触发与前置**：体验图C37/191/38/39/41/46/682

- **功能效果与规则**：加载后仅发布原体验开始数据，不重放城镇技能树覆盖客户端临时技能；状态191发布170，其余列出的练习事件不记奖励或击杀。

- **持久、异常与验收重点**：不消费无色、不发装备或通关经验；体验中持久装备改动、道具和训练命令按源拒绝。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[GameServer.CareerPreview.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.CareerPreview.cs)

#### F-156 退出转职体验

- **最新验收状态（2026-12-29 暂停）**：实际窄范围已验；整项其余场景未当然闭环。

- **优先级／状态**：P0；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **触发与前置**：体验图C42

- **功能效果与规则**：恢复进入前城镇、坐标和方向，发23/24、退出ACK及原角色与切装库存，恢复原技能显示。

- **持久、异常与验收重点**：体验临时状态不能污染真实职业、技能、任务、疲劳及奖励；断线重登验证真实存档不变。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[GameServer.CareerPreview.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.CareerPreview.cs)

### 5.15 任务与剧情

#### F-157 全任务目录与可接判断

- **最新验收状态（2026-12-29 暂停）**：实际窄范围已验；整项其余场景未当然闭环。

- **优先级／状态**：P0；已有部分 dev 基础或组件证据；本条完整范围仍待逐项闭环。

- **触发与前置**：N21及任务操作

- **功能效果与规则**：使用完整源任务定义、前置、职业、等级、事件条件和隐藏条件计算可接任务，不凭测试样本写少量任务。

- **持久、异常与验收重点**：完整目录中的每条定义可加载和查询；未知任务ID返回原结果，不污染完成列表。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[QuestCatalog.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/QuestCatalog.cs)

#### F-158 任务物品掉落与搜集进度

- **最新验收状态（2026-12-29 暂停）**：实际窄范围已验；整项其余场景未当然闭环。

- **优先级／状态**：P0；已有部分 dev 基础或组件证据；本条完整范围仍待逐项闭环。

- **触发与前置**：C39/C43及资产变化

- **功能效果与规则**：按原任务条件在合法怪物或拾取行为中生成搜集物品，并在库存变更后同步搜集进度。

- **持久、异常与验收重点**：任务物品不能凭客户端计数自增；丢弃、出售、入仓、领取邮件和共享材料改变时按源重新计算。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[GameServer.QuestObjects.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.QuestObjects.cs)

#### F-159 父子步骤与故事接续

- **最新验收状态（2026-12-30 #481）**：在#463原普通3149实际交付后3150接取、重复拒绝和同角色重选基础上，实际原版/Native C16首次入场与首图76171、两演员零敌人、未完成回城rest600、名单及同角色重选通过。[专项52672753109](https://github.com/panliming666/dof100-rust/actions/runs/52672753109)/job163007725457；不开放下游移动、战斗、奖励或结算，仅既有窄范围扩展，不增加叶。

- **优先级／状态**：P0；已有部分 dev 基础或组件证据；本条完整范围仍待逐项闭环。

- **触发与前置**：接受/完成/回报场景

- **功能效果与规则**：按源顺序衔接父任务、子步骤、对白、过场和地图，完成节点只推进一次。

- **持久、异常与验收重点**：中断、重登、放弃与重复场景回报可恢复到正确节点，不重复发奖。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[GameServer.StoryScene.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.StoryScene.cs)

#### F-160 每日任务重置

- **最新验收状态（2026-12-29 暂停）**：实际窄范围已验；整项其余场景未当然闭环。

- **优先级／状态**：P0；已有部分 dev 基础或组件证据；本条完整范围仍待逐项闭环。

- **触发与前置**：服务日变化

- **功能效果与规则**：按原日切点重置对应完成和接取状态，保留非每日任务与未来日期保护。

- **持久、异常与验收重点**：每个任务类别使用其源日切函数；不能统一按UTC零点或清空全部任务。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[CharStore.DailyFatigue.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/CharStore.DailyFatigue.cs)

#### F-161 共享任务同步

- **最新验收状态（2026-12-29 暂停）**：实际窄范围已验；整项其余场景未当然闭环。

- **优先级／状态**：P0；已有部分 dev 基础或组件证据；本条完整范围仍待逐项闭环。

- **触发与前置**：同账号角色变更

- **功能效果与规则**：按原账号共享范围同步完成状态及相关通知，角色私有任务和剧情状态独立。

- **持久、异常与验收重点**：保存、主线保留、密钥版号及不同owner隔离；不对所有角色统一重写JSON。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[GameServer.StoryRequirements.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.StoryRequirements.cs)

#### F-162 剧情追猎奖励与重试

- **最新验收状态（2026-12-29 暂停）**：仅独立组件或静态证据；真实入口/整项验收未闭环。

- **优先级／状态**：P0；已有部分 dev 基础或组件证据；本条完整范围仍待逐项闭环。

- **触发与前置**：源Hunt步骤

- **功能效果与规则**：按追猎事实和阶段奖励目录处理领取、继续和错误保存重试，前段已成功奖励保持。

- **持久、异常与验收重点**：多步骤任务、满包、部分保存失败及重复点击不产生多领奖；每次提交时点与源一致。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[GameServer.StoryCards.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.StoryCards.cs)

#### F-163 NPC任务菜单及交付

- **最新验收状态（2026-12-29 暂停）**：实际窄范围已验；整项其余场景未当然闭环。

- **优先级／状态**：P0；已有部分 dev 基础或组件证据；本条完整范围仍待逐项闭环。

- **触发与前置**：C33及任务NPC

- **功能效果与规则**：按所处区域、NPC、职业和当前任务显示与执行合法任务选项。

- **持久、异常与验收重点**：错误NPC、不可达步骤、材料不足和未接受任务不得提交，源明确反馈保留。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[GameServer.NpcQuests.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.NpcQuests.cs)

#### F-164 剧情3352电梯物件

- **最新验收状态（2026-12-29 暂停）**：仅独立组件或静态证据；真实入口/整项验收未闭环。

- **优先级／状态**：P0；已有部分 dev 基础或组件证据；本条完整范围仍待逐项闭环。

- **触发与前置**：原HandleStoryElevator3352Removal

- **功能效果与规则**：仅按实际剧情路线、加载房间与目标物件推进源电梯步骤和后续场景。

- **持久、异常与验收重点**：普通物件或错误路线不触发，重复删除回报不跳过任务或重复发奖。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[GameServer.StoryElevator3352.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.StoryElevator3352.cs)

#### F-165 美人鱼专用任务交互

- **最新验收状态（2026-12-29 暂停）**：仅独立组件或静态证据；真实入口/整项验收未闭环。

- **优先级／状态**：P0；已有部分 dev 基础或组件证据；本条完整范围仍待逐项闭环。

- **触发与前置**：原HandleMermaidQuest

- **功能效果与规则**：识别该任务链的NPC与剧情交互并推进正确步骤，发送源对白、场景与任务变化。

- **持久、异常与验收重点**：需任务当前条件与角色一致，不能用通用C33成功跳过整条任务链。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[GameServer.MermaidQuest.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.MermaidQuest.cs)

#### F-166 冥灵之塔专用任务

- **最新验收状态（2026-12-29 暂停）**：仅独立组件或静态证据；真实入口/整项验收未闭环。

- **优先级／状态**：P0；已有部分 dev 基础或组件证据；本条完整范围仍待逐项闭环。

- **触发与前置**：原HandleGraveTowerQuest

- **功能效果与规则**：在塔任务对应NPC和步骤处理原进入、对白或交付，刷新任务与塔进度。

- **持久、异常与验收重点**：塔挑战次数与剧情任务完成分别保存，任务不满足时不创建挑战奖励。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[GameServer.GraveTowerQuest.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.GraveTowerQuest.cs)

### 5.16 常驻进度

#### F-167 完成券与成长券应用

- **最新验收状态（2026-12-29 暂停）**：仅独立组件或静态证据；真实入口/整项验收未闭环。

- **优先级／状态**：P2；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **触发与前置**：原票据使用

- **功能效果与规则**：按票据支持的等级、职业、任务和技能规则恢复角色视图和进度，并消费正确实例。

- **持久、异常与验收重点**：只读投影与真实持久化区分；已完成、未来日期、背包容量与重复使用均按源。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[GameServer.CompletionTickets.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.CompletionTickets.cs)

#### F-168 称号任务事实记录

- **最新验收状态（2026-12-29 暂停）**：实际窄范围已验；整项其余场景未当然闭环。

- **优先级／状态**：P2；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **触发与前置**：原事件及回城/在线条件

- **功能效果与规则**：击杀、回城、停留及其他源事实更新相应称号任务；客户端查询不代替事实。

- **持久、异常与验收重点**：进度、完成记录和奖励邮件凭据分别保留，重复事件和断线重登不多算。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[TitleBook.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/TitleBook.cs)

#### F-169 称号与收藏奖励领取

- **最新验收状态（2026-12-30 证据复核）**：已有实际窄范围证据；来自既有已合并专项，不是本批新增业务完成，其他范围仍开放。

- **优先级／状态**：P2；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **触发与前置**：原完成或待发队列

- **功能效果与规则**：按原达成条件交付称号、收藏或图鉴奖励，并同步完成状态和已领取记录。

- **持久、异常与验收重点**：先保存或先寄信的顺序按具体Source；钱包或背包满保留原可重试方式。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[GameServer.StoryBooks.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.StoryBooks.cs)

#### F-170 永恒大陆移动卷轴

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P2；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **触发与前置**：C44物品490019565—490019568

- **功能效果与规则**：按探险等级前往原黄金平原、迷失沙漠、刀刃溪谷、黑风之森的指定区域和坐标，刷新城镇及远征地图。

- **持久、异常与验收重点**：仅远征城镇且不在挑战中；已在目标点或等级不足不扣道具，冷却与原保持。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[GameServer.AeternaSupplies.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.AeternaSupplies.cs)

#### F-171 永恒大陆补给药品

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P2；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **触发与前置**：C44原UsableSupply集合

- **功能效果与规则**：在源允许远征运行使用恢复或投掷类补给，消费实际一份并发布正确道具回执。

- **持久、异常与验收重点**：购买材料是商店成本，消费已有补给不能再扣100守护者金币；使用本身不登记Boss击杀或任务完成。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[GameServer.AeternaSupplies.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.AeternaSupplies.cs)

#### F-172 永恒大陆变身药水

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P2；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **触发与前置**：C44原DisguisePotion

- **功能效果与规则**：校验远征视图、100级和当前场景后消费，登记PendingDisguise，由源后续实际生效确认外观。

- **持久、异常与验收重点**：上一瓶仍在生效等待期拒绝，不提前直接设置最终外观或伪造战斗结果。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[GameServer.AeternaSupplies.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.AeternaSupplies.cs)

#### F-173 永恒大陆角笛消息

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P2；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **触发与前置**：原HornSpeech入口

- **功能效果与规则**：使用源角笛文本、站位和可见范围发布远征消息，包含正确角色及场景信息。

- **持久、异常与验收重点**：消息来源、频道和付费或使用条件遵循源；不能向无关玩法发布或借消息生成奖励。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[GameServer.AeternaHorn.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.AeternaHorn.cs)

### 5.17 冒险团与Arad

#### F-174 自己的冒险团概览

- **最新验收状态（2026-12-29 暂停）**：实际窄范围已验；整项其余场景未当然闭环。

- **优先级／状态**：P1；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **触发与前置**：C1395本人或通用目标

- **功能效果与规则**：记录源登录事实、初始化必要Arad状态，再返回当前账号冒险团概览和原队员资料。

- **持久、异常与验收重点**：概览本身不隐式发放未由原规则触发的奖励；缓存和实际账号记录分别维护。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[GameServer.Adventure.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.Adventure.cs)

#### F-175 查看其他玩家冒险团

- **最新验收状态（2026-12-29 暂停）**：实际窄范围已验；整项其余场景未当然闭环。

- **优先级／状态**：P1；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **触发与前置**：C1395其他目标

- **功能效果与规则**：只在同城镇或同活动队伍等原可见条件下返回该目标冒险团公开资料。

- **持久、异常与验收重点**：不公开私有资产和无权目标；目标退场或换角后不沿用过期会话。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[GameServer.Adventure.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.Adventure.cs)

#### F-176 冒险团商店购买

- **最新验收状态（2026-12-29 暂停）**：实际窄范围已验；整项其余场景未当然闭环。

- **优先级／状态**：P1；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **触发与前置**：C1406

- **功能效果与规则**：按商品类别、数量和币种扣除冒险团币或材料，给予物品、召唤材料或原服务，更新背包与概览。

- **持久、异常与验收重点**：只能使用源商品表；币上限释放后的补领奖提示与真实奖励领取分开。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[GameServer.Adventure.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.Adventure.cs)

#### F-177 成长胶囊领取

- **最新验收状态（2026-12-29 暂停）**：实际窄范围已验；整项其余场景未当然闭环。

- **优先级／状态**：P1；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **触发与前置**：C1491

- **功能效果与规则**：根据账号累计和原领取规则转为成长胶囊或经验奖励，成功后概览和背包更新。

- **持久、异常与验收重点**：无可领额度、满包、保存失败与重复请求不清空或多发累计值。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[GameServer.Adventure.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.Adventure.cs)

#### F-178 冒险团展示候选查询

- **最新验收状态（2026-12-29 暂停）**：实际窄范围已验；整项其余场景未当然闭环。

- **优先级／状态**：P1；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **触发与前置**：C1468

- **功能效果与规则**：按职业、分支及阶段筛选账号内符合条件的角色，返回可展示候选。

- **持久、异常与验收重点**：查询不修改展示配置，不混入他人角色或不合资格职业。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[GameServer.Adventure.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.Adventure.cs)

#### F-179 设置与移除展示角色

- **最新验收状态（2026-12-29 暂停）**：实际窄范围已验；整项其余场景未当然闭环。

- **优先级／状态**：P1；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **触发与前置**：C1469/C1470

- **功能效果与规则**：分别设置或移除指定职业展示席位，保存角色及原阶段信息并刷新冒险团页。

- **持久、异常与验收重点**：地区、角色归属、职业分支和槽位校验；已删除角色按源恢复。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[GameServer.Adventure.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.Adventure.cs)

#### F-180 Arad技能分配与重置

- **最新验收状态（2026-12-29 暂停）**：实际窄范围已验；整项其余场景未当然闭环。

- **优先级／状态**：P1；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **触发与前置**：C1795

- **功能效果与规则**：按原4类技能及冒险团等级分配点数，支持原指定重置输入，回传新技能状态。

- **持久、异常与验收重点**：总点数不超过原等级上限，错误类型、长度和负数拒绝，重置不删除队员。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[CharStore.Arad.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/CharStore.Arad.cs)

#### F-181 Arad预设保存和应用

- **最新验收状态（2026-12-29 暂停）**：实际窄范围已验；整项其余场景未当然闭环。

- **优先级／状态**：P1；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **触发与前置**：C1798/C1799

- **功能效果与规则**：校验预设成员和槽位，保存或应用队伍配置，后续战斗使用原选定配置。

- **持久、异常与验收重点**：成员归属、重复与未解锁席位按源；应用不擅自新招募队员。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[CharStore.Arad.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/CharStore.Arad.cs)

#### F-182 Arad初始状态与引导礼包

- **最新验收状态（2026-12-29 暂停）**：实际窄范围已验；整项其余场景未当然闭环。

- **优先级／状态**：P1；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **触发与前置**：C1800

- **功能效果与规则**：按原请求刷新冒险状态，未领过的引导材料只发一次，状态和引导凭据持久。

- **持久、异常与验收重点**：原日周重置、随机限定地区和属性均使用真实目录；不同账号隔离。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[CharStore.Arad.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/CharStore.Arad.cs)

#### F-183 Arad登录奖励补领

- **最新验收状态（2026-12-29 暂停）**：实际窄范围已验；整项其余场景未当然闭环。

- **优先级／状态**：P1；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **触发与前置**：C1805

- **功能效果与规则**：按源累计登录及钱包空间计算实际可补领额度，更新奖励凭据和状态。

- **持久、异常与验收重点**：钱包上限限制真实到账，剩余可领保留；不能借刷新窗口反复领取同一天奖励。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[CharStore.Arad.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/CharStore.Arad.cs)

#### F-184 Arad招募

- **最新验收状态（2026-12-30 #460）**：实际窄范围已验；仅原合法引导取得真实普通召唤券后的单次招募、重复、归属及独立服务SQL回滚；其它支付方式、完整客户端回包及全部招募功能未闭环。

- **优先级／状态**：P1；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **触发与前置**：C1801

- **功能效果与规则**：按招募种类消耗金币或召唤材料，检查队员容量，按原招募池产生队员并刷新队员册。

- **持久、异常与验收重点**：金币招募周限、材料不足、队员满额和参数错误分开；不得先扣款再丢掉结果。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[CharStore.Arad.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/CharStore.Arad.cs)

#### F-185 队员胶囊升级

- **最新验收状态（2026-12-30 #478）**：实际窄范围已验。原版真实引导和普通付费重复招募所得一枚已持胶囊，本人暖城镇真实C1802首级经验0→50000、N1880/N1882/N1883/ACK1802、一次SQL保存、错长度与重复拒绝零保存；原版及原生服务另有首次里程碑与事务回滚实际SQL。[专项52672438510](https://github.com/panliming666/dof100-rust/actions/runs/52672438510)/job163006689989全绿。未证明全部等级、其他胶囊/队员、满钱包里程碑重试或广泛的里程碑原生TCP。

- **优先级／状态**：P1；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **触发与前置**：C1802

- **功能效果与规则**：为指定合法队员消费胶囊并增加原经验与等级，按源处理升级里程碑奖励。

- **持久、异常与验收重点**：胶囊数量、成员ID及等级上限检查；钱包满的里程碑保留后续重试。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[CharStore.Arad.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/CharStore.Arad.cs)

#### F-186 Arad队员里程碑补领

- **最新验收状态（2026-12-29 暂停）**：仅独立组件或静态证据；真实入口/整项验收未闭环。

- **优先级／状态**：P1；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **触发与前置**：C1836

- **功能效果与规则**：对指定队员领取尚未发放的等级奖励，返回原额度及队员状态。

- **持久、异常与验收重点**：已领、未达成或钱包空间不足按源处理，不更改队员等级或其他成员。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[CharStore.Arad.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/CharStore.Arad.cs)

#### F-187 加百利商店购买与关闭

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **触发与前置**：C1803/C1804

- **功能效果与规则**：仅对当前打开的原商店购买合法商品，扣冒险币并入包；关闭后不再接受旧商店购买。

- **持久、异常与验收重点**：价格、库存、过期、容量和已关闭状态按源，购买与队员其他奖励分离。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[CharStore.Arad.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/CharStore.Arad.cs)

#### F-188 Arad普通冒险开始与结束

- **最新验收状态（2026-12-30）**：#482 原版与 Rust 当前本人普通首层开始、停止、失败及 C7/C3/EOF/重连清理实际专项通过（[52670074336](https://github.com/panliming666/dof100-rust/actions/runs/52670074336)，job162998943903），计窄范围证据；未覆盖通关、结算、奖励或后续层，不算整项完成。

- **优先级／状态**：P1；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **触发与前置**：C1793/C1794

- **功能效果与规则**：按队伍、地区、体力或次数和时钟运行原冒险战斗，设置并清除ActivePlayer，结算真实奖励。

- **持久、异常与验收重点**：只有拥有该活动运行的角色可结束；过早结束、错误运行和重复结算不发额外奖励。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[CharStore.Arad.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/CharStore.Arad.cs)

#### F-189 Arad讨伐操作

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **触发与前置**：C1833/C1834/C1835

- **功能效果与规则**：按原讨伐目录、阵容、阶段及计时执行进入、处理和结算，保留讨伐完成与可领奖状态。

- **持久、异常与验收重点**：讨伐和普通冒险的资源、次数及奖励不混用；中途断线和到期恢复一致。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[CharStore.Arad.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/CharStore.Arad.cs)

#### F-190 Arad每日每周与到期刷新

- **最新验收状态（2026-12-29 暂停）**：实际窄范围已验；整项其余场景未当然闭环。

- **优先级／状态**：P1；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **触发与前置**：命令后与计时刷新

- **功能效果与规则**：按原日周切点更新限定地区、随机属性、阵型、运行完成及休息结束，发布必要差量。

- **持久、异常与验收重点**：当前周期不重新抽取，未知未来周期保持原保护；系统随机与确定性递进分开验收。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[AradCampaign.Progress.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/AradCampaign.Progress.cs)

### 5.18 权益与租赁

#### F-191 账号权益和期限读取

- **最新验收状态（2026-12-29 暂停）**：实际窄范围已验；整项其余场景未当然闭环。

- **优先级／状态**：P0；已有部分 dev 基础或组件证据；本条完整范围仍待逐项闭环。

- **触发与前置**：C4与权益页

- **功能效果与规则**：正确恢复网吧、黑钻、QQ类权益、契约及账号服务期限，使显示和后续资格一致。

- **持久、异常与验收重点**：当前、过期和未来期限、缺字段及旧存档均按原Getter，不把全部权益当默认关闭。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[SoloPerks.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/SoloPerks.cs)

#### F-192 命令前跨日刷新

- **最新验收状态（2026-12-29 暂停）**：实际窄范围已验；整项其余场景未当然闭环。

- **优先级／状态**：P0；候选或局部证据已有；未计入 dev 完成交付，需完成宿主接入与独立验收。

- **触发与前置**：每条命令解析前

- **功能效果与规则**：先刷新旧Selected的原疲劳及每日任务，再处理有效或无效选角索引；当前日零SQL、零额外日刷包。

- **持久、异常与验收重点**：保存成功才替换Roster对应一行；失败保留旧缓存；角色头部只变但原串相同遵循源CAS。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[CharStore.DailyFatigue.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/CharStore.DailyFatigue.cs)

#### F-193 网吧Buff替换时序

- **最新验收状态（2026-12-29 暂停）**：实际窄范围已验；整项其余场景未当然闭环。

- **优先级／状态**：P0；候选或局部证据已有；未计入 dev 完成交付，需完成宿主接入与独立验收。

- **触发与前置**：跨日后的474/473

- **功能效果与规则**：旧Buff移除和新Buff采用分别发生在原发送成功后，正确发布128/129等权益对应Buff。

- **持久、异常与验收重点**：474或473断开时保留源发送入口的实际运行态，不能提前把两次变化同时应用。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[CharStore.DailyFatigue.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/CharStore.DailyFatigue.cs)

#### F-194 过期租赁展示刷新

- **最新验收状态（2026-12-29 暂停）**：卡级专项已有证据；最终全量回归待做。

- **优先级／状态**：P0；候选或局部证据已有；未计入 dev 完成交付，需完成宿主接入与独立验收。

- **触发与前置**：日刷成功后的GrowthUntil

- **功能效果与规则**：按完整GetCraftState和原租赁分类谓词识别到期装备，依次重发穿戴13和主背包13。

- **持久、异常与验收重点**：不额外删除物理装备或新建回收SQL；先建发worn再建发bag，中途错误与原版一致，escaped键按真实解析处理。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[CharStore.DailyFatigue.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/CharStore.DailyFatigue.cs)

#### F-195 权益领取资格与已领记录

- **最新验收状态（2026-12-29 暂停）**：实际窄范围已验；整项其余场景未当然闭环。

- **优先级／状态**：P0；已有部分 dev 基础或组件证据；本条完整范围仍待逐项闭环。

- **触发与前置**：PC/Privilege各领取入口

- **功能效果与规则**：按原角色、账号、服务日、权益等级显示可领与已领状态，确认后给对应奖励。

- **持久、异常与验收重点**：既有QQ S/Legacy默认的Epic含义保持，不能将未支持权益静默当false。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[GameServer.PrivilegeCards.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.PrivilegeCards.cs)

#### F-196 权益租赁装备完整生命周期

- **最新验收状态（2026-12-29 暂停）**：实际窄范围已验；整项其余场景未当然闭环。

- **优先级／状态**：P0；已有部分 dev 基础或组件证据；本条完整范围仍待逐项闭环。

- **触发与前置**：开租/续租/到期/更换

- **功能效果与规则**：从原网吧、PrivilegeLease和EpicTrialGear目录创建或显示对应装备，期满按原Getter隐藏或降效，相关刷新完整。

- **持久、异常与验收重点**：原目录分类完整导出，物品实例、期限和旧属性保留，不能仅处理少数测试武器。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[GameServer.PrivilegeRentals.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.PrivilegeRentals.cs)

### 5.19 收藏与展示

#### F-197 收集箱主题切换

- **最新验收状态（2026-12-29 暂停）**：卡级专项已有证据；最终全量回归待做。

- **优先级／状态**：P2；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **触发与前置**：C1015 body1

- **功能效果与规则**：选择1—12合法主题，先ACK释放客户端忙状态，再更新该主题N1018；空主题也要正确清空客户端旧格子。

- **持久、异常与验收重点**：只在当前城镇角色执行；重登恢复时非当前主题先发、当前主题最后发。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[GameServer.CollectBox.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.CollectBox.cs)

#### F-198 收集箱放入物品

- **最新验收状态（2026-12-29 暂停）**：实际窄范围已验；整项其余场景未当然闭环。

- **优先级／状态**：P2；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **触发与前置**：C1016 body8

- **功能效果与规则**：按主题、背包槽和物品编号验证可放入项，移除正确实例并刷新主包与该主题。

- **持久、异常与验收重点**：失败保留原物品，不能只发N1018而遗漏命令ACK；实例归属与实际库存一致。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[GameServer.CollectBox.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.CollectBox.cs)

#### F-199 收集箱移出物品

- **最新验收状态（2026-12-29 暂停）**：实际窄范围已验；整项其余场景未当然闭环。

- **优先级／状态**：P2；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **触发与前置**：C1017 body5

- **功能效果与规则**：按主题和真实物品记录取回允许取回的内容，返回原背包及主题结果。

- **持久、异常与验收重点**：失败使用源21错误而非其他操作95错误，满包和不存在项不制造产物。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[GameServer.CollectBox.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.CollectBox.cs)

#### F-200 收集箱延期兼容

- **最新验收状态（2026-12-29 暂停）**：卡级专项已有证据；最终全量回归待做。

- **优先级／状态**：P2；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **触发与前置**：C1018 body8

- **功能效果与规则**：源MOD-0003全部12主题长期生效；请求延期返回原说明，持续时间为0并使用独立长期标志。

- **持久、异常与验收重点**：不消耗延期道具，不自行增加新的收费或有效期；刷新当前主题。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[GameServer.CollectBox.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.CollectBox.cs)

### 5.20 装备打造

#### F-201 护石重锻

- **最新验收状态（2026-12-29 暂停）**：实际窄范围已验；整项其余场景未当然闭环。 #353 普通重锻实际窄范围；#354 独立冷却交互回归。

- **优先级／状态**：P1；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **触发与前置**：C1766

- **功能效果与规则**：区分稀有和神器护石，使用源不稳定碎片及原随机池重锻，成功后刷新13与46及主包。

- **持久、异常与验收重点**：仅Town、非SpecialRun；重锻1000ms冷却；ACK保留源三个DWORD结构。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[CharStore.RuneWorkshop.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/CharStore.RuneWorkshop.cs)

#### F-202 护石重调

- **最新验收状态（2026-12-29 暂停）**：实际窄范围已验；整项其余场景未当然闭环。 #346/#352 普通重调实际窄范围；#354 交替操作回归。

- **优先级／状态**：P1；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **触发与前置**：C1818

- **功能效果与规则**：使用正确重调材料改动原允许的护石内容，保存真实结果并刷新对应库存。

- **持久、异常与验收重点**：与1766共用源重随机冷却，1818成功ACK保持原空附加体，不能复用1766的结果格式。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[CharStore.RuneWorkshop.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/CharStore.RuneWorkshop.cs)

#### F-203 神器护石升级

- **最新验收状态（2026-12-29 暂停）**：仅独立组件或静态证据；真实入口/整项验收未闭环。

- **优先级／状态**：P1；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **触发与前置**：C1819

- **功能效果与规则**：只在92/0或93/1使用源魔界大战神器护石配方，消耗200黑夜残息与50堇青石，生成目录指定升级品。

- **持久、异常与验收重点**：材料不足和不在NPC区域不消费；结果含目标槽位和物品而非重锻ACK。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[CharStore.RuneWorkshop.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/CharStore.RuneWorkshop.cs)

#### F-204 稀有符文升级

- **最新验收状态（2026-12-29 暂停）**：仅独立组件或静态证据；真实入口/整项验收未闭环。

- **优先级／状态**：P1；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **触发与前置**：C1820

- **功能效果与规则**：在同源NPC区域用100黑夜残息与50堇青石执行合法稀有符文升级，更新实例与材料。

- **持久、异常与验收重点**：不可升级品、数量不足和错误区域返回源结果，保留原实例附加字段策略。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[CharStore.RuneWorkshop.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/CharStore.RuneWorkshop.cs)

### 5.21 副职业

#### F-205 学习配方

- **最新验收状态（2026-12-29 暂停）**：卡级专项已有证据；最终全量回归待做。

- **优先级／状态**：P1；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **触发与前置**：C44副职业配方道具

- **功能效果与规则**：Town中使用真实配方书保存已学配方，按源消耗道具并发布副职业经验、详情及任务页。

- **持久、异常与验收重点**：失败用C44原错误20，不增加配方或经验；学习重复规则取原配方目录。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[GameServer.ExpertJobs.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.ExpertJobs.cs)

#### F-206 批量生产

- **最新验收状态（2026-12-29 暂停）**：实际窄范围已验；整项其余场景未当然闭环。

- **优先级／状态**：P1；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **触发与前置**：C238 body8

- **功能效果与规则**：按配方、次数和材料执行制作，分别返回产物、数量、成功次数、失败次数与经验增量。

- **持久、异常与验收重点**：批量部分成功使用源真实结果，不把失败批次伪报成功，不把全部产物强制合成一次事务。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[GameServer.ExpertJobs.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.ExpertJobs.cs)

#### F-207 背包装备附魔

- **最新验收状态（2026-12-29 暂停）**：实际窄范围已验；整项其余场景未当然闭环。

- **优先级／状态**：P1；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **触发与前置**：C593 body13

- **功能效果与规则**：核对角色ID、原固定字段、装备槽和附魔输入后保存附魔、材料及机器耐久，刷新打造结果。

- **持久、异常与验收重点**：只能操作当前角色Town及已有副职业；成功ACK保留卡片与机器耐久字段。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[GameServer.ExpertJobs.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.ExpertJobs.cs)

#### F-208 机器维护236

- **最新验收状态（2026-12-29 暂停）**：卡级专项已有证据；最终全量回归待做。

- **优先级／状态**：P1；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **触发与前置**：C236空体

- **功能效果与规则**：执行ServiceExpertMachine的236维护规则，返回原钱包和机器耐久并刷新副职业详情。

- **持久、异常与验收重点**：源费用、适用副职业及失败条件逐项保持，不将236与升级240视为相同操作。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[GameServer.ExpertJobs.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.ExpertJobs.cs)

#### F-209 机器升级240

- **最新验收状态（2026-12-29 暂停）**：卡级专项已有证据；最终全量回归待做。

- **优先级／状态**：P1；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **触发与前置**：C240空体

- **功能效果与规则**：按源费用和升级门槛更新机器等级，ACK含金币、机器等级、耐久，窗口立即显示新等级。

- **持久、异常与验收重点**：达到上限、费用不足和保存失败不提前更新窗口或生产能力。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[GameServer.ExpertJobs.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.ExpertJobs.cs)

#### F-210 机器服务603

- **最新验收状态（2026-12-29 暂停）**：卡级专项已有证据；最终全量回归待做。

- **优先级／状态**：P1；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **触发与前置**：C603空体

- **功能效果与规则**：执行原603独立机器服务，保持该命令成功ACK无236/240附加钱包字段的差异。

- **持久、异常与验收重点**：校验当前副职业与Town；状态变化按源ServiceExpertMachine分支，不能泛化为升级。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[GameServer.ExpertJobs.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.ExpertJobs.cs)

#### F-211 放弃副职业

- **最新验收状态（2026-12-29 暂停）**：卡级专项已有证据；最终全量回归待做。

- **优先级／状态**：P1；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **触发与前置**：C239空体

- **功能效果与规则**：按源金币、教学提取器和已拥有状态放弃，刷新职业、已完成任务、可接任务及副职业详情。

- **持久、异常与验收重点**：失败给原教学提取器解锁提示；成功保留giveups计数，不能留下仍能生产的旧副职业缓存。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[GameServer.ExpertJobs.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.ExpertJobs.cs)

### 5.22 特殊副本

#### F-212 未央入场与退出选项

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P2；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **触发与前置**：C1782 body5

- **功能效果与规则**：按action与票据槽初始化或处理原未央玩法，使用真实票据和相应运行结果。

- **持久、异常与验收重点**：只按原action合法集合执行，错误请求用原Miang结果结构，不能把所有action当进入。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[GameServer.Miang.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.Miang.cs)

#### F-213 未央辟邪玉合成

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P2；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **触发与前置**：C1783 body21

- **功能效果与规则**：校验mode、两个槽位实例及材料槽，按源规则组合辟邪玉，返回新实例及背包变化。

- **持久、异常与验收重点**：ID与槽位必须同时匹配，参与实例不得重复引用，失败无单边删除。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[GameServer.Miang.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.Miang.cs)

#### F-214 未央辟邪玉封装

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P2；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **触发与前置**：C1784 body12

- **功能效果与规则**：验证辟邪玉、对应实例与材料，设置原封装结果并更新物品视图。

- **持久、异常与验收重点**：保留附加属性和原可交易限制，失败用独立结果ACK，不能套普通装备解封规则。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[GameServer.Miang.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.Miang.cs)

#### F-215 未央司南合成

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P2；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **触发与前置**：C1822 body32

- **功能效果与规则**：核对四组槽位与ID，按原司南目录执行合成并保存新票据。

- **持久、异常与验收重点**：不能使用同一实例抵四份输入，所有输入、数量及容量条件按源共同校验。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[GameServer.Miang.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.Miang.cs)

#### F-216 未央司南融合

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P2；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **触发与前置**：C1823 body12

- **功能效果与规则**：核对司南槽、司南ID与辟邪玉槽，执行原融合并显示新司南属性。

- **持久、异常与验收重点**：源未允许的组合拒绝，实际输入与输出字段保持完整。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[GameServer.Miang.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.Miang.cs)

#### F-217 未央司南资助

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P2；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **触发与前置**：C1891 body4

- **功能效果与规则**：按源price与合法资助条件处理司南资助，窗口与资产显示原实际结果。

- **持久、异常与验收重点**：不能直接信任客户端价格建立任意商品或奖励；失败保留原资产。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[GameServer.Miang.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.Miang.cs)

#### F-218 普通普雷运行

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P2；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **触发与前置**：普通WDM203入口

- **功能效果与规则**：在源城镇118按95级及完成6211或6219等真实条件进入，使用普通普雷15图目录与64或100字节移动布局。

- **持久、异常与验收重点**：普通普雷不创建或复用团本共享运行；续关、结束和回城各用源分支。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[GameServer.OrdinaryPrey.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.OrdinaryPrey.cs)

#### F-219 命运账号概览

- **最新验收状态（2026-12-30）**：仍未闭环；原版 #547 真源本人实际高低等级/活动可见性 N2055 默认178字节，无持久奖励、运行局或原生入口，保持 open。

- **优先级／状态**：P2；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **触发与前置**：源N2055

- **功能效果与规则**：100级且活动可见时显示账号祝福点、原七项祝福/原罪、遗物、最终通关及故事书状态，使用178字节原布局。

- **持久、异常与验收重点**：账号持久奖励与单局混沌点、房间、买入和选牌分开；换角清理旧DestinySeat运行。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[GameServer.DestinyProfile.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.DestinyProfile.cs)

#### F-220 命运祝福分配及退点

- **最新验收状态（2026-12-29 暂停）**：仅独立组件或静态证据；真实入口/整项验收未闭环。

- **优先级／状态**：P2；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **触发与前置**：活动action1/2/3

- **功能效果与规则**：按原七项canonical ID 1—7增加、减少或清空祝福，花费不超过账号Angel总值，刷新源概览。

- **持久、异常与验收重点**：数组在服务端零基存储，不能错位；重置不携带特质ID，负数与超上限拒绝。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[GameServer.DestinyProfile.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.DestinyProfile.cs)

#### F-221 命运原罪分配及重置

- **最新验收状态（2026-12-29 暂停）**：仅独立组件或静态证据；真实入口/整项验收未闭环。

- **优先级／状态**：P2；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **触发与前置**：活动action4/5/6

- **功能效果与规则**：最终通关后才允许原罪加减点或清空，保持源原罪总限额及每项等级有效。

- **持久、异常与验收重点**：未通最终关不开放原罪；失败不修改账号Bless、Sins或奖励记录。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[GameServer.DestinyProfile.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.DestinyProfile.cs)

#### F-222 命运故事章节阅读

- **最新验收状态（2026-12-30 六路恢复批）**：仅组件/静态证据；未证明真实宿主、持久状态或客户端完整响应。

- **优先级／状态**：P2；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **触发与前置**：活动action7 body8

- **功能效果与规则**：仅把已解锁的最后可用章节记为已读并刷新概览，没有章节索引参数。

- **持久、异常与验收重点**：阅读不能解锁新章或发一次性书本邮件；解锁和书本奖励依真实阶段结算。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[GameServer.DestinyProfile.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.DestinyProfile.cs)

#### F-223 命运流派选择

- **最新验收状态（2026-12-29 暂停）**：仅独立组件或静态证据；真实入口/整项验收未闭环。

- **优先级／状态**：P2；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **触发与前置**：活动action9

- **功能效果与规则**：在源礼拜堂入口选择合法流派0或1，为后续准备运行保存本角色选择。

- **持久、异常与验收重点**：错误位置或长度拒绝；流派状态不扩散到同账号另一角色的现有单局。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[GameServer.DestinyProfile.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.DestinyProfile.cs)

#### F-224 命运房间选牌

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P2；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **触发与前置**：原DestinyChoice十二字节报告

- **功能效果与规则**：按当前流派、职业、节点类型和源可选目录记录合法牌；单房只能选择一次，休息和商店节点不走此选牌。

- **持久、异常与验收重点**：卡牌生成与应用由原地下城执行；服务端记录选择事件，不发背包物品或任意属性。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[GameServer.DestinyCards.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.DestinyCards.cs)

#### F-225 命运商店购买与重抽

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P2；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **触发与前置**：活动action8 body24

- **功能效果与规则**：仅商店节点接受合法种类、ID、原价及结果余额；每轮至多5项不重复购买，一次本地重抽仅结合有效后续购买接受固定费用。

- **持久、异常与验收重点**：不能用故事回调扣重抽费或凭客户端价格购买未知物品；只变单局混沌点和Choices，不授予库存道具。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[GameServer.DestinyCards.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.DestinyCards.cs)

#### F-226 命运阶段及最终奖励

- **最新验收状态（2026-12-29 暂停）**：仅独立组件或静态证据；真实入口/整项验收未闭环。

- **优先级／状态**：P2；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **触发与前置**：实际CommitDestinyStep

- **功能效果与规则**：真实阶段结果提交账号祝福、章节、每日奖励及最终通关相关凭据，按源发布可领和邮件。

- **持久、异常与验收重点**：分阶段与最终奖励分别计账，不由读章节或任意客户端结束直接授予；失败重试保留源前缀。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[GameServer.DestinyAwards.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.DestinyAwards.cs)

#### F-227 单人团本支援及倒计时

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P2；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **触发与前置**：原SoloRaidSupport

- **功能效果与规则**：在源已开放的单人团本生成对应支援角色、脚本房间、符号、倒计时及天空转换。

- **持久、异常与验收重点**：只按当前玩法脚本运行，未知符号和旧运行回报无效；单人辅助不变成真实多账号队伍。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[GameServer.SoloRaidSupport.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.SoloRaidSupport.cs)

#### F-228 超时空单人行星脚本

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P2；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **触发与前置**：原SoloPlanets

- **功能效果与规则**：记录进入/离开行星、实际房间及脚本报告，按源等待Boss脚本和发布行星状态。

- **持久、异常与验收重点**：旧房间报告不能提前完成新行星，计时与阶段条件按源，退出清理本次访问。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[GameServer.SoloPlanets.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.SoloPlanets.cs)

#### F-229 希洛克单人门机制

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P2；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **触发与前置**：原SoloSirocco

- **功能效果与规则**：在当前匹配门和地图记录访问、门数量及到期状态，按源等待并更新机制。

- **持久、异常与验收重点**：不能用普通清图直接跳过门阶段；同房重进、换角和旧报告不污染新运行。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[GameServer.SoloSirocco.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.SoloSirocco.cs)

#### F-230 奥兹玛单人机制及王座

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P2；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **触发与前置**：原SoloOzma

- **功能效果与规则**：按原机制房、无死亡要求、王座、符号和Tick推进奥兹玛单人状态及对应消息。

- **持久、异常与验收重点**：死亡、错误阶段和过期符号保持原阻断，不能只更新理智数值当作完整奥兹玛机制。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[GameServer.SoloOzma.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.SoloOzma.cs)

#### F-231 独立王座指令路由

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P2；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **触发与前置**：原RouteThroneCommand

- **功能效果与规则**：仅把独立王座地图中的合法命令交给该运行，并发布有权王座成员。

- **持久、异常与验收重点**：普通城镇/其他副本命令不混入王座，成员及当前地图一致，退出后撤销本次状态。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[GameServer.ThroneRooms.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.ThroneRooms.cs)

#### F-232 黑鸦宝石来访支援

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P2；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **触发与前置**：原BindCrowJewel

- **功能效果与规则**：源资源修复齐备、真实已付费队长持有指定Set30/Buff1387及宝石2/4/5组合时绑定支援效果，使用队长revision和全体适配装备。

- **持久、异常与验收重点**：不能用成员宝戒替代缺失队长；换装、成员、revision或运行不符后效果失效，不伪造来访怪物。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[GameServer.CrowJewel.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.CrowJewel.cs)

#### F-233 卡赞宝石支援

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P2；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **触发与前置**：原JewelKhazan

- **功能效果与规则**：按实际卡赞运行、队长宝戒、符号、Timer及支援清理事实发布源支援效果和自然释放。

- **持久、异常与验收重点**：只在源允许目录与资源存在时启用，效果持续和结算加成来自真实当前绑定，不把全队默认加成写死。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[GameServer.JewelKhazan.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.JewelKhazan.cs)

#### F-234 观察者宝石访客

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P2；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **触发与前置**：原JewelWatcher

- **功能效果与规则**：在原追踪地图与合法队长宝戒条件生成并绑定实际访客，记录本次访客清理与奖励进度。

- **持久、异常与验收重点**：访客选择、房间锚点、掉落和次数保持源，旧访客回报和没有资源的场景不生成额外奖励。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[GameServer.JewelWatcher.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.JewelWatcher.cs)

#### F-235 观察者进度与箱子

- **最新验收状态（2026-12-29 暂停）**：实际窄范围已验；整项其余场景未当然闭环。 #224 普通已持有观察者余额/个人视图窄范围。

- **优先级／状态**：P2；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **触发与前置**：原WatcherGauge

- **功能效果与规则**：发布当前观察者余额与队伍进度，使用原箱子更新合法进度及背包。

- **持久、异常与验收重点**：禁止越过原资格和上限，队伍/个人范围分别维护，查询不消耗箱子或增加余额。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[GameServer.WatcherGauge.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.WatcherGauge.cs)

### 5.23 商店与兑换

#### F-236 堇青石兑换时空石

- **最新验收状态（2026-12-29 暂停）**：实际窄范围已验；整项其余场景未当然闭环。

- **优先级／状态**：P1；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **触发与前置**：Terranium原mode2

- **功能效果与规则**：按原矿石10312876与时空石10158700一比一兑换，计入账号当日买入额度，刷新材料和余量。

- **持久、异常与验收重点**：账号全部角色合计日买入上限2800；数量为零、锁定、容量不足与旧行冲突拒绝。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[GameServer.Terranium.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.Terranium.cs)

#### F-237 金币购买时空石

- **最新验收状态（2026-12-29 暂停）**：实际窄范围已验；整项其余场景未当然闭环。

- **优先级／状态**：P1；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **触发与前置**：Terranium原mode1

- **功能效果与规则**：按单价8332金币先截断后乘数量购买原时空石，扣金币并增加材料及账号日买入计数。

- **持久、异常与验收重点**：不能按总价浮点取整；与其他买入渠道共享2800上限，保存前共同校验库存和钱包。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[GameServer.Terranium.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.Terranium.cs)

#### F-238 精炼时空石兑换

- **最新验收状态（2026-12-29 暂停）**：实际窄范围已验；整项其余场景未当然闭环。

- **优先级／状态**：P1；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **触发与前置**：Terranium原mode0

- **功能效果与规则**：按10个时空石换1个精炼时空石10158964，实际物品与材料同步保存。

- **持久、异常与验收重点**：源只对raw买入计数，不凭通用购买逻辑错误占用每日买入额度；数量乘10溢出拒绝。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[GameServer.Terranium.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.Terranium.cs)

#### F-239 出售时空石

- **最新验收状态（2026-12-29 暂停）**：实际窄范围已验；整项其余场景未当然闭环。

- **优先级／状态**：P1；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **触发与前置**：原Terranium销售列表

- **功能效果与规则**：逐槽校验真实时空石，以每个6666金币出售并合计账号日出售数，刷新钱包、材料和余量。

- **持久、异常与验收重点**：账号当日总出售最多80，列表重复槽、错栏、金币溢出、锁定或数量不足整体拒绝。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[GameServer.Terranium.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.Terranium.cs)

#### F-240 桑托里尼商店

- **最新验收状态（2026-12-29 暂停）**：仅独立组件或静态证据；真实入口/整项验收未闭环。

- **优先级／状态**：P1；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **触发与前置**：原100000330商店

- **功能效果与规则**：区分77/0任务商人及79/1暗黑舰船商人，100级且接近914/237，按职业商品表使用原材料购买装备或物品。

- **持久、异常与验收重点**：任务商人要求完成12211，NPC号不同；原周限与物品模板保持，非本商店商品不成交。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[GameServer.Santorini.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.Santorini.cs)

### 5.24 活动与奖励

#### F-241 骑士遭遇客人及死亡事实

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **触发与前置**：原KnightEncounter

- **功能效果与规则**：按当前活动、选择房间与地图组装原骑士访客，仅在该访客真实死亡时记录对应事实。

- **持久、异常与验收重点**：普通同ID怪物、错误房间和重复死亡不提供额外活动进度或收益。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[GameServer.KnightEncounter.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.KnightEncounter.cs)

#### F-242 魔界大战与流放重试邮件

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **触发与前置**：原ExileRetryMail

- **功能效果与规则**：按源实际重试奖励计划建立可重试邮件，使用稳定凭据补投未完成奖励。

- **持久、异常与验收重点**：生成计划、提交和实际投递分开，满箱或保存失败不伪报到账；重复退出不能多寄。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[GameServer.ExileRetryMail.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.ExileRetryMail.cs)

#### F-243 团本活动与每周回执

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **触发与前置**：原FestivalRaidReceipts/FestivalWeek

- **功能效果与规则**：把真实团本结算、未央周事实及原每周计数关联对应活动账本，按源是否翻牌区分事实时点。

- **持久、异常与验收重点**：重复清图、重复翻牌和退出不能多记一局，周切只重置适用部分，不能查窗口就增加。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[GameServer.FestivalWeek.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.FestivalWeek.cs)

### 5.25 管理便利功能

#### F-244 当前角色及频道查询

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P2；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **触发与前置**：shortcut current/roster-channel

- **功能效果与规则**：仅唯一在线回环当前角色时返回cid；在原返回名册提示及普通22频道状态下返回上一频道信息。

- **持久、异常与验收重点**：多个在线角色、非回环或过期提示返回原空值，不抢占任意玩家。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[GameServer.Shortcuts.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.Shortcuts.cs)

#### F-245 成长提示查询

- **最新验收状态（2026-12-30 六路恢复批）**：仅组件/静态证据；未证明真实宿主、持久状态或客户端完整响应。

- **优先级／状态**：P2；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **触发与前置**：shortcut growth-offer

- **功能效果与规则**：仅当前角色Town且源活动时钟存在有效未关闭提示时返回offer与初始等级标志。

- **持久、异常与验收重点**：查询不打开活动、不代替玩家选择、不创建成长资格。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[GameServer.Shortcuts.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.Shortcuts.cs)

#### F-246 快捷拾取

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P2；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **触发与前置**：shortcut pickup

- **功能效果与规则**：从当前实际房间地面物生成一次短期计划并执行源正常拾取链路，客户端获得真实到账与地面移除。

- **持久、异常与验收重点**：计划绑定peer、角色、run、map及room，过期、切房、换角或状态变化不执行旧计划。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[GameServer.Shortcuts.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.Shortcuts.cs)

#### F-247 快捷出售

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P2；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **触发与前置**：shortcut sell

- **功能效果与规则**：按源规则与已保存品质偏好筛选实际背包，使用真实售价与正常出售结果更新资产。

- **持久、异常与验收重点**：客户端不指定任意价格、物品ID或目标角色；规则外物品与锁定项保留。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[GameServer.Shortcuts.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.Shortcuts.cs)

#### F-248 快捷分解

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P2；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **触发与前置**：shortcut disjoint

- **功能效果与规则**：按源分解规则、偏好和实际实例执行分解，显示真实材料、金币与库存变化。

- **持久、异常与验收重点**：必须复用真实分解资格、成本和保存边界，不通过快捷入口忽略实例限制。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[GameServer.Shortcuts.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.Shortcuts.cs)

#### F-249 快捷清房

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P2；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **触发与前置**：shortcut clearroom

- **功能效果与规则**：仅符合原测试或快捷规则的当前房间，根据实际合法目标生成一次短期清理计划，再走原清图事实。

- **持久、异常与验收重点**：加载即使回到相同地图也使旧计划失效；按键时间超过1500ms或提前超过100ms拒绝，不能清目的房。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[GameServer.Shortcuts.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.Shortcuts.cs)

#### F-250 快捷方向切房

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P2；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **触发与前置**：shortcut left/right/up/down

- **功能效果与规则**：使用当前地图真实StartMapRooms坐标及原门规则前往对应方向房间。

- **持久、异常与验收重点**：客户端不提供目的坐标；锁门、无出口、加载中或计划变化按源拒绝，保持正常切房消耗与剧情。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[GameServer.Shortcuts.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.Shortcuts.cs)

#### F-251 快捷品质偏好保存

- **最新验收状态（2026-12-30 六路恢复批）**：仅组件/静态证据；未证明真实宿主、持久状态或客户端完整响应。

- **优先级／状态**：P2；未建立本条完整原生宿主交付证据；需核对现有组件、补实现或接入，再逐项验收。

- **触发与前置**：shortcut settings/disjointsettings

- **功能效果与规则**：按源可用品质范围保存出售与分解偏好到MySQL原生文档，重新打开与重启后可读。

- **持久、异常与验收重点**：旧文件只标识配置名，有旧本地设置时按源要求显式导入；坏JSON不静默清空覆盖。

- **完成条件**：通过真实入口复现本条效果；同时满足第 3 节适用契约和对应父路由；保留成功、失败及重登后的物理状态证据。

- **C# 依据**：[GameServer.Shortcuts.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.Shortcuts.cs)

<a id="activities"></a>

## 6. 运营活动：每个子操作

默认活动关闭、默认倍率或固定状态下的门禁不覆盖开启活动后的完整生命周期。以下每个 A 项都需验证活动关闭、未开始、进行中、结束、跨角色/账号及服务日/周边界中源实际适用的情况。不能只接统一活动680窗口。

### 6.1 活动总控

#### A-001 活动总控／读取活动总开关

- **最新验收状态（2026-12-29 暂停）**：实际窄范围已验；整项其余场景未当然闭环。

- **优先级／状态**：P1；未取得本子操作完整 dev 交付证据，需补实现/接入与验收。

- **触发**：运营设置、C4、心跳和活动路由

- **效果与专属规则**：返回源全部活动ID、名称、开关、起止时间和修订号

- **存储与异常**：活动ID、版本、账号/角色归属、周期与领取回执采用本活动源实现；先核对真实进度与库存，失败保留源已成功前缀，重复及并发不多领。若本操作只查询，应证明不产生进度或资产。

- **验收**：按本条独立操作核对原请求、窗口/ACK/通知、进度文档、资产及重登显示；覆盖活动不可用、资格不足及相应周期重置。

- **C# 依据**：[ActivityControl.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/ActivityControl.cs)

#### A-002 活动总控／保存活动配置

- **最新验收状态（2026-12-29 暂停）**：实际窄范围已验；整项其余场景未当然闭环。

- **优先级／状态**：P1；未取得本子操作完整 dev 交付证据，需补实现/接入与验收。

- **触发**：运营设置、C4、心跳和活动路由

- **效果与专属规则**：按预期revision整体校验并保存总开关与活动变化，不覆盖别人已提交的新配置

- **存储与异常**：活动ID、版本、账号/角色归属、周期与领取回执采用本活动源实现；先核对真实进度与库存，失败保留源已成功前缀，重复及并发不多领。若本操作只查询，应证明不产生进度或资产。

- **验收**：按本条独立操作核对原请求、窗口/ACK/通知、进度文档、资产及重登显示；覆盖活动不可用、资格不足及相应周期重置。

- **C# 依据**：[ActivityControl.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/ActivityControl.cs)

#### A-003 活动总控／按时段开放关闭

- **最新验收状态（2026-12-29 暂停）**：实际窄范围已验；整项其余场景未当然闭环。

- **优先级／状态**：P1；未取得本子操作完整 dev 交付证据，需补实现/接入与验收。

- **触发**：运营设置、C4、心跳和活动路由

- **效果与专属规则**：使用源UTC起止及各活动服务日函数决定可见与可操作，关闭后禁止新领奖但按源恢复已有账本

- **存储与异常**：活动ID、版本、账号/角色归属、周期与领取回执采用本活动源实现；先核对真实进度与库存，失败保留源已成功前缀，重复及并发不多领。若本操作只查询，应证明不产生进度或资产。

- **验收**：按本条独立操作核对原请求、窗口/ACK/通知、进度文档、资产及重登显示；覆盖活动不可用、资格不足及相应周期重置。

- **C# 依据**：[ActivityControl.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/ActivityControl.cs)

#### A-004 活动总控／客户端活动目录刷新

- **最新验收状态（2026-12-29 暂停）**：实际窄范围已验；整项其余场景未当然闭环。

- **优先级／状态**：P1；未取得本子操作完整 dev 交付证据，需补实现/接入与验收。

- **触发**：运营设置、C4、心跳和活动路由

- **效果与专属规则**：活动变化时更新N108与对应窗口，不重走选角或通关

- **存储与异常**：活动ID、版本、账号/角色归属、周期与领取回执采用本活动源实现；先核对真实进度与库存，失败保留源已成功前缀，重复及并发不多领。若本操作只查询，应证明不产生进度或资产。

- **验收**：按本条独立操作核对原请求、窗口/ACK/通知、进度文档、资产及重登显示；覆盖活动不可用、资格不足及相应周期重置。

- **C# 依据**：[ActivityControl.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/ActivityControl.cs)

#### A-005 活动总控／未支持活动请求拒绝

- **最新验收状态（2026-12-29 暂停）**：实际窄范围已验；整项其余场景未当然闭环。

- **优先级／状态**：P1；未取得本子操作完整 dev 交付证据，需补实现/接入与验收。

- **触发**：运营设置、C4、心跳和活动路由

- **效果与专属规则**：未命中680或613/614分支时返回源拒绝，不凭活动ID创造进度

- **存储与异常**：活动ID、版本、账号/角色归属、周期与领取回执采用本活动源实现；先核对真实进度与库存，失败保留源已成功前缀，重复及并发不多领。若本操作只查询，应证明不产生进度或资产。

- **验收**：按本条独立操作核对原请求、窗口/ACK/通知、进度文档、资产及重登显示；覆盖活动不可用、资格不足及相应周期重置。

- **C# 依据**：[ActivityControl.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/ActivityControl.cs)

### 6.2 阿拉德流浪之旅Journey

#### A-006 阿拉德流浪之旅Journey／旅程窗口

- **最新验收状态（2026-12-29 暂停）**：实际窄范围已验；整项其余场景未当然闭环。

- **优先级／状态**：P1；未取得本子操作完整 dev 交付证据，需补实现/接入与验收。

- **触发**：活动312/389窗口与真实业务事实

- **效果与专属规则**：显示账号当前任务、事实、奖励及领取状态

- **存储与异常**：活动ID、版本、账号/角色归属、周期与领取回执采用本活动源实现；先核对真实进度与库存，失败保留源已成功前缀，重复及并发不多领。若本操作只查询，应证明不产生进度或资产。

- **验收**：按本条独立操作核对原请求、窗口/ACK/通知、进度文档、资产及重登显示；覆盖活动不可用、资格不足及相应周期重置。

- **C# 依据**：[GameServer.JourneyWindow.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.JourneyWindow.cs)

#### A-007 阿拉德流浪之旅Journey／击杀事实登记

- **最新验收状态（2026-12-29 暂停）**：仅独立组件或静态证据；真实入口/整项验收未闭环。

- **优先级／状态**：P1；未取得本子操作完整 dev 交付证据，需补实现/接入与验收。

- **触发**：活动312/389窗口与真实业务事实

- **效果与专属规则**：只记录原符合地图、怪物及运行条件的实际击杀

- **存储与异常**：活动ID、版本、账号/角色归属、周期与领取回执采用本活动源实现；先核对真实进度与库存，失败保留源已成功前缀，重复及并发不多领。若本操作只查询，应证明不产生进度或资产。

- **验收**：按本条独立操作核对原请求、窗口/ACK/通知、进度文档、资产及重登显示；覆盖活动不可用、资格不足及相应周期重置。

- **C# 依据**：[GameServer.JourneyWindow.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.JourneyWindow.cs)

#### A-008 阿拉德流浪之旅Journey／金币与物品事实登记

- **最新验收状态（2026-12-29 暂停）**：仅独立组件或静态证据；真实入口/整项验收未闭环。

- **优先级／状态**：P1；未取得本子操作完整 dev 交付证据，需补实现/接入与验收。

- **触发**：活动312/389窗口与真实业务事实

- **效果与专属规则**：在原资产提交后记录本次真实增量，已有凭据重读仅在源规定情况下产生事实

- **存储与异常**：活动ID、版本、账号/角色归属、周期与领取回执采用本活动源实现；先核对真实进度与库存，失败保留源已成功前缀，重复及并发不多领。若本操作只查询，应证明不产生进度或资产。

- **验收**：按本条独立操作核对原请求、窗口/ACK/通知、进度文档、资产及重登显示；覆盖活动不可用、资格不足及相应周期重置。

- **C# 依据**：[GameServer.JourneyWindow.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.JourneyWindow.cs)

#### A-009 阿拉德流浪之旅Journey／奖励领取

- **最新验收状态（2026-12-29 暂停）**：实际窄范围已验；整项其余场景未当然闭环。

- **优先级／状态**：P1；未取得本子操作完整 dev 交付证据，需补实现/接入与验收。

- **触发**：活动312/389窗口与真实业务事实

- **效果与专属规则**：按任务完成度、周期和回执发放奖励，不重复到账

- **存储与异常**：活动ID、版本、账号/角色归属、周期与领取回执采用本活动源实现；先核对真实进度与库存，失败保留源已成功前缀，重复及并发不多领。若本操作只查询，应证明不产生进度或资产。

- **验收**：按本条独立操作核对原请求、窗口/ACK/通知、进度文档、资产及重登显示；覆盖活动不可用、资格不足及相应周期重置。

- **C# 依据**：[GameServer.JourneyWindow.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.JourneyWindow.cs)

#### A-010 阿拉德流浪之旅Journey／文档失败重试

- **最新验收状态（2026-12-29 暂停）**：实际窄范围已验；整项其余场景未当然闭环。

- **优先级／状态**：P1；未取得本子操作完整 dev 交付证据，需补实现/接入与验收。

- **触发**：活动312/389窗口与真实业务事实

- **效果与专属规则**：资产已成功但Journey文档失败时保留原资产与ACK路径，后续按原回执重试

- **存储与异常**：活动ID、版本、账号/角色归属、周期与领取回执采用本活动源实现；先核对真实进度与库存，失败保留源已成功前缀，重复及并发不多领。若本操作只查询，应证明不产生进度或资产。

- **验收**：按本条独立操作核对原请求、窗口/ACK/通知、进度文档、资产及重登显示；覆盖活动不可用、资格不足及相应周期重置。

- **C# 依据**：[GameServer.JourneyWindow.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.JourneyWindow.cs)

#### A-011 阿拉德流浪之旅Journey／跨角色共享

- **最新验收状态（2026-12-29 暂停）**：实际窄范围已验；整项其余场景未当然闭环。

- **优先级／状态**：P1；未取得本子操作完整 dev 交付证据，需补实现/接入与验收。

- **触发**：活动312/389窗口与真实业务事实

- **效果与专属规则**：同账号角色读同一旅程账本，角色Shown缓存按源保存或清理

- **存储与异常**：活动ID、版本、账号/角色归属、周期与领取回执采用本活动源实现；先核对真实进度与库存，失败保留源已成功前缀，重复及并发不多领。若本操作只查询，应证明不产生进度或资产。

- **验收**：按本条独立操作核对原请求、窗口/ACK/通知、进度文档、资产及重登显示；覆盖活动不可用、资格不足及相应周期重置。

- **C# 依据**：[GameServer.JourneyWindow.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.JourneyWindow.cs)

### 6.3 阿拉德探险记战令

#### A-012 阿拉德探险记战令／战令任务页

- **最新验收状态（2026-12-29 暂停）**：仅独立组件或静态证据；真实入口/整项验收未闭环。

- **优先级／状态**：P1；未取得本子操作完整 dev 交付证据，需补实现/接入与验收。

- **触发**：C1767/1768/1772及战令商品

- **效果与专属规则**：展示当前战令版本的任务和日周进度

- **存储与异常**：活动ID、版本、账号/角色归属、周期与领取回执采用本活动源实现；先核对真实进度与库存，失败保留源已成功前缀，重复及并发不多领。若本操作只查询，应证明不产生进度或资产。

- **验收**：按本条独立操作核对原请求、窗口/ACK/通知、进度文档、资产及重登显示；覆盖活动不可用、资格不足及相应周期重置。

- **C# 依据**：[GameServer.BattlePass.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.BattlePass.cs)

#### A-013 阿拉德探险记战令／真实行为计进度

- **最新验收状态（2026-12-29 暂停）**：仅独立组件或静态证据；真实入口/整项验收未闭环。

- **优先级／状态**：P1；未取得本子操作完整 dev 交付证据，需补实现/接入与验收。

- **触发**：C1767/1768/1772及战令商品

- **效果与专属规则**：按源访问、击杀、消费、通关等事实登记，客户端查询不能增加进度

- **存储与异常**：活动ID、版本、账号/角色归属、周期与领取回执采用本活动源实现；先核对真实进度与库存，失败保留源已成功前缀，重复及并发不多领。若本操作只查询，应证明不产生进度或资产。

- **验收**：按本条独立操作核对原请求、窗口/ACK/通知、进度文档、资产及重登显示；覆盖活动不可用、资格不足及相应周期重置。

- **C# 依据**：[GameServer.BattlePass.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.BattlePass.cs)

#### A-014 阿拉德探险记战令／普通奖励领取

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；未取得本子操作完整 dev 交付证据，需补实现/接入与验收。

- **触发**：C1767/1768/1772及战令商品

- **效果与专属规则**：达成等级且未领时发对应普通轨奖励

- **存储与异常**：活动ID、版本、账号/角色归属、周期与领取回执采用本活动源实现；先核对真实进度与库存，失败保留源已成功前缀，重复及并发不多领。若本操作只查询，应证明不产生进度或资产。

- **验收**：按本条独立操作核对原请求、窗口/ACK/通知、进度文档、资产及重登显示；覆盖活动不可用、资格不足及相应周期重置。

- **C# 依据**：[GameServer.BattlePass.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.BattlePass.cs)

#### A-015 阿拉德探险记战令／付费轨奖励领取

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；未取得本子操作完整 dev 交付证据，需补实现/接入与验收。

- **触发**：C1767/1768/1772及战令商品

- **效果与专属规则**：校验原付费资格与等级后发专属奖励

- **存储与异常**：活动ID、版本、账号/角色归属、周期与领取回执采用本活动源实现；先核对真实进度与库存，失败保留源已成功前缀，重复及并发不多领。若本操作只查询，应证明不产生进度或资产。

- **验收**：按本条独立操作核对原请求、窗口/ACK/通知、进度文档、资产及重登显示；覆盖活动不可用、资格不足及相应周期重置。

- **C# 依据**：[GameServer.BattlePass.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.BattlePass.cs)

#### A-016 阿拉德探险记战令／战令购物篮

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；未取得本子操作完整 dev 交付证据，需补实现/接入与验收。

- **触发**：C1767/1768/1772及战令商品

- **效果与专属规则**：购买源支持的战令或相关商品并同步资格，价格不能由客户端决定

- **存储与异常**：活动ID、版本、账号/角色归属、周期与领取回执采用本活动源实现；先核对真实进度与库存，失败保留源已成功前缀，重复及并发不多领。若本操作只查询，应证明不产生进度或资产。

- **验收**：按本条独立操作核对原请求、窗口/ACK/通知、进度文档、资产及重登显示；覆盖活动不可用、资格不足及相应周期重置。

- **C# 依据**：[GameServer.BattlePass.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.BattlePass.cs)

#### A-017 阿拉德探险记战令／社区战令操作

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；未取得本子操作完整 dev 交付证据，需补实现/接入与验收。

- **触发**：C1767/1768/1772及战令商品

- **效果与专属规则**：按1772的源子操作返回或修改社区状态

- **存储与异常**：活动ID、版本、账号/角色归属、周期与领取回执采用本活动源实现；先核对真实进度与库存，失败保留源已成功前缀，重复及并发不多领。若本操作只查询，应证明不产生进度或资产。

- **验收**：按本条独立操作核对原请求、窗口/ACK/通知、进度文档、资产及重登显示；覆盖活动不可用、资格不足及相应周期重置。

- **C# 依据**：[GameServer.BattlePass.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.BattlePass.cs)

#### A-018 阿拉德探险记战令／跨周期迁移

- **最新验收状态（2026-12-29 暂停）**：仅独立组件或静态证据；真实入口/整项验收未闭环。

- **优先级／状态**：P1；未取得本子操作完整 dev 交付证据，需补实现/接入与验收。

- **触发**：C1767/1768/1772及战令商品

- **效果与专属规则**：新版本及日周变化只重置该周期字段，保留已发奖励凭据

- **存储与异常**：活动ID、版本、账号/角色归属、周期与领取回执采用本活动源实现；先核对真实进度与库存，失败保留源已成功前缀，重复及并发不多领。若本操作只查询，应证明不产生进度或资产。

- **验收**：按本条独立操作核对原请求、窗口/ACK/通知、进度文档、资产及重登显示；覆盖活动不可用、资格不足及相应周期重置。

- **C# 依据**：[GameServer.BattlePass.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.BattlePass.cs)

### 6.4 等级加速作战

#### A-019 等级加速作战／入口与推荐

- **最新验收状态（2026-12-29 暂停）**：实际窄范围已验；整项其余场景未当然闭环。

- **优先级／状态**：P1；未取得本子操作完整 dev 交付证据，需补实现/接入与验收。

- **触发**：368/851及C1593/1594

- **效果与专属规则**：按等级、前置及当前活动状态显示原加速目标

- **存储与异常**：活动ID、版本、账号/角色归属、周期与领取回执采用本活动源实现；先核对真实进度与库存，失败保留源已成功前缀，重复及并发不多领。若本操作只查询，应证明不产生进度或资产。

- **验收**：按本条独立操作核对原请求、窗口/ACK/通知、进度文档、资产及重登显示；覆盖活动不可用、资格不足及相应周期重置。

- **C# 依据**：[GameServer.LevelAccelerationEntry.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.LevelAccelerationEntry.cs)

#### A-020 等级加速作战／加速副本入场

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；未取得本子操作完整 dev 交付证据，需补实现/接入与验收。

- **触发**：368/851及C1593/1594

- **效果与专属规则**：校验地图资格与原次数资源，初始化本次加速运行

- **存储与异常**：活动ID、版本、账号/角色归属、周期与领取回执采用本活动源实现；先核对真实进度与库存，失败保留源已成功前缀，重复及并发不多领。若本操作只查询，应证明不产生进度或资产。

- **验收**：按本条独立操作核对原请求、窗口/ACK/通知、进度文档、资产及重登显示；覆盖活动不可用、资格不足及相应周期重置。

- **C# 依据**：[GameServer.LevelAccelerationEntry.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.LevelAccelerationEntry.cs)

#### A-021 等级加速作战／加速通关事实

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；未取得本子操作完整 dev 交付证据，需补实现/接入与验收。

- **触发**：368/851及C1593/1594

- **效果与专属规则**：根据真实入场及战斗结果保存进度，不从任意结算请求记数

- **存储与异常**：活动ID、版本、账号/角色归属、周期与领取回执采用本活动源实现；先核对真实进度与库存，失败保留源已成功前缀，重复及并发不多领。若本操作只查询，应证明不产生进度或资产。

- **验收**：按本条独立操作核对原请求、窗口/ACK/通知、进度文档、资产及重登显示；覆盖活动不可用、资格不足及相应周期重置。

- **C# 依据**：[GameServer.LevelAccelerationEntry.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.LevelAccelerationEntry.cs)

#### A-022 等级加速作战／任务奖励领取

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；未取得本子操作完整 dev 交付证据，需补实现/接入与验收。

- **触发**：368/851及C1593/1594

- **效果与专属规则**：按原等级与活动任务发放一次性奖励

- **存储与异常**：活动ID、版本、账号/角色归属、周期与领取回执采用本活动源实现；先核对真实进度与库存，失败保留源已成功前缀，重复及并发不多领。若本操作只查询，应证明不产生进度或资产。

- **验收**：按本条独立操作核对原请求、窗口/ACK/通知、进度文档、资产及重登显示；覆盖活动不可用、资格不足及相应周期重置。

- **C# 依据**：[GameServer.LevelAccelerationEntry.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.LevelAccelerationEntry.cs)

#### A-023 等级加速作战／旧角色与新周期处理

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；未取得本子操作完整 dev 交付证据，需补实现/接入与验收。

- **触发**：368/851及C1593/1594

- **效果与专属规则**：保留源对既有角色、未来周期和已领奖记录的差异

- **存储与异常**：活动ID、版本、账号/角色归属、周期与领取回执采用本活动源实现；先核对真实进度与库存，失败保留源已成功前缀，重复及并发不多领。若本操作只查询，应证明不产生进度或资产。

- **验收**：按本条独立操作核对原请求、窗口/ACK/通知、进度文档、资产及重登显示；覆盖活动不可用、资格不足及相应周期重置。

- **C# 依据**：[GameServer.LevelAccelerationEntry.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.LevelAccelerationEntry.cs)

### 6.5 合金战士初上阵

#### A-024 合金战士初上阵／活动状态与资格

- **最新验收状态（2026-12-30 #562）**：实际窄范围已验；A024 #562 原版与原生在实际已认证、已就绪的同一生成普通本人角色，现有合法隔离 master+only320 配置，实际 C1715 本人 N1340 原版未领取状态，关闭/重新开启/重选补发及同日抑制，原生7次就绪心跳、2次精确状态、5次无响应，原账户日回执缺失且无玩家物理写入、无通用 N108 扩展。原版与原生两个独立实际专项 [52689759626](https://github.com/panliming666/dof100-rust/actions/runs/52689759626)/job163063465736、job163064123657 全绿。open→narrow；仅当前本人状态读，不含一般活动可见/资格、领取、邮件/礼品/药剂或其他来源，未验收完整活动。

- **优先级／状态**：P1；未取得本子操作完整 dev 交付证据，需补实现/接入与验收。

- **触发**：活动320及其请求

- **效果与专属规则**：展示源适用角色和阶段奖励

- **存储与异常**：活动ID、版本、账号/角色归属、周期与领取回执采用本活动源实现；先核对真实进度与库存，失败保留源已成功前缀，重复及并发不多领。若本操作只查询，应证明不产生进度或资产。

- **验收**：按本条独立操作核对原请求、窗口/ACK/通知、进度文档、资产及重登显示；覆盖活动不可用、资格不足及相应周期重置。

- **C# 依据**：[GameServer.AssaultGift.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.AssaultGift.cs)

#### A-025 合金战士初上阵／领取成长礼包

- **最新验收状态（2026-12-29 暂停）**：实际窄范围已验；整项其余场景未当然闭环。

- **优先级／状态**：P1；未取得本子操作完整 dev 交付证据，需补实现/接入与验收。

- **触发**：活动320及其请求

- **效果与专属规则**：按原职业等级和阶段限制发放礼包并保存领取凭据

- **存储与异常**：活动ID、版本、账号/角色归属、周期与领取回执采用本活动源实现；先核对真实进度与库存，失败保留源已成功前缀，重复及并发不多领。若本操作只查询，应证明不产生进度或资产。

- **验收**：按本条独立操作核对原请求、窗口/ACK/通知、进度文档、资产及重登显示；覆盖活动不可用、资格不足及相应周期重置。

- **C# 依据**：[GameServer.AssaultGift.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.AssaultGift.cs)

#### A-026 合金战士初上阵／购物或道具入口分流

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；未取得本子操作完整 dev 交付证据，需补实现/接入与验收。

- **触发**：活动320及其请求

- **效果与专属规则**：窗口、物品与购物篮分别使用原触发，不串用已领状态

- **存储与异常**：活动ID、版本、账号/角色归属、周期与领取回执采用本活动源实现；先核对真实进度与库存，失败保留源已成功前缀，重复及并发不多领。若本操作只查询，应证明不产生进度或资产。

- **验收**：按本条独立操作核对原请求、窗口/ACK/通知、进度文档、资产及重登显示；覆盖活动不可用、资格不足及相应周期重置。

- **C# 依据**：[GameServer.AssaultGift.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.AssaultGift.cs)

#### A-027 合金战士初上阵／跨角色限制

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；未取得本子操作完整 dev 交付证据，需补实现/接入与验收。

- **触发**：活动320及其请求

- **效果与专属规则**：按源账号或角色领取范围隔离，多次切角不重复领取

- **存储与异常**：活动ID、版本、账号/角色归属、周期与领取回执采用本活动源实现；先核对真实进度与库存，失败保留源已成功前缀，重复及并发不多领。若本操作只查询，应证明不产生进度或资产。

- **验收**：按本条独立操作核对原请求、窗口/ACK/通知、进度文档、资产及重登显示；覆盖活动不可用、资格不足及相应周期重置。

- **C# 依据**：[GameServer.AssaultGift.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.AssaultGift.cs)

### 6.6 刃影之歌

#### A-028 刃影之歌／专属角色资格

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；未取得本子操作完整 dev 交付证据，需补实现/接入与验收。

- **触发**：活动2107及特殊职业链

- **效果与专属规则**：按源职业、任务和活动状态限制入口

- **存储与异常**：活动ID、版本、账号/角色归属、周期与领取回执采用本活动源实现；先核对真实进度与库存，失败保留源已成功前缀，重复及并发不多领。若本操作只查询，应证明不产生进度或资产。

- **验收**：按本条独立操作核对原请求、窗口/ACK/通知、进度文档、资产及重登显示；覆盖活动不可用、资格不足及相应周期重置。

- **C# 依据**：[GameServer.BladeSong.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.BladeSong.cs)

#### A-029 刃影之歌／剧情与等级进度

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；未取得本子操作完整 dev 交付证据，需补实现/接入与验收。

- **触发**：活动2107及特殊职业链

- **效果与专属规则**：持久化刃影专属任务、地图和阶段

- **存储与异常**：活动ID、版本、账号/角色归属、周期与领取回执采用本活动源实现；先核对真实进度与库存，失败保留源已成功前缀，重复及并发不多领。若本操作只查询，应证明不产生进度或资产。

- **验收**：按本条独立操作核对原请求、窗口/ACK/通知、进度文档、资产及重登显示；覆盖活动不可用、资格不足及相应周期重置。

- **C# 依据**：[GameServer.BladeSong.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.BladeSong.cs)

#### A-030 刃影之歌／成长奖励

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；未取得本子操作完整 dev 交付证据，需补实现/接入与验收。

- **触发**：活动2107及特殊职业链

- **效果与专属规则**：满足阶段后发原奖励并保存凭据

- **存储与异常**：活动ID、版本、账号/角色归属、周期与领取回执采用本活动源实现；先核对真实进度与库存，失败保留源已成功前缀，重复及并发不多领。若本操作只查询，应证明不产生进度或资产。

- **验收**：按本条独立操作核对原请求、窗口/ACK/通知、进度文档、资产及重登显示；覆盖活动不可用、资格不足及相应周期重置。

- **C# 依据**：[GameServer.BladeSong.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.BladeSong.cs)

#### A-031 刃影之歌／专属商店

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；未取得本子操作完整 dev 交付证据，需补实现/接入与验收。

- **触发**：活动2107及特殊职业链

- **效果与专属规则**：按刃影货币、限购和商品目录兑换

- **存储与异常**：活动ID、版本、账号/角色归属、周期与领取回执采用本活动源实现；先核对真实进度与库存，失败保留源已成功前缀，重复及并发不多领。若本操作只查询，应证明不产生进度或资产。

- **验收**：按本条独立操作核对原请求、窗口/ACK/通知、进度文档、资产及重登显示；覆盖活动不可用、资格不足及相应周期重置。

- **C# 依据**：[GameServer.BladeSong.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.BladeSong.cs)

#### A-032 刃影之歌／选角与删除兼容

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；未取得本子操作完整 dev 交付证据，需补实现/接入与验收。

- **触发**：活动2107及特殊职业链

- **效果与专属规则**：按源特殊角色转换、选择和删除约束维护账号状态

- **存储与异常**：活动ID、版本、账号/角色归属、周期与领取回执采用本活动源实现；先核对真实进度与库存，失败保留源已成功前缀，重复及并发不多领。若本操作只查询，应证明不产生进度或资产。

- **验收**：按本条独立操作核对原请求、窗口/ACK/通知、进度文档、资产及重登显示；覆盖活动不可用、资格不足及相应周期重置。

- **C# 依据**：[GameServer.BladeSong.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.BladeSong.cs)

### 6.7 累计签到

#### A-033 累计签到／签到页

- **最新验收状态（2026-12-29 暂停）**：实际窄范围已验；整项其余场景未当然闭环。

- **优先级／状态**：P1；未取得本子操作完整 dev 交付证据，需补实现/接入与验收。

- **触发**：活动2208及原签到窗口

- **效果与专属规则**：显示本期每日与累计签到状态和可领奖档位

- **存储与异常**：活动ID、版本、账号/角色归属、周期与领取回执采用本活动源实现；先核对真实进度与库存，失败保留源已成功前缀，重复及并发不多领。若本操作只查询，应证明不产生进度或资产。

- **验收**：按本条独立操作核对原请求、窗口/ACK/通知、进度文档、资产及重登显示；覆盖活动不可用、资格不足及相应周期重置。

- **C# 依据**：[Activities03/GameServer.WeekAttendance.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/Activities03/GameServer.WeekAttendance.cs)

#### A-034 累计签到／当日签到

- **最新验收状态（2026-12-29 暂停）**：实际窄范围已验；整项其余场景未当然闭环。

- **优先级／状态**：P1；未取得本子操作完整 dev 交付证据，需补实现/接入与验收。

- **触发**：活动2208及原签到窗口

- **效果与专属规则**：按源服务日登记一次签到事实

- **存储与异常**：活动ID、版本、账号/角色归属、周期与领取回执采用本活动源实现；先核对真实进度与库存，失败保留源已成功前缀，重复及并发不多领。若本操作只查询，应证明不产生进度或资产。

- **验收**：按本条独立操作核对原请求、窗口/ACK/通知、进度文档、资产及重登显示；覆盖活动不可用、资格不足及相应周期重置。

- **C# 依据**：[Activities03/GameServer.WeekAttendance.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/Activities03/GameServer.WeekAttendance.cs)

#### A-035 累计签到／累计奖励领取

- **最新验收状态（2026-12-29 暂停）**：实际窄范围已验；整项其余场景未当然闭环。

- **优先级／状态**：P1；未取得本子操作完整 dev 交付证据，需补实现/接入与验收。

- **触发**：活动2208及原签到窗口

- **效果与专属规则**：按原累计天数、档位和回执给奖

- **存储与异常**：活动ID、版本、账号/角色归属、周期与领取回执采用本活动源实现；先核对真实进度与库存，失败保留源已成功前缀，重复及并发不多领。若本操作只查询，应证明不产生进度或资产。

- **验收**：按本条独立操作核对原请求、窗口/ACK/通知、进度文档、资产及重登显示；覆盖活动不可用、资格不足及相应周期重置。

- **C# 依据**：[Activities03/GameServer.WeekAttendance.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/Activities03/GameServer.WeekAttendance.cs)

#### A-036 累计签到／补签或历史期读取

- **最新验收状态（2026-12-29 暂停）**：实际窄范围已验；整项其余场景未当然闭环。

- **优先级／状态**：P1；未取得本子操作完整 dev 交付证据，需补实现/接入与验收。

- **触发**：活动2208及原签到窗口

- **效果与专属规则**：仅实现源已提供的补签或历史卡规则，不虚构额外资格

- **存储与异常**：活动ID、版本、账号/角色归属、周期与领取回执采用本活动源实现；先核对真实进度与库存，失败保留源已成功前缀，重复及并发不多领。若本操作只查询，应证明不产生进度或资产。

- **验收**：按本条独立操作核对原请求、窗口/ACK/通知、进度文档、资产及重登显示；覆盖活动不可用、资格不足及相应周期重置。

- **C# 依据**：[Activities03/GameServer.WeekAttendance.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/Activities03/GameServer.WeekAttendance.cs)

#### A-037 累计签到／跨周周期处理

- **最新验收状态（2026-12-29 暂停）**：实际窄范围已验；整项其余场景未当然闭环。

- **优先级／状态**：P1；未取得本子操作完整 dev 交付证据，需补实现/接入与验收。

- **触发**：活动2208及原签到窗口

- **效果与专属规则**：按源卡片周号重置相应字段并保留已投递邮件凭据

- **存储与异常**：活动ID、版本、账号/角色归属、周期与领取回执采用本活动源实现；先核对真实进度与库存，失败保留源已成功前缀，重复及并发不多领。若本操作只查询，应证明不产生进度或资产。

- **验收**：按本条独立操作核对原请求、窗口/ACK/通知、进度文档、资产及重登显示；覆盖活动不可用、资格不足及相应周期重置。

- **C# 依据**：[Activities03/GameServer.WeekAttendance.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/Activities03/GameServer.WeekAttendance.cs)

### 6.8 累计在线得好礼

#### A-038 累计在线得好礼／在线时间累计

- **最新验收状态（2026-12-29 暂停）**：历史专项失败；截至暂停未记录新的完整通过证据。

- **优先级／状态**：P1；未取得本子操作完整 dev 交付证据，需补实现/接入与验收。

- **触发**：在线计时及活动窗口

- **效果与专属规则**：只累计源允许场景和本角色的在线时间，断线不虚构在线

- **存储与异常**：活动ID、版本、账号/角色归属、周期与领取回执采用本活动源实现；先核对真实进度与库存，失败保留源已成功前缀，重复及并发不多领。若本操作只查询，应证明不产生进度或资产。

- **验收**：按本条独立操作核对原请求、窗口/ACK/通知、进度文档、资产及重登显示；覆盖活动不可用、资格不足及相应周期重置。

- **C# 依据**：[Activities03/GameServer.HoneyTime.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/Activities03/GameServer.HoneyTime.cs)

#### A-039 累计在线得好礼／在线奖励进度展示

- **最新验收状态（2026-12-29 暂停）**：历史专项失败；截至暂停未记录新的完整通过证据。

- **优先级／状态**：P1；未取得本子操作完整 dev 交付证据，需补实现/接入与验收。

- **触发**：在线计时及活动窗口

- **效果与专属规则**：按原分钟或毫秒阈值刷新档位及可领标记

- **存储与异常**：活动ID、版本、账号/角色归属、周期与领取回执采用本活动源实现；先核对真实进度与库存，失败保留源已成功前缀，重复及并发不多领。若本操作只查询，应证明不产生进度或资产。

- **验收**：按本条独立操作核对原请求、窗口/ACK/通知、进度文档、资产及重登显示；覆盖活动不可用、资格不足及相应周期重置。

- **C# 依据**：[Activities03/GameServer.HoneyTime.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/Activities03/GameServer.HoneyTime.cs)

#### A-040 累计在线得好礼／日奖励领取

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；未取得本子操作完整 dev 交付证据，需补实现/接入与验收。

- **触发**：在线计时及活动窗口

- **效果与专属规则**：按当前服务日和已领取档位发放原奖励

- **存储与异常**：活动ID、版本、账号/角色归属、周期与领取回执采用本活动源实现；先核对真实进度与库存，失败保留源已成功前缀，重复及并发不多领。若本操作只查询，应证明不产生进度或资产。

- **验收**：按本条独立操作核对原请求、窗口/ACK/通知、进度文档、资产及重登显示；覆盖活动不可用、资格不足及相应周期重置。

- **C# 依据**：[Activities03/GameServer.HoneyTime.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/Activities03/GameServer.HoneyTime.cs)

#### A-041 累计在线得好礼／活动期累计奖励

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；未取得本子操作完整 dev 交付证据，需补实现/接入与验收。

- **触发**：在线计时及活动窗口

- **效果与专属规则**：区分每日和整期累计档位，不相互覆盖

- **存储与异常**：活动ID、版本、账号/角色归属、周期与领取回执采用本活动源实现；先核对真实进度与库存，失败保留源已成功前缀，重复及并发不多领。若本操作只查询，应证明不产生进度或资产。

- **验收**：按本条独立操作核对原请求、窗口/ACK/通知、进度文档、资产及重登显示；覆盖活动不可用、资格不足及相应周期重置。

- **C# 依据**：[Activities03/GameServer.HoneyTime.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/Activities03/GameServer.HoneyTime.cs)

#### A-042 累计在线得好礼／离线及重登恢复

- **最新验收状态（2026-12-29 暂停）**：历史专项失败；截至暂停未记录新的完整通过证据。

- **优先级／状态**：P1；未取得本子操作完整 dev 交付证据，需补实现/接入与验收。

- **触发**：在线计时及活动窗口

- **效果与专属规则**：保存原累计和投递记录，定时刷新不重复寄信

- **存储与异常**：活动ID、版本、账号/角色归属、周期与领取回执采用本活动源实现；先核对真实进度与库存，失败保留源已成功前缀，重复及并发不多领。若本操作只查询，应证明不产生进度或资产。

- **验收**：按本条独立操作核对原请求、窗口/ACK/通知、进度文档、资产及重登显示；覆盖活动不可用、资格不足及相应周期重置。

- **C# 依据**：[Activities03/GameServer.HoneyTime.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/Activities03/GameServer.HoneyTime.cs)

### 6.9 消暑果汁机

#### A-043 消暑果汁机／制作资格与材料

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；未取得本子操作完整 dev 交付证据，需补实现/接入与验收。

- **触发**：活动2347及果汁制作

- **效果与专属规则**：按原机器开放、角色和配方检查材料

- **存储与异常**：活动ID、版本、账号/角色归属、周期与领取回执采用本活动源实现；先核对真实进度与库存，失败保留源已成功前缀，重复及并发不多领。若本操作只查询，应证明不产生进度或资产。

- **验收**：按本条独立操作核对原请求、窗口/ACK/通知、进度文档、资产及重登显示；覆盖活动不可用、资格不足及相应周期重置。

- **C# 依据**：[Activities03/GameServer.SummerJuice03.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/Activities03/GameServer.SummerJuice03.cs)

#### A-044 消暑果汁机／制作果汁

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；未取得本子操作完整 dev 交付证据，需补实现/接入与验收。

- **触发**：活动2347及果汁制作

- **效果与专属规则**：消费原材料并生成正确果汁或活动结果

- **存储与异常**：活动ID、版本、账号/角色归属、周期与领取回执采用本活动源实现；先核对真实进度与库存，失败保留源已成功前缀，重复及并发不多领。若本操作只查询，应证明不产生进度或资产。

- **验收**：按本条独立操作核对原请求、窗口/ACK/通知、进度文档、资产及重登显示；覆盖活动不可用、资格不足及相应周期重置。

- **C# 依据**：[Activities03/GameServer.SummerJuice03.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/Activities03/GameServer.SummerJuice03.cs)

#### A-045 消暑果汁机／使用果汁

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；未取得本子操作完整 dev 交付证据，需补实现/接入与验收。

- **触发**：活动2347及果汁制作

- **效果与专属规则**：按原持续时间与效果应用果汁，不当作永久属性

- **存储与异常**：活动ID、版本、账号/角色归属、周期与领取回执采用本活动源实现；先核对真实进度与库存，失败保留源已成功前缀，重复及并发不多领。若本操作只查询，应证明不产生进度或资产。

- **验收**：按本条独立操作核对原请求、窗口/ACK/通知、进度文档、资产及重登显示；覆盖活动不可用、资格不足及相应周期重置。

- **C# 依据**：[Activities03/GameServer.SummerJuice03.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/Activities03/GameServer.SummerJuice03.cs)

#### A-046 消暑果汁机／在线材料投递

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；未取得本子操作完整 dev 交付证据，需补实现/接入与验收。

- **触发**：活动2347及果汁制作

- **效果与专属规则**：源要求的在线福利材料通过原邮箱队列交付并去重

- **存储与异常**：活动ID、版本、账号/角色归属、周期与领取回执采用本活动源实现；先核对真实进度与库存，失败保留源已成功前缀，重复及并发不多领。若本操作只查询，应证明不产生进度或资产。

- **验收**：按本条独立操作核对原请求、窗口/ACK/通知、进度文档、资产及重登显示；覆盖活动不可用、资格不足及相应周期重置。

- **C# 依据**：[Activities03/GameServer.SummerJuice03.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/Activities03/GameServer.SummerJuice03.cs)

### 6.10 骑士大竞猜

#### A-047 骑士大竞猜／赛事预告

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；未取得本子操作完整 dev 交付证据，需补实现/接入与验收。

- **触发**：活动2365竞猜窗口

- **效果与专属规则**：显示原比赛轮次、开赛和截止时间，预告不替代首次开窗

- **存储与异常**：活动ID、版本、账号/角色归属、周期与领取回执采用本活动源实现；先核对真实进度与库存，失败保留源已成功前缀，重复及并发不多领。若本操作只查询，应证明不产生进度或资产。

- **验收**：按本条独立操作核对原请求、窗口/ACK/通知、进度文档、资产及重登显示；覆盖活动不可用、资格不足及相应周期重置。

- **C# 依据**：[Activities03/GameServer.JoustWindow03.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/Activities03/GameServer.JoustWindow03.cs)

#### A-048 骑士大竞猜／选择竞猜与投入

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；未取得本子操作完整 dev 交付证据，需补实现/接入与验收。

- **触发**：活动2365竞猜窗口

- **效果与专属规则**：在原开放窗口校验选项和投入资源后保存本账号竞猜

- **存储与异常**：活动ID、版本、账号/角色归属、周期与领取回执采用本活动源实现；先核对真实进度与库存，失败保留源已成功前缀，重复及并发不多领。若本操作只查询，应证明不产生进度或资产。

- **验收**：按本条独立操作核对原请求、窗口/ACK/通知、进度文档、资产及重登显示；覆盖活动不可用、资格不足及相应周期重置。

- **C# 依据**：[Activities03/GameServer.JoustWindow03.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/Activities03/GameServer.JoustWindow03.cs)

#### A-049 骑士大竞猜／比赛过程与倒计时

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；未取得本子操作完整 dev 交付证据，需补实现/接入与验收。

- **触发**：活动2365竞猜窗口

- **效果与专属规则**：按源时钟更新当前状态，不从客户端回传决定胜负

- **存储与异常**：活动ID、版本、账号/角色归属、周期与领取回执采用本活动源实现；先核对真实进度与库存，失败保留源已成功前缀，重复及并发不多领。若本操作只查询，应证明不产生进度或资产。

- **验收**：按本条独立操作核对原请求、窗口/ACK/通知、进度文档、资产及重登显示；覆盖活动不可用、资格不足及相应周期重置。

- **C# 依据**：[Activities03/GameServer.JoustWindow03.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/Activities03/GameServer.JoustWindow03.cs)

#### A-050 骑士大竞猜／结算和领取

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；未取得本子操作完整 dev 交付证据，需补实现/接入与验收。

- **触发**：活动2365竞猜窗口

- **效果与专属规则**：按实际赛事结果、投入及凭据计算并交付奖励

- **存储与异常**：活动ID、版本、账号/角色归属、周期与领取回执采用本活动源实现；先核对真实进度与库存，失败保留源已成功前缀，重复及并发不多领。若本操作只查询，应证明不产生进度或资产。

- **验收**：按本条独立操作核对原请求、窗口/ACK/通知、进度文档、资产及重登显示；覆盖活动不可用、资格不足及相应周期重置。

- **C# 依据**：[Activities03/GameServer.JoustWindow03.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/Activities03/GameServer.JoustWindow03.cs)

#### A-051 骑士大竞猜／赛事历史

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；未取得本子操作完整 dev 交付证据，需补实现/接入与验收。

- **触发**：活动2365竞猜窗口

- **效果与专属规则**：显示原允许的历史期和结果

- **存储与异常**：活动ID、版本、账号/角色归属、周期与领取回执采用本活动源实现；先核对真实进度与库存，失败保留源已成功前缀，重复及并发不多领。若本操作只查询，应证明不产生进度或资产。

- **验收**：按本条独立操作核对原请求、窗口/ACK/通知、进度文档、资产及重登显示；覆盖活动不可用、资格不足及相应周期重置。

- **C# 依据**：[Activities03/GameServer.JoustWindow03.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/Activities03/GameServer.JoustWindow03.cs)

#### A-052 骑士大竞猜／骑士狩猎掉落

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；未取得本子操作完整 dev 交付证据，需补实现/接入与验收。

- **触发**：活动2365竞猜窗口

- **效果与专属规则**：只在原符合条件地图与目标击杀时记录专用材料

- **存储与异常**：活动ID、版本、账号/角色归属、周期与领取回执采用本活动源实现；先核对真实进度与库存，失败保留源已成功前缀，重复及并发不多领。若本操作只查询，应证明不产生进度或资产。

- **验收**：按本条独立操作核对原请求、窗口/ACK/通知、进度文档、资产及重登显示；覆盖活动不可用、资格不足及相应周期重置。

- **C# 依据**：[Activities03/GameServer.JoustWindow03.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/Activities03/GameServer.JoustWindow03.cs)

#### A-053 骑士大竞猜／竞猜补给道具

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；未取得本子操作完整 dev 交付证据，需补实现/接入与验收。

- **触发**：活动2365竞猜窗口

- **效果与专属规则**：使用原补给材料并保持库存与竞猜规则

- **存储与异常**：活动ID、版本、账号/角色归属、周期与领取回执采用本活动源实现；先核对真实进度与库存，失败保留源已成功前缀，重复及并发不多领。若本操作只查询，应证明不产生进度或资产。

- **验收**：按本条独立操作核对原请求、窗口/ACK/通知、进度文档、资产及重登显示；覆盖活动不可用、资格不足及相应周期重置。

- **C# 依据**：[Activities03/GameServer.JoustWindow03.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/Activities03/GameServer.JoustWindow03.cs)

#### A-054 骑士大竞猜／关闭与重登

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；未取得本子操作完整 dev 交付证据，需补实现/接入与验收。

- **触发**：活动2365竞猜窗口

- **效果与专属规则**：关闭窗口或断线不丢失合法竞猜，过期轮次按源结算一次

- **存储与异常**：活动ID、版本、账号/角色归属、周期与领取回执采用本活动源实现；先核对真实进度与库存，失败保留源已成功前缀，重复及并发不多领。若本操作只查询，应证明不产生进度或资产。

- **验收**：按本条独立操作核对原请求、窗口/ACK/通知、进度文档、资产及重登显示；覆盖活动不可用、资格不足及相应周期重置。

- **C# 依据**：[Activities03/GameServer.JoustWindow03.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/Activities03/GameServer.JoustWindow03.cs)

### 6.11 赛丽亚的花篮

#### A-055 赛丽亚的花篮／任务页

- **最新验收状态（2026-12-30 六路恢复批）**：仅组件/静态证据；未证明真实宿主、持久状态或客户端完整响应。

- **优先级／状态**：P1；未取得本子操作完整 dev 交付证据，需补实现/接入与验收。

- **触发**：活动2370及任务窗口

- **效果与专属规则**：显示原花篮任务、当天和累计完成状态

- **存储与异常**：活动ID、版本、账号/角色归属、周期与领取回执采用本活动源实现；先核对真实进度与库存，失败保留源已成功前缀，重复及并发不多领。若本操作只查询，应证明不产生进度或资产。

- **验收**：按本条独立操作核对原请求、窗口/ACK/通知、进度文档、资产及重登显示；覆盖活动不可用、资格不足及相应周期重置。

- **C# 依据**：[Activities03/GameServer.FlowerAttendance.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/Activities03/GameServer.FlowerAttendance.cs)

#### A-056 赛丽亚的花篮／任务事实累积

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；未取得本子操作完整 dev 交付证据，需补实现/接入与验收。

- **触发**：活动2370及任务窗口

- **效果与专属规则**：由原有效通关或互动事实累计，不直接采信客户端完成数

- **存储与异常**：活动ID、版本、账号/角色归属、周期与领取回执采用本活动源实现；先核对真实进度与库存，失败保留源已成功前缀，重复及并发不多领。若本操作只查询，应证明不产生进度或资产。

- **验收**：按本条独立操作核对原请求、窗口/ACK/通知、进度文档、资产及重登显示；覆盖活动不可用、资格不足及相应周期重置。

- **C# 依据**：[Activities03/GameServer.FlowerAttendance.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/Activities03/GameServer.FlowerAttendance.cs)

#### A-057 赛丽亚的花篮／每日奖励领取

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；未取得本子操作完整 dev 交付证据，需补实现/接入与验收。

- **触发**：活动2370及任务窗口

- **效果与专属规则**：校验日任务与领取人限制并发原奖励

- **存储与异常**：活动ID、版本、账号/角色归属、周期与领取回执采用本活动源实现；先核对真实进度与库存，失败保留源已成功前缀，重复及并发不多领。若本操作只查询，应证明不产生进度或资产。

- **验收**：按本条独立操作核对原请求、窗口/ACK/通知、进度文档、资产及重登显示；覆盖活动不可用、资格不足及相应周期重置。

- **C# 依据**：[Activities03/GameServer.FlowerAttendance.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/Activities03/GameServer.FlowerAttendance.cs)

#### A-058 赛丽亚的花篮／花束及累计奖励

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；未取得本子操作完整 dev 交付证据，需补实现/接入与验收。

- **触发**：活动2370及任务窗口

- **效果与专属规则**：按原花束消耗、收件角色或档位规则交付

- **存储与异常**：活动ID、版本、账号/角色归属、周期与领取回执采用本活动源实现；先核对真实进度与库存，失败保留源已成功前缀，重复及并发不多领。若本操作只查询，应证明不产生进度或资产。

- **验收**：按本条独立操作核对原请求、窗口/ACK/通知、进度文档、资产及重登显示；覆盖活动不可用、资格不足及相应周期重置。

- **C# 依据**：[Activities03/GameServer.FlowerAttendance.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/Activities03/GameServer.FlowerAttendance.cs)

#### A-059 赛丽亚的花篮／跨日

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；未取得本子操作完整 dev 交付证据，需补实现/接入与验收。

- **触发**：活动2370及任务窗口

- **效果与专属规则**：仅重置原日字段，保留整期和已领取记录

- **存储与异常**：活动ID、版本、账号/角色归属、周期与领取回执采用本活动源实现；先核对真实进度与库存，失败保留源已成功前缀，重复及并发不多领。若本操作只查询，应证明不产生进度或资产。

- **验收**：按本条独立操作核对原请求、窗口/ACK/通知、进度文档、资产及重登显示；覆盖活动不可用、资格不足及相应周期重置。

- **C# 依据**：[Activities03/GameServer.FlowerAttendance.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/Activities03/GameServer.FlowerAttendance.cs)

### 6.12 黄金之沙神秘之瞳

#### A-060 黄金之沙神秘之瞳／活动面板

- **最新验收状态（2026-12-30）**：仍未闭环；原版 #545 真源普通本人隔离活动面板 N1565，只读、关闭/启用/重新关闭验证，不计 Rust 范围。

- **优先级／状态**：P1；未取得本子操作完整 dev 交付证据，需补实现/接入与验收。

- **触发**：GoldenDust.Event及C1443

- **效果与专属规则**：展示沙尘、祈愿和本日可用次数

- **存储与异常**：活动ID、版本、账号/角色归属、周期与领取回执采用本活动源实现；先核对真实进度与库存，失败保留源已成功前缀，重复及并发不多领。若本操作只查询，应证明不产生进度或资产。

- **验收**：按本条独立操作核对原请求、窗口/ACK/通知、进度文档、资产及重登显示；覆盖活动不可用、资格不足及相应周期重置。

- **C# 依据**：[Activities03/GameServer.GoldenDust.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/Activities03/GameServer.GoldenDust.cs)

#### A-061 黄金之沙神秘之瞳／合法战斗掉落

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；未取得本子操作完整 dev 交付证据，需补实现/接入与验收。

- **触发**：GoldenDust.Event及C1443

- **效果与专属规则**：在原DustRun和目标范围生成有效活动掉落

- **存储与异常**：活动ID、版本、账号/角色归属、周期与领取回执采用本活动源实现；先核对真实进度与库存，失败保留源已成功前缀，重复及并发不多领。若本操作只查询，应证明不产生进度或资产。

- **验收**：按本条独立操作核对原请求、窗口/ACK/通知、进度文档、资产及重登显示；覆盖活动不可用、资格不足及相应周期重置。

- **C# 依据**：[Activities03/GameServer.GoldenDust.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/Activities03/GameServer.GoldenDust.cs)

#### A-062 黄金之沙神秘之瞳／领取或拾取沙尘

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；未取得本子操作完整 dev 交付证据，需补实现/接入与验收。

- **触发**：GoldenDust.Event及C1443

- **效果与专属规则**：校验本次掉落、目标和凭据后记入正确账本

- **存储与异常**：活动ID、版本、账号/角色归属、周期与领取回执采用本活动源实现；先核对真实进度与库存，失败保留源已成功前缀，重复及并发不多领。若本操作只查询，应证明不产生进度或资产。

- **验收**：按本条独立操作核对原请求、窗口/ACK/通知、进度文档、资产及重登显示；覆盖活动不可用、资格不足及相应周期重置。

- **C# 依据**：[Activities03/GameServer.GoldenDust.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/Activities03/GameServer.GoldenDust.cs)

#### A-063 黄金之沙神秘之瞳／祈愿

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；未取得本子操作完整 dev 交付证据，需补实现/接入与验收。

- **触发**：GoldenDust.Event及C1443

- **效果与专属规则**：按原消耗和随机规则生成结果并刷新进度

- **存储与异常**：活动ID、版本、账号/角色归属、周期与领取回执采用本活动源实现；先核对真实进度与库存，失败保留源已成功前缀，重复及并发不多领。若本操作只查询，应证明不产生进度或资产。

- **验收**：按本条独立操作核对原请求、窗口/ACK/通知、进度文档、资产及重登显示；覆盖活动不可用、资格不足及相应周期重置。

- **C# 依据**：[Activities03/GameServer.GoldenDust.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/Activities03/GameServer.GoldenDust.cs)

#### A-064 黄金之沙神秘之瞳／活动商店购买

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；未取得本子操作完整 dev 交付证据，需补实现/接入与验收。

- **触发**：GoldenDust.Event及C1443

- **效果与专属规则**：按原沙尘价格、次数和商品限制扣除及发货

- **存储与异常**：活动ID、版本、账号/角色归属、周期与领取回执采用本活动源实现；先核对真实进度与库存，失败保留源已成功前缀，重复及并发不多领。若本操作只查询，应证明不产生进度或资产。

- **验收**：按本条独立操作核对原请求、窗口/ACK/通知、进度文档、资产及重登显示；覆盖活动不可用、资格不足及相应周期重置。

- **C# 依据**：[Activities03/GameServer.GoldenDust.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/Activities03/GameServer.GoldenDust.cs)

#### A-065 黄金之沙神秘之瞳／日切与重试

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；未取得本子操作完整 dev 交付证据，需补实现/接入与验收。

- **触发**：GoldenDust.Event及C1443

- **效果与专属规则**：原当日和本期记录分别处理，已成功资产在文档失败后不回滚成另一结果

- **存储与异常**：活动ID、版本、账号/角色归属、周期与领取回执采用本活动源实现；先核对真实进度与库存，失败保留源已成功前缀，重复及并发不多领。若本操作只查询，应证明不产生进度或资产。

- **验收**：按本条独立操作核对原请求、窗口/ACK/通知、进度文档、资产及重登显示；覆盖活动不可用、资格不足及相应周期重置。

- **C# 依据**：[Activities03/GameServer.GoldenDust.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/Activities03/GameServer.GoldenDust.cs)

### 6.13 袖珍罐碎片不要扔

#### A-066 袖珍罐碎片不要扔／碎片掉落

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；未取得本子操作完整 dev 交付证据，需补实现/接入与验收。

- **触发**：活动143及罐子碎片

- **效果与专属规则**：只从源支持地图及怪物生成原掉落

- **存储与异常**：活动ID、版本、账号/角色归属、周期与领取回执采用本活动源实现；先核对真实进度与库存，失败保留源已成功前缀，重复及并发不多领。若本操作只查询，应证明不产生进度或资产。

- **验收**：按本条独立操作核对原请求、窗口/ACK/通知、进度文档、资产及重登显示；覆盖活动不可用、资格不足及相应周期重置。

- **C# 依据**：[Activities03/GameServer.BrokenJar.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/Activities03/GameServer.BrokenJar.cs)

#### A-067 袖珍罐碎片不要扔／拾取碎片

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；未取得本子操作完整 dev 交付证据，需补实现/接入与验收。

- **触发**：活动143及罐子碎片

- **效果与专属规则**：验证运行和掉落键，记录本次真实材料

- **存储与异常**：活动ID、版本、账号/角色归属、周期与领取回执采用本活动源实现；先核对真实进度与库存，失败保留源已成功前缀，重复及并发不多领。若本操作只查询，应证明不产生进度或资产。

- **验收**：按本条独立操作核对原请求、窗口/ACK/通知、进度文档、资产及重登显示；覆盖活动不可用、资格不足及相应周期重置。

- **C# 依据**：[Activities03/GameServer.BrokenJar.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/Activities03/GameServer.BrokenJar.cs)

#### A-068 袖珍罐碎片不要扔／碎片进度页

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；未取得本子操作完整 dev 交付证据，需补实现/接入与验收。

- **触发**：活动143及罐子碎片

- **效果与专属规则**：展示当前材料和任务奖励资格

- **存储与异常**：活动ID、版本、账号/角色归属、周期与领取回执采用本活动源实现；先核对真实进度与库存，失败保留源已成功前缀，重复及并发不多领。若本操作只查询，应证明不产生进度或资产。

- **验收**：按本条独立操作核对原请求、窗口/ACK/通知、进度文档、资产及重登显示；覆盖活动不可用、资格不足及相应周期重置。

- **C# 依据**：[Activities03/GameServer.BrokenJar.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/Activities03/GameServer.BrokenJar.cs)

#### A-069 袖珍罐碎片不要扔／碎片兑换或领取

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；未取得本子操作完整 dev 交付证据，需补实现/接入与验收。

- **触发**：活动143及罐子碎片

- **效果与专属规则**：按源消耗及奖励表发奖，保存领取和投递记录

- **存储与异常**：活动ID、版本、账号/角色归属、周期与领取回执采用本活动源实现；先核对真实进度与库存，失败保留源已成功前缀，重复及并发不多领。若本操作只查询，应证明不产生进度或资产。

- **验收**：按本条独立操作核对原请求、窗口/ACK/通知、进度文档、资产及重登显示；覆盖活动不可用、资格不足及相应周期重置。

- **C# 依据**：[Activities03/GameServer.BrokenJar.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/Activities03/GameServer.BrokenJar.cs)

#### A-070 袖珍罐碎片不要扔／异常恢复

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；未取得本子操作完整 dev 交付证据，需补实现/接入与验收。

- **触发**：活动143及罐子碎片

- **效果与专属规则**：断线、重复拾取和存储失败不会复制碎片或重复奖励

- **存储与异常**：活动ID、版本、账号/角色归属、周期与领取回执采用本活动源实现；先核对真实进度与库存，失败保留源已成功前缀，重复及并发不多领。若本操作只查询，应证明不产生进度或资产。

- **验收**：按本条独立操作核对原请求、窗口/ACK/通知、进度文档、资产及重登显示；覆盖活动不可用、资格不足及相应周期重置。

- **C# 依据**：[Activities03/GameServer.BrokenJar.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/Activities03/GameServer.BrokenJar.cs)

### 6.14 土罐特别商店

#### A-071 土罐特别商店／商店展示

- **最新验收状态（2026-12-30）**：仍未闭环；原版 #549 真源本人实际可见 N2134 当前书册显示/关闭/同日抑制，无购买抽取或原生入口。

- **优先级／状态**：P1；未取得本子操作完整 dev 交付证据，需补实现/接入与验收。

- **触发**：活动615窗口与购物篮

- **效果与专属规则**：显示源当前可买的罐子、价格、周期和次数

- **存储与异常**：活动ID、版本、账号/角色归属、周期与领取回执采用本活动源实现；先核对真实进度与库存，失败保留源已成功前缀，重复及并发不多领。若本操作只查询，应证明不产生进度或资产。

- **验收**：按本条独立操作核对原请求、窗口/ACK/通知、进度文档、资产及重登显示；覆盖活动不可用、资格不足及相应周期重置。

- **C# 依据**：[GameServer.JarWindow.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.JarWindow.cs)

#### A-072 土罐特别商店／购买罐子

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；未取得本子操作完整 dev 交付证据，需补实现/接入与验收。

- **触发**：活动615窗口与购物篮

- **效果与专属规则**：按原币种和限购扣费并生成对应道具

- **存储与异常**：活动ID、版本、账号/角色归属、周期与领取回执采用本活动源实现；先核对真实进度与库存，失败保留源已成功前缀，重复及并发不多领。若本操作只查询，应证明不产生进度或资产。

- **验收**：按本条独立操作核对原请求、窗口/ACK/通知、进度文档、资产及重登显示；覆盖活动不可用、资格不足及相应周期重置。

- **C# 依据**：[GameServer.JarWindow.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.JarWindow.cs)

#### A-073 土罐特别商店／开罐

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；未取得本子操作完整 dev 交付证据，需补实现/接入与验收。

- **触发**：活动615窗口与购物篮

- **效果与专属规则**：消费合法罐子实例，按原随机池或选择规则生成奖励

- **存储与异常**：活动ID、版本、账号/角色归属、周期与领取回执采用本活动源实现；先核对真实进度与库存，失败保留源已成功前缀，重复及并发不多领。若本操作只查询，应证明不产生进度或资产。

- **验收**：按本条独立操作核对原请求、窗口/ACK/通知、进度文档、资产及重登显示；覆盖活动不可用、资格不足及相应周期重置。

- **C# 依据**：[GameServer.JarWindow.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.JarWindow.cs)

#### A-074 土罐特别商店／商店关闭与重开

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；未取得本子操作完整 dev 交付证据，需补实现/接入与验收。

- **触发**：活动615窗口与购物篮

- **效果与专属规则**：旧报价或过期活动不能绕过实时商品检查

- **存储与异常**：活动ID、版本、账号/角色归属、周期与领取回执采用本活动源实现；先核对真实进度与库存，失败保留源已成功前缀，重复及并发不多领。若本操作只查询，应证明不产生进度或资产。

- **验收**：按本条独立操作核对原请求、窗口/ACK/通知、进度文档、资产及重登显示；覆盖活动不可用、资格不足及相应周期重置。

- **C# 依据**：[GameServer.JarWindow.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.JarWindow.cs)

### 6.15 土罐的笔记本与丹青旅程

#### A-075 土罐的笔记本与丹青旅程／笔记本进度

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；未取得本子操作完整 dev 交付证据，需补实现/接入与验收。

- **触发**：活动2636及丹青操作

- **效果与专属规则**：展示源旅程事实和奖励进度

- **存储与异常**：活动ID、版本、账号/角色归属、周期与领取回执采用本活动源实现；先核对真实进度与库存，失败保留源已成功前缀，重复及并发不多领。若本操作只查询，应证明不产生进度或资产。

- **验收**：按本条独立操作核对原请求、窗口/ACK/通知、进度文档、资产及重登显示；覆盖活动不可用、资格不足及相应周期重置。

- **C# 依据**：[GameServer.DanjinJourney.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.DanjinJourney.cs)

#### A-076 土罐的笔记本与丹青旅程／抽取及冷却

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；未取得本子操作完整 dev 交付证据，需补实现/接入与验收。

- **触发**：活动2636及丹青操作

- **效果与专属规则**：按原抽取材料、时间间隔和目标保存结果

- **存储与异常**：活动ID、版本、账号/角色归属、周期与领取回执采用本活动源实现；先核对真实进度与库存，失败保留源已成功前缀，重复及并发不多领。若本操作只查询，应证明不产生进度或资产。

- **验收**：按本条独立操作核对原请求、窗口/ACK/通知、进度文档、资产及重登显示；覆盖活动不可用、资格不足及相应周期重置。

- **C# 依据**：[GameServer.DanjinJourney.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.DanjinJourney.cs)

#### A-077 土罐的笔记本与丹青旅程／奖励兑换

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；未取得本子操作完整 dev 交付证据，需补实现/接入与验收。

- **触发**：活动2636及丹青操作

- **效果与专属规则**：按源目录、阶段和次数兑换物品

- **存储与异常**：活动ID、版本、账号/角色归属、周期与领取回执采用本活动源实现；先核对真实进度与库存，失败保留源已成功前缀，重复及并发不多领。若本操作只查询，应证明不产生进度或资产。

- **验收**：按本条独立操作核对原请求、窗口/ACK/通知、进度文档、资产及重登显示；覆盖活动不可用、资格不足及相应周期重置。

- **C# 依据**：[GameServer.DanjinJourney.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.DanjinJourney.cs)

#### A-078 土罐的笔记本与丹青旅程／选择史诗

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；未取得本子操作完整 dev 交付证据，需补实现/接入与验收。

- **触发**：活动2636及丹青操作

- **效果与专属规则**：原C1937只对合法待选择记录授予目标

- **存储与异常**：活动ID、版本、账号/角色归属、周期与领取回执采用本活动源实现；先核对真实进度与库存，失败保留源已成功前缀，重复及并发不多领。若本操作只查询，应证明不产生进度或资产。

- **验收**：按本条独立操作核对原请求、窗口/ACK/通知、进度文档、资产及重登显示；覆盖活动不可用、资格不足及相应周期重置。

- **C# 依据**：[GameServer.DanjinJourney.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.DanjinJourney.cs)

#### A-079 土罐的笔记本与丹青旅程／投递凭据

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；未取得本子操作完整 dev 交付证据，需补实现/接入与验收。

- **触发**：活动2636及丹青操作

- **效果与专属规则**：背包或文档失败保留原可重试的奖励路径

- **存储与异常**：活动ID、版本、账号/角色归属、周期与领取回执采用本活动源实现；先核对真实进度与库存，失败保留源已成功前缀，重复及并发不多领。若本操作只查询，应证明不产生进度或资产。

- **验收**：按本条独立操作核对原请求、窗口/ACK/通知、进度文档、资产及重登显示；覆盖活动不可用、资格不足及相应周期重置。

- **C# 依据**：[GameServer.DanjinJourney.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.DanjinJourney.cs)

### 6.16 萌萌熊猫对对胖

#### A-080 萌萌熊猫对对胖／开始匹配局

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；未取得本子操作完整 dev 交付证据，需补实现/接入与验收。

- **触发**：活动2637与原匹配请求

- **效果与专属规则**：按源建立本次牌面、所有者和计时，不能用别人的局

- **存储与异常**：活动ID、版本、账号/角色归属、周期与领取回执采用本活动源实现；先核对真实进度与库存，失败保留源已成功前缀，重复及并发不多领。若本操作只查询，应证明不产生进度或资产。

- **验收**：按本条独立操作核对原请求、窗口/ACK/通知、进度文档、资产及重登显示；覆盖活动不可用、资格不足及相应周期重置。

- **C# 依据**：[Activities03/GameServer.PandaMatch.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/Activities03/GameServer.PandaMatch.cs)

#### A-081 萌萌熊猫对对胖／翻看与匹配

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；未取得本子操作完整 dev 交付证据，需补实现/接入与验收。

- **触发**：活动2637与原匹配请求

- **效果与专属规则**：验证牌位置、已匹配状态和时间后更新原配对结果

- **存储与异常**：活动ID、版本、账号/角色归属、周期与领取回执采用本活动源实现；先核对真实进度与库存，失败保留源已成功前缀，重复及并发不多领。若本操作只查询，应证明不产生进度或资产。

- **验收**：按本条独立操作核对原请求、窗口/ACK/通知、进度文档、资产及重登显示；覆盖活动不可用、资格不足及相应周期重置。

- **C# 依据**：[Activities03/GameServer.PandaMatch.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/Activities03/GameServer.PandaMatch.cs)

#### A-082 萌萌熊猫对对胖／完成判定

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；未取得本子操作完整 dev 交付证据，需补实现/接入与验收。

- **触发**：活动2637与原匹配请求

- **效果与专属规则**：按实际有效匹配决定结束，不接受客户端直接声明全完成

- **存储与异常**：活动ID、版本、账号/角色归属、周期与领取回执采用本活动源实现；先核对真实进度与库存，失败保留源已成功前缀，重复及并发不多领。若本操作只查询，应证明不产生进度或资产。

- **验收**：按本条独立操作核对原请求、窗口/ACK/通知、进度文档、资产及重登显示；覆盖活动不可用、资格不足及相应周期重置。

- **C# 依据**：[Activities03/GameServer.PandaMatch.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/Activities03/GameServer.PandaMatch.cs)

#### A-083 萌萌熊猫对对胖／奖励交付

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；未取得本子操作完整 dev 交付证据，需补实现/接入与验收。

- **触发**：活动2637与原匹配请求

- **效果与专属规则**：按原成绩和次数通过背包或邮件发奖

- **存储与异常**：活动ID、版本、账号/角色归属、周期与领取回执采用本活动源实现；先核对真实进度与库存，失败保留源已成功前缀，重复及并发不多领。若本操作只查询，应证明不产生进度或资产。

- **验收**：按本条独立操作核对原请求、窗口/ACK/通知、进度文档、资产及重登显示；覆盖活动不可用、资格不足及相应周期重置。

- **C# 依据**：[Activities03/GameServer.PandaMatch.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/Activities03/GameServer.PandaMatch.cs)

#### A-084 萌萌熊猫对对胖／超时与取消

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；未取得本子操作完整 dev 交付证据，需补实现/接入与验收。

- **触发**：活动2637与原匹配请求

- **效果与专属规则**：过期局不能继续领奖，关闭或重登保持原期记录

- **存储与异常**：活动ID、版本、账号/角色归属、周期与领取回执采用本活动源实现；先核对真实进度与库存，失败保留源已成功前缀，重复及并发不多领。若本操作只查询，应证明不产生进度或资产。

- **验收**：按本条独立操作核对原请求、窗口/ACK/通知、进度文档、资产及重登显示；覆盖活动不可用、资格不足及相应周期重置。

- **C# 依据**：[Activities03/GameServer.PandaMatch.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/Activities03/GameServer.PandaMatch.cs)

### 6.17 宝石工坊

#### A-085 宝石工坊／工坊资料

- **最新验收状态（2026-12-30 六路恢复批）**：仅组件/静态证据；未证明真实宿主、持久状态或客户端完整响应。

- **优先级／状态**：P1；未取得本子操作完整 dev 交付证据，需补实现/接入与验收。

- **触发**：原Jewel窗口及制作操作

- **效果与专属规则**：展示原宝石、材料、层数和已解锁配方

- **存储与异常**：活动ID、版本、账号/角色归属、周期与领取回执采用本活动源实现；先核对真实进度与库存，失败保留源已成功前缀，重复及并发不多领。若本操作只查询，应证明不产生进度或资产。

- **验收**：按本条独立操作核对原请求、窗口/ACK/通知、进度文档、资产及重登显示；覆盖活动不可用、资格不足及相应周期重置。

- **C# 依据**：[Activities03/GameServer.JewelWorkshop03.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/Activities03/GameServer.JewelWorkshop03.cs)

#### A-086 宝石工坊／制作与升级

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；未取得本子操作完整 dev 交付证据，需补实现/接入与验收。

- **触发**：原Jewel窗口及制作操作

- **效果与专属规则**：按原资源及配方变更宝石或装备层

- **存储与异常**：活动ID、版本、账号/角色归属、周期与领取回执采用本活动源实现；先核对真实进度与库存，失败保留源已成功前缀，重复及并发不多领。若本操作只查询，应证明不产生进度或资产。

- **验收**：按本条独立操作核对原请求、窗口/ACK/通知、进度文档、资产及重登显示；覆盖活动不可用、资格不足及相应周期重置。

- **C# 依据**：[Activities03/GameServer.JewelWorkshop03.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/Activities03/GameServer.JewelWorkshop03.cs)

#### A-087 宝石工坊／宝石装备与附魔

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；未取得本子操作完整 dev 交付证据，需补实现/接入与验收。

- **触发**：原Jewel窗口及制作操作

- **效果与专属规则**：检查职业部位和层限制后应用对应属性

- **存储与异常**：活动ID、版本、账号/角色归属、周期与领取回执采用本活动源实现；先核对真实进度与库存，失败保留源已成功前缀，重复及并发不多领。若本操作只查询，应证明不产生进度或资产。

- **验收**：按本条独立操作核对原请求、窗口/ACK/通知、进度文档、资产及重登显示；覆盖活动不可用、资格不足及相应周期重置。

- **C# 依据**：[Activities03/GameServer.JewelWorkshop03.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/Activities03/GameServer.JewelWorkshop03.cs)

#### A-088 宝石工坊／套装效果

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；未取得本子操作完整 dev 交付证据，需补实现/接入与验收。

- **触发**：原Jewel窗口及制作操作

- **效果与专属规则**：按实际穿戴和宝石组合计算原套装加成

- **存储与异常**：活动ID、版本、账号/角色归属、周期与领取回执采用本活动源实现；先核对真实进度与库存，失败保留源已成功前缀，重复及并发不多领。若本操作只查询，应证明不产生进度或资产。

- **验收**：按本条独立操作核对原请求、窗口/ACK/通知、进度文档、资产及重登显示；覆盖活动不可用、资格不足及相应周期重置。

- **C# 依据**：[Activities03/GameServer.JewelWorkshop03.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/Activities03/GameServer.JewelWorkshop03.cs)

#### A-089 宝石工坊／城镇和战斗投影

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；未取得本子操作完整 dev 交付证据，需补实现/接入与验收。

- **触发**：原Jewel窗口及制作操作

- **效果与专属规则**：只在源有效范围应用速度和战斗或城镇显示

- **存储与异常**：活动ID、版本、账号/角色归属、周期与领取回执采用本活动源实现；先核对真实进度与库存，失败保留源已成功前缀，重复及并发不多领。若本操作只查询，应证明不产生进度或资产。

- **验收**：按本条独立操作核对原请求、窗口/ACK/通知、进度文档、资产及重登显示；覆盖活动不可用、资格不足及相应周期重置。

- **C# 依据**：[Activities03/GameServer.JewelWorkshop03.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/Activities03/GameServer.JewelWorkshop03.cs)

#### A-090 宝石工坊／过期与实时刷新

- **最新验收状态（2026-12-29 暂停）**：仅独立组件或静态证据；真实入口/整项验收未闭环。 #358 原始期限/显示饱和纯组件，8 边界通过；无活动实例或实际响应。

- **优先级／状态**：P1；未取得本子操作完整 dev 交付证据，需补实现/接入与验收。

- **触发**：原Jewel窗口及制作操作

- **效果与专属规则**：按原截止时钟移除临时投影，不把临时加成永久写进装备

- **存储与异常**：活动ID、版本、账号/角色归属、周期与领取回执采用本活动源实现；先核对真实进度与库存，失败保留源已成功前缀，重复及并发不多领。若本操作只查询，应证明不产生进度或资产。

- **验收**：按本条独立操作核对原请求、窗口/ACK/通知、进度文档、资产及重登显示；覆盖活动不可用、资格不足及相应周期重置。

- **C# 依据**：[Activities03/GameServer.JewelWorkshop03.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/Activities03/GameServer.JewelWorkshop03.cs)

### 6.18 像素勇士大创造

#### A-091 像素勇士大创造／进入像素城镇

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；未取得本子操作完整 dev 交付证据，需补实现/接入与验收。

- **触发**：活动601及像素专用操作

- **效果与专属规则**：加载账号像素账本及解锁英雄、建筑、位置

- **存储与异常**：活动ID、版本、账号/角色归属、周期与领取回执采用本活动源实现；先核对真实进度与库存，失败保留源已成功前缀，重复及并发不多领。若本操作只查询，应证明不产生进度或资产。

- **验收**：按本条独立操作核对原请求、窗口/ACK/通知、进度文档、资产及重登显示；覆盖活动不可用、资格不足及相应周期重置。

- **C# 依据**：[Activities03/GameServer.PixelView03.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/Activities03/GameServer.PixelView03.cs)

#### A-092 像素勇士大创造／建造和升级建筑

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；未取得本子操作完整 dev 交付证据，需补实现/接入与验收。

- **触发**：活动601及像素专用操作

- **效果与专属规则**：校验地块、前置和资源，保存建筑与对应生产能力

- **存储与异常**：活动ID、版本、账号/角色归属、周期与领取回执采用本活动源实现；先核对真实进度与库存，失败保留源已成功前缀，重复及并发不多领。若本操作只查询，应证明不产生进度或资产。

- **验收**：按本条独立操作核对原请求、窗口/ACK/通知、进度文档、资产及重登显示；覆盖活动不可用、资格不足及相应周期重置。

- **C# 依据**：[Activities03/GameServer.PixelView03.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/Activities03/GameServer.PixelView03.cs)

#### A-093 像素勇士大创造／生产商品

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；未取得本子操作完整 dev 交付证据，需补实现/接入与验收。

- **触发**：活动601及像素专用操作

- **效果与专属规则**：消耗原材料或时间生产目录中的商品

- **存储与异常**：活动ID、版本、账号/角色归属、周期与领取回执采用本活动源实现；先核对真实进度与库存，失败保留源已成功前缀，重复及并发不多领。若本操作只查询，应证明不产生进度或资产。

- **验收**：按本条独立操作核对原请求、窗口/ACK/通知、进度文档、资产及重登显示；覆盖活动不可用、资格不足及相应周期重置。

- **C# 依据**：[Activities03/GameServer.PixelView03.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/Activities03/GameServer.PixelView03.cs)

#### A-094 像素勇士大创造／访客生成和交易

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；未取得本子操作完整 dev 交付证据，需补实现/接入与验收。

- **触发**：活动601及像素专用操作

- **效果与专属规则**：按源计时产生访客，卖出合法商品并更新像素货币

- **存储与异常**：活动ID、版本、账号/角色归属、周期与领取回执采用本活动源实现；先核对真实进度与库存，失败保留源已成功前缀，重复及并发不多领。若本操作只查询，应证明不产生进度或资产。

- **验收**：按本条独立操作核对原请求、窗口/ACK/通知、进度文档、资产及重登显示；覆盖活动不可用、资格不足及相应周期重置。

- **C# 依据**：[Activities03/GameServer.PixelView03.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/Activities03/GameServer.PixelView03.cs)

#### A-095 像素勇士大创造／英雄出征派遣

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；未取得本子操作完整 dev 交付证据，需补实现/接入与验收。

- **触发**：活动601及像素专用操作

- **效果与专属规则**：检查英雄可用状态和目标区域后记录出征

- **存储与异常**：活动ID、版本、账号/角色归属、周期与领取回执采用本活动源实现；先核对真实进度与库存，失败保留源已成功前缀，重复及并发不多领。若本操作只查询，应证明不产生进度或资产。

- **验收**：按本条独立操作核对原请求、窗口/ACK/通知、进度文档、资产及重登显示；覆盖活动不可用、资格不足及相应周期重置。

- **C# 依据**：[Activities03/GameServer.PixelView03.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/Activities03/GameServer.PixelView03.cs)

#### A-096 像素勇士大创造／战斗及回归

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；未取得本子操作完整 dev 交付证据，需补实现/接入与验收。

- **触发**：活动601及像素专用操作

- **效果与专属规则**：按原时间和结果回收英雄并给予实际战利品

- **存储与异常**：活动ID、版本、账号/角色归属、周期与领取回执采用本活动源实现；先核对真实进度与库存，失败保留源已成功前缀，重复及并发不多领。若本操作只查询，应证明不产生进度或资产。

- **验收**：按本条独立操作核对原请求、窗口/ACK/通知、进度文档、资产及重登显示；覆盖活动不可用、资格不足及相应周期重置。

- **C# 依据**：[Activities03/GameServer.PixelView03.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/Activities03/GameServer.PixelView03.cs)

#### A-097 像素勇士大创造／首领奖励

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；未取得本子操作完整 dev 交付证据，需补实现/接入与验收。

- **触发**：活动601及像素专用操作

- **效果与专属规则**：按可挑战和领奖凭据交付首领奖励

- **存储与异常**：活动ID、版本、账号/角色归属、周期与领取回执采用本活动源实现；先核对真实进度与库存，失败保留源已成功前缀，重复及并发不多领。若本操作只查询，应证明不产生进度或资产。

- **验收**：按本条独立操作核对原请求、窗口/ACK/通知、进度文档、资产及重登显示；覆盖活动不可用、资格不足及相应周期重置。

- **C# 依据**：[Activities03/GameServer.PixelView03.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/Activities03/GameServer.PixelView03.cs)

#### A-098 像素勇士大创造／装备移动和角色换装

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；未取得本子操作完整 dev 交付证据，需补实现/接入与验收。

- **触发**：活动601及像素专用操作

- **效果与专属规则**：保存像素英雄装备与能力，不改原生角色实际装备

- **存储与异常**：活动ID、版本、账号/角色归属、周期与领取回执采用本活动源实现；先核对真实进度与库存，失败保留源已成功前缀，重复及并发不多领。若本操作只查询，应证明不产生进度或资产。

- **验收**：按本条独立操作核对原请求、窗口/ACK/通知、进度文档、资产及重登显示；覆盖活动不可用、资格不足及相应周期重置。

- **C# 依据**：[Activities03/GameServer.PixelView03.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/Activities03/GameServer.PixelView03.cs)

#### A-099 像素勇士大创造／像素罐子抽取

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；未取得本子操作完整 dev 交付证据，需补实现/接入与验收。

- **触发**：活动601及像素专用操作

- **效果与专属规则**：按原货币和池生成像素装备

- **存储与异常**：活动ID、版本、账号/角色归属、周期与领取回执采用本活动源实现；先核对真实进度与库存，失败保留源已成功前缀，重复及并发不多领。若本操作只查询，应证明不产生进度或资产。

- **验收**：按本条独立操作核对原请求、窗口/ACK/通知、进度文档、资产及重登显示；覆盖活动不可用、资格不足及相应周期重置。

- **C# 依据**：[Activities03/GameServer.PixelView03.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/Activities03/GameServer.PixelView03.cs)

#### A-100 像素勇士大创造／装饰移除和摆放

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；未取得本子操作完整 dev 交付证据，需补实现/接入与验收。

- **触发**：活动601及像素专用操作

- **效果与专属规则**：验证地块及拥有装饰并保存城镇布局

- **存储与异常**：活动ID、版本、账号/角色归属、周期与领取回执采用本活动源实现；先核对真实进度与库存，失败保留源已成功前缀，重复及并发不多领。若本操作只查询，应证明不产生进度或资产。

- **验收**：按本条独立操作核对原请求、窗口/ACK/通知、进度文档、资产及重登显示；覆盖活动不可用、资格不足及相应周期重置。

- **C# 依据**：[Activities03/GameServer.PixelView03.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/Activities03/GameServer.PixelView03.cs)

#### A-101 像素勇士大创造／倒地和恢复

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；未取得本子操作完整 dev 交付证据，需补实现/接入与验收。

- **触发**：活动601及像素专用操作

- **效果与专属规则**：原英雄伤亡与恢复时钟正确

- **存储与异常**：活动ID、版本、账号/角色归属、周期与领取回执采用本活动源实现；先核对真实进度与库存，失败保留源已成功前缀，重复及并发不多领。若本操作只查询，应证明不产生进度或资产。

- **验收**：按本条独立操作核对原请求、窗口/ACK/通知、进度文档、资产及重登显示；覆盖活动不可用、资格不足及相应周期重置。

- **C# 依据**：[Activities03/GameServer.PixelView03.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/Activities03/GameServer.PixelView03.cs)

#### A-102 像素勇士大创造／跨日重登

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；未取得本子操作完整 dev 交付证据，需补实现/接入与验收。

- **触发**：活动601及像素专用操作

- **效果与专属规则**：不丢失在途派遣、资源、已发奖励及当前生产

- **存储与异常**：活动ID、版本、账号/角色归属、周期与领取回执采用本活动源实现；先核对真实进度与库存，失败保留源已成功前缀，重复及并发不多领。若本操作只查询，应证明不产生进度或资产。

- **验收**：按本条独立操作核对原请求、窗口/ACK/通知、进度文档、资产及重登显示；覆盖活动不可用、资格不足及相应周期重置。

- **C# 依据**：[Activities03/GameServer.PixelView03.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/Activities03/GameServer.PixelView03.cs)

### 6.19 飞空艇传说

#### A-103 飞空艇传说／舰队面板

- **最新验收状态（2026-12-30 六路恢复批）**：仅组件/静态证据；未证明真实宿主、持久状态或客户端完整响应。

- **优先级／状态**：P1；未取得本子操作完整 dev 交付证据，需补实现/接入与验收。

- **触发**：活动2557与飞船操作

- **效果与专属规则**：显示账号船只、目的地、货舱和原地图

- **存储与异常**：活动ID、版本、账号/角色归属、周期与领取回执采用本活动源实现；先核对真实进度与库存，失败保留源已成功前缀，重复及并发不多领。若本操作只查询，应证明不产生进度或资产。

- **验收**：按本条独立操作核对原请求、窗口/ACK/通知、进度文档、资产及重登显示；覆盖活动不可用、资格不足及相应周期重置。

- **C# 依据**：[Activities03/GameServer.SkyView03.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/Activities03/GameServer.SkyView03.cs)

#### A-104 飞空艇传说／更换舰队

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；未取得本子操作完整 dev 交付证据，需补实现/接入与验收。

- **触发**：活动2557与飞船操作

- **效果与专属规则**：验证已拥有船只和当前航程，保存选择

- **存储与异常**：活动ID、版本、账号/角色归属、周期与领取回执采用本活动源实现；先核对真实进度与库存，失败保留源已成功前缀，重复及并发不多领。若本操作只查询，应证明不产生进度或资产。

- **验收**：按本条独立操作核对原请求、窗口/ACK/通知、进度文档、资产及重登显示；覆盖活动不可用、资格不足及相应周期重置。

- **C# 依据**：[Activities03/GameServer.SkyView03.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/Activities03/GameServer.SkyView03.cs)

#### A-105 飞空艇传说／船坞建造升级

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；未取得本子操作完整 dev 交付证据，需补实现/接入与验收。

- **触发**：活动2557与飞船操作

- **效果与专属规则**：按原配方、资源和前置获得或升级船只

- **存储与异常**：活动ID、版本、账号/角色归属、周期与领取回执采用本活动源实现；先核对真实进度与库存，失败保留源已成功前缀，重复及并发不多领。若本操作只查询，应证明不产生进度或资产。

- **验收**：按本条独立操作核对原请求、窗口/ACK/通知、进度文档、资产及重登显示；覆盖活动不可用、资格不足及相应周期重置。

- **C# 依据**：[Activities03/GameServer.SkyView03.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/Activities03/GameServer.SkyView03.cs)

#### A-106 飞空艇传说／手动出航

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；未取得本子操作完整 dev 交付证据，需补实现/接入与验收。

- **触发**：活动2557与飞船操作

- **效果与专属规则**：检查目的地、物资和航行状态后记录航程

- **存储与异常**：活动ID、版本、账号/角色归属、周期与领取回执采用本活动源实现；先核对真实进度与库存，失败保留源已成功前缀，重复及并发不多领。若本操作只查询，应证明不产生进度或资产。

- **验收**：按本条独立操作核对原请求、窗口/ACK/通知、进度文档、资产及重登显示；覆盖活动不可用、资格不足及相应周期重置。

- **C# 依据**：[Activities03/GameServer.SkyView03.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/Activities03/GameServer.SkyView03.cs)

#### A-107 飞空艇传说／自动航行

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；未取得本子操作完整 dev 交付证据，需补实现/接入与验收。

- **触发**：活动2557与飞船操作

- **效果与专属规则**：按原路线及时钟推进预约航程，不靠连接存活保存预约

- **存储与异常**：活动ID、版本、账号/角色归属、周期与领取回执采用本活动源实现；先核对真实进度与库存，失败保留源已成功前缀，重复及并发不多领。若本操作只查询，应证明不产生进度或资产。

- **验收**：按本条独立操作核对原请求、窗口/ACK/通知、进度文档、资产及重登显示；覆盖活动不可用、资格不足及相应周期重置。

- **C# 依据**：[Activities03/GameServer.SkyView03.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/Activities03/GameServer.SkyView03.cs)

#### A-108 飞空艇传说／到港与返回

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；未取得本子操作完整 dev 交付证据，需补实现/接入与验收。

- **触发**：活动2557与飞船操作

- **效果与专属规则**：完成真实航程后更新位置与可操作状态

- **存储与异常**：活动ID、版本、账号/角色归属、周期与领取回执采用本活动源实现；先核对真实进度与库存，失败保留源已成功前缀，重复及并发不多领。若本操作只查询，应证明不产生进度或资产。

- **验收**：按本条独立操作核对原请求、窗口/ACK/通知、进度文档、资产及重登显示；覆盖活动不可用、资格不足及相应周期重置。

- **C# 依据**：[Activities03/GameServer.SkyView03.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/Activities03/GameServer.SkyView03.cs)

#### A-109 飞空艇传说／购买货物

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；未取得本子操作完整 dev 交付证据，需补实现/接入与验收。

- **触发**：活动2557与飞船操作

- **效果与专属规则**：按原港口、报价、货舱和货币限制入货

- **存储与异常**：活动ID、版本、账号/角色归属、周期与领取回执采用本活动源实现；先核对真实进度与库存，失败保留源已成功前缀，重复及并发不多领。若本操作只查询，应证明不产生进度或资产。

- **验收**：按本条独立操作核对原请求、窗口/ACK/通知、进度文档、资产及重登显示；覆盖活动不可用、资格不足及相应周期重置。

- **C# 依据**：[Activities03/GameServer.SkyView03.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/Activities03/GameServer.SkyView03.cs)

#### A-110 飞空艇传说／出售货物

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；未取得本子操作完整 dev 交付证据，需补实现/接入与验收。

- **触发**：活动2557与飞船操作

- **效果与专属规则**：按原当地报价卖出真实持货并更新收益

- **存储与异常**：活动ID、版本、账号/角色归属、周期与领取回执采用本活动源实现；先核对真实进度与库存，失败保留源已成功前缀，重复及并发不多领。若本操作只查询，应证明不产生进度或资产。

- **验收**：按本条独立操作核对原请求、窗口/ACK/通知、进度文档、资产及重登显示；覆盖活动不可用、资格不足及相应周期重置。

- **C# 依据**：[Activities03/GameServer.SkyView03.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/Activities03/GameServer.SkyView03.cs)

#### A-111 飞空艇传说／航路情报

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；未取得本子操作完整 dev 交付证据，需补实现/接入与验收。

- **触发**：活动2557与飞船操作

- **效果与专属规则**：支付或读取原情报，不能直接凭请求改全局价格

- **存储与异常**：活动ID、版本、账号/角色归属、周期与领取回执采用本活动源实现；先核对真实进度与库存，失败保留源已成功前缀，重复及并发不多领。若本操作只查询，应证明不产生进度或资产。

- **验收**：按本条独立操作核对原请求、窗口/ACK/通知、进度文档、资产及重登显示；覆盖活动不可用、资格不足及相应周期重置。

- **C# 依据**：[Activities03/GameServer.SkyView03.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/Activities03/GameServer.SkyView03.cs)

#### A-112 飞空艇传说／途中遭遇与战斗

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；未取得本子操作完整 dev 交付证据，需补实现/接入与验收。

- **触发**：活动2557与飞船操作

- **效果与专属规则**：按源遭遇、战斗或逃离结果更新船只和航程

- **存储与异常**：活动ID、版本、账号/角色归属、周期与领取回执采用本活动源实现；先核对真实进度与库存，失败保留源已成功前缀，重复及并发不多领。若本操作只查询，应证明不产生进度或资产。

- **验收**：按本条独立操作核对原请求、窗口/ACK/通知、进度文档、资产及重登显示；覆盖活动不可用、资格不足及相应周期重置。

- **C# 依据**：[Activities03/GameServer.SkyView03.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/Activities03/GameServer.SkyView03.cs)

#### A-113 飞空艇传说／货物确认时序

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；未取得本子操作完整 dev 交付证据，需补实现/接入与验收。

- **触发**：活动2557与飞船操作

- **效果与专属规则**：排队货物在原对应帧前后才变可见，避免旧请求重复交易

- **存储与异常**：活动ID、版本、账号/角色归属、周期与领取回执采用本活动源实现；先核对真实进度与库存，失败保留源已成功前缀，重复及并发不多领。若本操作只查询，应证明不产生进度或资产。

- **验收**：按本条独立操作核对原请求、窗口/ACK/通知、进度文档、资产及重登显示；覆盖活动不可用、资格不足及相应周期重置。

- **C# 依据**：[Activities03/GameServer.SkyView03.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/Activities03/GameServer.SkyView03.cs)

#### A-114 飞空艇传说／断线到港恢复

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；未取得本子操作完整 dev 交付证据，需补实现/接入与验收。

- **触发**：活动2557与飞船操作

- **效果与专属规则**：重新登录后按原在途账本恢复，不重开已结算航程

- **存储与异常**：活动ID、版本、账号/角色归属、周期与领取回执采用本活动源实现；先核对真实进度与库存，失败保留源已成功前缀，重复及并发不多领。若本操作只查询，应证明不产生进度或资产。

- **验收**：按本条独立操作核对原请求、窗口/ACK/通知、进度文档、资产及重登显示；覆盖活动不可用、资格不足及相应周期重置。

- **C# 依据**：[Activities03/GameServer.SkyView03.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/Activities03/GameServer.SkyView03.cs)

### 6.20 精灵战歌

#### A-115 精灵战歌／准备与难度

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；未取得本子操作完整 dev 交付证据，需补实现/接入与验收。

- **触发**：活动4180原塔防操作

- **效果与专属规则**：按源分类选择或恢复本次防守准备，不提前开始波次

- **存储与异常**：活动ID、版本、账号/角色归属、周期与领取回执采用本活动源实现；先核对真实进度与库存，失败保留源已成功前缀，重复及并发不多领。若本操作只查询，应证明不产生进度或资产。

- **验收**：按本条独立操作核对原请求、窗口/ACK/通知、进度文档、资产及重登显示；覆盖活动不可用、资格不足及相应周期重置。

- **C# 依据**：[Activities03/GameServer.ElfDefenseRoutes03.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/Activities03/GameServer.ElfDefenseRoutes03.cs)

#### A-116 精灵战歌／建筑与人口

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；未取得本子操作完整 dev 交付证据，需补实现/接入与验收。

- **触发**：活动4180原塔防操作

- **效果与专属规则**：按原资源、格子和人口限制放置设施或单位

- **存储与异常**：活动ID、版本、账号/角色归属、周期与领取回执采用本活动源实现；先核对真实进度与库存，失败保留源已成功前缀，重复及并发不多领。若本操作只查询，应证明不产生进度或资产。

- **验收**：按本条独立操作核对原请求、窗口/ACK/通知、进度文档、资产及重登显示；覆盖活动不可用、资格不足及相应周期重置。

- **C# 依据**：[Activities03/GameServer.ElfDefenseRoutes03.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/Activities03/GameServer.ElfDefenseRoutes03.cs)

#### A-117 精灵战歌／研究科技

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；未取得本子操作完整 dev 交付证据，需补实现/接入与验收。

- **触发**：活动4180原塔防操作

- **效果与专属规则**：校验前置和花费后升级相应科技

- **存储与异常**：活动ID、版本、账号/角色归属、周期与领取回执采用本活动源实现；先核对真实进度与库存，失败保留源已成功前缀，重复及并发不多领。若本操作只查询，应证明不产生进度或资产。

- **验收**：按本条独立操作核对原请求、窗口/ACK/通知、进度文档、资产及重登显示；覆盖活动不可用、资格不足及相应周期重置。

- **C# 依据**：[Activities03/GameServer.ElfDefenseRoutes03.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/Activities03/GameServer.ElfDefenseRoutes03.cs)

#### A-118 精灵战歌／开始波次

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；未取得本子操作完整 dev 交付证据，需补实现/接入与验收。

- **触发**：活动4180原塔防操作

- **效果与专属规则**：仅在原允许状态产生当前波敌军和计时

- **存储与异常**：活动ID、版本、账号/角色归属、周期与领取回执采用本活动源实现；先核对真实进度与库存，失败保留源已成功前缀，重复及并发不多领。若本操作只查询，应证明不产生进度或资产。

- **验收**：按本条独立操作核对原请求、窗口/ACK/通知、进度文档、资产及重登显示；覆盖活动不可用、资格不足及相应周期重置。

- **C# 依据**：[Activities03/GameServer.ElfDefenseRoutes03.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/Activities03/GameServer.ElfDefenseRoutes03.cs)

#### A-119 精灵战歌／波次结算

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；未取得本子操作完整 dev 交付证据，需补实现/接入与验收。

- **触发**：活动4180原塔防操作

- **效果与专属规则**：按实际存活及胜负进入下一波或结果

- **存储与异常**：活动ID、版本、账号/角色归属、周期与领取回执采用本活动源实现；先核对真实进度与库存，失败保留源已成功前缀，重复及并发不多领。若本操作只查询，应证明不产生进度或资产。

- **验收**：按本条独立操作核对原请求、窗口/ACK/通知、进度文档、资产及重登显示；覆盖活动不可用、资格不足及相应周期重置。

- **C# 依据**：[Activities03/GameServer.ElfDefenseRoutes03.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/Activities03/GameServer.ElfDefenseRoutes03.cs)

#### A-120 精灵战歌／奖励与兑换

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；未取得本子操作完整 dev 交付证据，需补实现/接入与验收。

- **触发**：活动4180原塔防操作

- **效果与专属规则**：按源结果、累计及凭据交付奖励

- **存储与异常**：活动ID、版本、账号/角色归属、周期与领取回执采用本活动源实现；先核对真实进度与库存，失败保留源已成功前缀，重复及并发不多领。若本操作只查询，应证明不产生进度或资产。

- **验收**：按本条独立操作核对原请求、窗口/ACK/通知、进度文档、资产及重登显示；覆盖活动不可用、资格不足及相应周期重置。

- **C# 依据**：[Activities03/GameServer.ElfDefenseRoutes03.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/Activities03/GameServer.ElfDefenseRoutes03.cs)

#### A-121 精灵战歌／退出清理

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；未取得本子操作完整 dev 交付证据，需补实现/接入与验收。

- **触发**：活动4180原塔防操作

- **效果与专属规则**：关闭后原临时战斗与长期进度分开处理

- **存储与异常**：活动ID、版本、账号/角色归属、周期与领取回执采用本活动源实现；先核对真实进度与库存，失败保留源已成功前缀，重复及并发不多领。若本操作只查询，应证明不产生进度或资产。

- **验收**：按本条独立操作核对原请求、窗口/ACK/通知、进度文档、资产及重登显示；覆盖活动不可用、资格不足及相应周期重置。

- **C# 依据**：[Activities03/GameServer.ElfDefenseRoutes03.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/Activities03/GameServer.ElfDefenseRoutes03.cs)

### 6.21 精灵宝戒与世界树

#### A-122 精灵宝戒与世界树／宝戒或世界树面板

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；未取得本子操作完整 dev 交付证据，需补实现/接入与验收。

- **触发**：活动4181/4182及宝戒物品

- **效果与专属规则**：读取真实账号进度、材料和阶段

- **存储与异常**：活动ID、版本、账号/角色归属、周期与领取回执采用本活动源实现；先核对真实进度与库存，失败保留源已成功前缀，重复及并发不多领。若本操作只查询，应证明不产生进度或资产。

- **验收**：按本条独立操作核对原请求、窗口/ACK/通知、进度文档、资产及重登显示；覆盖活动不可用、资格不足及相应周期重置。

- **C# 依据**：[GameServer.ElfTree.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.ElfTree.cs)

#### A-123 精灵宝戒与世界树／升级或合成

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；未取得本子操作完整 dev 交付证据，需补实现/接入与验收。

- **触发**：活动4181/4182及宝戒物品

- **效果与专属规则**：按原材料、任务和前置提升对应活动配置

- **存储与异常**：活动ID、版本、账号/角色归属、周期与领取回执采用本活动源实现；先核对真实进度与库存，失败保留源已成功前缀，重复及并发不多领。若本操作只查询，应证明不产生进度或资产。

- **验收**：按本条独立操作核对原请求、窗口/ACK/通知、进度文档、资产及重登显示；覆盖活动不可用、资格不足及相应周期重置。

- **C# 依据**：[GameServer.ElfTree.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.ElfTree.cs)

#### A-124 精灵宝戒与世界树／原生属性投影

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；未取得本子操作完整 dev 交付证据，需补实现/接入与验收。

- **触发**：活动4181/4182及宝戒物品

- **效果与专属规则**：将源允许的临时或穿戴效果应用到正确人物显示，不永久污染基础装备

- **存储与异常**：活动ID、版本、账号/角色归属、周期与领取回执采用本活动源实现；先核对真实进度与库存，失败保留源已成功前缀，重复及并发不多领。若本操作只查询，应证明不产生进度或资产。

- **验收**：按本条独立操作核对原请求、窗口/ACK/通知、进度文档、资产及重登显示；覆盖活动不可用、资格不足及相应周期重置。

- **C# 依据**：[GameServer.ElfTree.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.ElfTree.cs)

#### A-125 精灵宝戒与世界树／奖励领取

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；未取得本子操作完整 dev 交付证据，需补实现/接入与验收。

- **触发**：活动4181/4182及宝戒物品

- **效果与专属规则**：按阶段和凭据发奖

- **存储与异常**：活动ID、版本、账号/角色归属、周期与领取回执采用本活动源实现；先核对真实进度与库存，失败保留源已成功前缀，重复及并发不多领。若本操作只查询，应证明不产生进度或资产。

- **验收**：按本条独立操作核对原请求、窗口/ACK/通知、进度文档、资产及重登显示；覆盖活动不可用、资格不足及相应周期重置。

- **C# 依据**：[GameServer.ElfTree.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.ElfTree.cs)

#### A-126 精灵宝戒与世界树／活动关闭

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；未取得本子操作完整 dev 交付证据，需补实现/接入与验收。

- **触发**：活动4181/4182及宝戒物品

- **效果与专属规则**：停止新参与并按源处理已有物品、状态与显示

- **存储与异常**：活动ID、版本、账号/角色归属、周期与领取回执采用本活动源实现；先核对真实进度与库存，失败保留源已成功前缀，重复及并发不多领。若本操作只查询，应证明不产生进度或资产。

- **验收**：按本条独立操作核对原请求、窗口/ACK/通知、进度文档、资产及重登显示；覆盖活动不可用、资格不足及相应周期重置。

- **C# 依据**：[GameServer.ElfTree.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.ElfTree.cs)

### 6.22 精灵之森大冒险

#### A-127 精灵之森大冒险／森林入口

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；未取得本子操作完整 dev 交付证据，需补实现/接入与验收。

- **触发**：活动4188及专属副本

- **效果与专属规则**：校验原活动、角色和任务资格

- **存储与异常**：活动ID、版本、账号/角色归属、周期与领取回执采用本活动源实现；先核对真实进度与库存，失败保留源已成功前缀，重复及并发不多领。若本操作只查询，应证明不产生进度或资产。

- **验收**：按本条独立操作核对原请求、窗口/ACK/通知、进度文档、资产及重登显示；覆盖活动不可用、资格不足及相应周期重置。

- **C# 依据**：[GameServer.ElfForest.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.ElfForest.cs)

#### A-128 精灵之森大冒险／森林地图运行

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；未取得本子操作完整 dev 交付证据，需补实现/接入与验收。

- **触发**：活动4188及专属副本

- **效果与专属规则**：初始化并推进原怪物、机关、状态和切房

- **存储与异常**：活动ID、版本、账号/角色归属、周期与领取回执采用本活动源实现；先核对真实进度与库存，失败保留源已成功前缀，重复及并发不多领。若本操作只查询，应证明不产生进度或资产。

- **验收**：按本条独立操作核对原请求、窗口/ACK/通知、进度文档、资产及重登显示；覆盖活动不可用、资格不足及相应周期重置。

- **C# 依据**：[GameServer.ElfForest.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.ElfForest.cs)

#### A-129 精灵之森大冒险／森林死亡与完成

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；未取得本子操作完整 dev 交付证据，需补实现/接入与验收。

- **触发**：活动4188及专属副本

- **效果与专属规则**：按本次运行真实事实更新结果

- **存储与异常**：活动ID、版本、账号/角色归属、周期与领取回执采用本活动源实现；先核对真实进度与库存，失败保留源已成功前缀，重复及并发不多领。若本操作只查询，应证明不产生进度或资产。

- **验收**：按本条独立操作核对原请求、窗口/ACK/通知、进度文档、资产及重登显示；覆盖活动不可用、资格不足及相应周期重置。

- **C# 依据**：[GameServer.ElfForest.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.ElfForest.cs)

#### A-130 精灵之森大冒险／香料与补给

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；未取得本子操作完整 dev 交付证据，需补实现/接入与验收。

- **触发**：活动4188及专属副本

- **效果与专属规则**：消费原物品并在允许时点刷新效果

- **存储与异常**：活动ID、版本、账号/角色归属、周期与领取回执采用本活动源实现；先核对真实进度与库存，失败保留源已成功前缀，重复及并发不多领。若本操作只查询，应证明不产生进度或资产。

- **验收**：按本条独立操作核对原请求、窗口/ACK/通知、进度文档、资产及重登显示；覆盖活动不可用、资格不足及相应周期重置。

- **C# 依据**：[GameServer.ElfForest.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.ElfForest.cs)

#### A-131 精灵之森大冒险／结算领奖

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；未取得本子操作完整 dev 交付证据，需补实现/接入与验收。

- **触发**：活动4188及专属副本

- **效果与专属规则**：保存活动进度及奖励，保持失败恢复和重复结算限制

- **存储与异常**：活动ID、版本、账号/角色归属、周期与领取回执采用本活动源实现；先核对真实进度与库存，失败保留源已成功前缀，重复及并发不多领。若本操作只查询，应证明不产生进度或资产。

- **验收**：按本条独立操作核对原请求、窗口/ACK/通知、进度文档、资产及重登显示；覆盖活动不可用、资格不足及相应周期重置。

- **C# 依据**：[GameServer.ElfForest.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.ElfForest.cs)

### 6.23 周年世界树城镇与任务

#### A-132 周年世界树城镇与任务／活动城镇展示

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；未取得本子操作完整 dev 交付证据，需补实现/接入与验收。

- **触发**：WorldTreeStory.PortalEvent

- **效果与专属规则**：按活动可见状态展示原世界树入口和城镇信息

- **存储与异常**：活动ID、版本、账号/角色归属、周期与领取回执采用本活动源实现；先核对真实进度与库存，失败保留源已成功前缀，重复及并发不多领。若本操作只查询，应证明不产生进度或资产。

- **验收**：按本条独立操作核对原请求、窗口/ACK/通知、进度文档、资产及重登显示；覆盖活动不可用、资格不足及相应周期重置。

- **C# 依据**：[Activities03/GameServer.WorldTreeDisplay.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/Activities03/GameServer.WorldTreeDisplay.cs)

#### A-133 周年世界树城镇与任务／故事任务交互

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；未取得本子操作完整 dev 交付证据，需补实现/接入与验收。

- **触发**：WorldTreeStory.PortalEvent

- **效果与专属规则**：按源任务、NPC和阶段推进故事

- **存储与异常**：活动ID、版本、账号/角色归属、周期与领取回执采用本活动源实现；先核对真实进度与库存，失败保留源已成功前缀，重复及并发不多领。若本操作只查询，应证明不产生进度或资产。

- **验收**：按本条独立操作核对原请求、窗口/ACK/通知、进度文档、资产及重登显示；覆盖活动不可用、资格不足及相应周期重置。

- **C# 依据**：[Activities03/GameServer.WorldTreeDisplay.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/Activities03/GameServer.WorldTreeDisplay.cs)

#### A-134 周年世界树城镇与任务／通关事实发布

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；未取得本子操作完整 dev 交付证据，需补实现/接入与验收。

- **触发**：WorldTreeStory.PortalEvent

- **效果与专属规则**：只从原合格玩法事实触发活动进度

- **存储与异常**：活动ID、版本、账号/角色归属、周期与领取回执采用本活动源实现；先核对真实进度与库存，失败保留源已成功前缀，重复及并发不多领。若本操作只查询，应证明不产生进度或资产。

- **验收**：按本条独立操作核对原请求、窗口/ACK/通知、进度文档、资产及重登显示；覆盖活动不可用、资格不足及相应周期重置。

- **C# 依据**：[Activities03/GameServer.WorldTreeDisplay.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/Activities03/GameServer.WorldTreeDisplay.cs)

#### A-135 周年世界树城镇与任务／奖励或商店

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；未取得本子操作完整 dev 交付证据，需补实现/接入与验收。

- **触发**：WorldTreeStory.PortalEvent

- **效果与专属规则**：按原任务和商品目录交付或兑换

- **存储与异常**：活动ID、版本、账号/角色归属、周期与领取回执采用本活动源实现；先核对真实进度与库存，失败保留源已成功前缀，重复及并发不多领。若本操作只查询，应证明不产生进度或资产。

- **验收**：按本条独立操作核对原请求、窗口/ACK/通知、进度文档、资产及重登显示；覆盖活动不可用、资格不足及相应周期重置。

- **C# 依据**：[Activities03/GameServer.WorldTreeDisplay.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/Activities03/GameServer.WorldTreeDisplay.cs)

#### A-136 周年世界树城镇与任务／动态开关

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；未取得本子操作完整 dev 交付证据，需补实现/接入与验收。

- **触发**：WorldTreeStory.PortalEvent

- **效果与专属规则**：活动变化时增删相应窗口或入口，不借重发进城重新领奖

- **存储与异常**：活动ID、版本、账号/角色归属、周期与领取回执采用本活动源实现；先核对真实进度与库存，失败保留源已成功前缀，重复及并发不多领。若本操作只查询，应证明不产生进度或资产。

- **验收**：按本条独立操作核对原请求、窗口/ACK/通知、进度文档、资产及重登显示；覆盖活动不可用、资格不足及相应周期重置。

- **C# 依据**：[Activities03/GameServer.WorldTreeDisplay.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/Activities03/GameServer.WorldTreeDisplay.cs)

### 6.24 推荐通关与每周任务

#### A-137 推荐通关与每周任务／推荐地图资格

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；未取得本子操作完整 dev 交付证据，需补实现/接入与验收。

- **触发**：推荐地图真实战斗和活动2615

- **效果与专属规则**：按角色等级、主线任务及原地图范围认定一次有效入场

- **存储与异常**：活动ID、版本、账号/角色归属、周期与领取回执采用本活动源实现；先核对真实进度与库存，失败保留源已成功前缀，重复及并发不多领。若本操作只查询，应证明不产生进度或资产。

- **验收**：按本条独立操作核对原请求、窗口/ACK/通知、进度文档、资产及重登显示；覆盖活动不可用、资格不足及相应周期重置。

- **C# 依据**：[Activities03/GameServer.RecommendedTasks03.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/Activities03/GameServer.RecommendedTasks03.cs)

#### A-138 推荐通关与每周任务／通关事实

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；未取得本子操作完整 dev 交付证据，需补实现/接入与验收。

- **触发**：推荐地图真实战斗和活动2615

- **效果与专属规则**：仅真实有效清图后记推荐通关，不接收伪造的C46完成

- **存储与异常**：活动ID、版本、账号/角色归属、周期与领取回执采用本活动源实现；先核对真实进度与库存，失败保留源已成功前缀，重复及并发不多领。若本操作只查询，应证明不产生进度或资产。

- **验收**：按本条独立操作核对原请求、窗口/ACK/通知、进度文档、资产及重登显示；覆盖活动不可用、资格不足及相应周期重置。

- **C# 依据**：[Activities03/GameServer.RecommendedTasks03.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/Activities03/GameServer.RecommendedTasks03.cs)

#### A-139 推荐通关与每周任务／每日每周任务进度

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；未取得本子操作完整 dev 交付证据，需补实现/接入与验收。

- **触发**：推荐地图真实战斗和活动2615

- **效果与专属规则**：把相应事实写到正确账号、角色和周期字段

- **存储与异常**：活动ID、版本、账号/角色归属、周期与领取回执采用本活动源实现；先核对真实进度与库存，失败保留源已成功前缀，重复及并发不多领。若本操作只查询，应证明不产生进度或资产。

- **验收**：按本条独立操作核对原请求、窗口/ACK/通知、进度文档、资产及重登显示；覆盖活动不可用、资格不足及相应周期重置。

- **C# 依据**：[Activities03/GameServer.RecommendedTasks03.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/Activities03/GameServer.RecommendedTasks03.cs)

#### A-140 推荐通关与每周任务／任务奖励

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；未取得本子操作完整 dev 交付证据，需补实现/接入与验收。

- **触发**：推荐地图真实战斗和活动2615

- **效果与专属规则**：达成后按源交付奖励并记录领取

- **存储与异常**：活动ID、版本、账号/角色归属、周期与领取回执采用本活动源实现；先核对真实进度与库存，失败保留源已成功前缀，重复及并发不多领。若本操作只查询，应证明不产生进度或资产。

- **验收**：按本条独立操作核对原请求、窗口/ACK/通知、进度文档、资产及重登显示；覆盖活动不可用、资格不足及相应周期重置。

- **C# 依据**：[Activities03/GameServer.RecommendedTasks03.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/Activities03/GameServer.RecommendedTasks03.cs)

#### A-141 推荐通关与每周任务／异常与退出

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；未取得本子操作完整 dev 交付证据，需补实现/接入与验收。

- **触发**：推荐地图真实战斗和活动2615

- **效果与专属规则**：中途退场、重复结算和存档变化不会多计数

- **存储与异常**：活动ID、版本、账号/角色归属、周期与领取回执采用本活动源实现；先核对真实进度与库存，失败保留源已成功前缀，重复及并发不多领。若本操作只查询，应证明不产生进度或资产。

- **验收**：按本条独立操作核对原请求、窗口/ACK/通知、进度文档、资产及重登显示；覆盖活动不可用、资格不足及相应周期重置。

- **C# 依据**：[Activities03/GameServer.RecommendedTasks03.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/Activities03/GameServer.RecommendedTasks03.cs)

### 6.25 活动支线任务与商店

#### A-142 活动支线任务与商店／支线列表

- **最新验收状态（2026-12-30 六路恢复批）**：仅组件/静态证据；未证明真实宿主、持久状态或客户端完整响应。

- **优先级／状态**：P1；未取得本子操作完整 dev 交付证据，需补实现/接入与验收。

- **触发**：原活动支线和SideShops

- **效果与专属规则**：展示源登记的任务、条件、进度和奖励

- **存储与异常**：活动ID、版本、账号/角色归属、周期与领取回执采用本活动源实现；先核对真实进度与库存，失败保留源已成功前缀，重复及并发不多领。若本操作只查询，应证明不产生进度或资产。

- **验收**：按本条独立操作核对原请求、窗口/ACK/通知、进度文档、资产及重登显示；覆盖活动不可用、资格不足及相应周期重置。

- **C# 依据**：[Activities03/GameServer.SideMissions.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/Activities03/GameServer.SideMissions.cs)

#### A-143 活动支线任务与商店／任务事实累计

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；未取得本子操作完整 dev 交付证据，需补实现/接入与验收。

- **触发**：原活动支线和SideShops

- **效果与专属规则**：按原通关、收集、交互或像素事实增加对应进度

- **存储与异常**：活动ID、版本、账号/角色归属、周期与领取回执采用本活动源实现；先核对真实进度与库存，失败保留源已成功前缀，重复及并发不多领。若本操作只查询，应证明不产生进度或资产。

- **验收**：按本条独立操作核对原请求、窗口/ACK/通知、进度文档、资产及重登显示；覆盖活动不可用、资格不足及相应周期重置。

- **C# 依据**：[Activities03/GameServer.SideMissions.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/Activities03/GameServer.SideMissions.cs)

#### A-144 活动支线任务与商店／支线奖励领取

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；未取得本子操作完整 dev 交付证据，需补实现/接入与验收。

- **触发**：原活动支线和SideShops

- **效果与专属规则**：按任务和周期保存领取及资产

- **存储与异常**：活动ID、版本、账号/角色归属、周期与领取回执采用本活动源实现；先核对真实进度与库存，失败保留源已成功前缀，重复及并发不多领。若本操作只查询，应证明不产生进度或资产。

- **验收**：按本条独立操作核对原请求、窗口/ACK/通知、进度文档、资产及重登显示；覆盖活动不可用、资格不足及相应周期重置。

- **C# 依据**：[Activities03/GameServer.SideMissions.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/Activities03/GameServer.SideMissions.cs)

#### A-145 活动支线任务与商店／支线商店兑换

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；未取得本子操作完整 dev 交付证据，需补实现/接入与验收。

- **触发**：原活动支线和SideShops

- **效果与专属规则**：校验原商品、限购和活动币后兑换

- **存储与异常**：活动ID、版本、账号/角色归属、周期与领取回执采用本活动源实现；先核对真实进度与库存，失败保留源已成功前缀，重复及并发不多领。若本操作只查询，应证明不产生进度或资产。

- **验收**：按本条独立操作核对原请求、窗口/ACK/通知、进度文档、资产及重登显示；覆盖活动不可用、资格不足及相应周期重置。

- **C# 依据**：[Activities03/GameServer.SideMissions.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/Activities03/GameServer.SideMissions.cs)

#### A-146 活动支线任务与商店／跨活动隔离

- **最新验收状态（2026-12-29 暂停）**：仅独立组件或静态证据；真实入口/整项验收未闭环。

- **优先级／状态**：P1；未取得本子操作完整 dev 交付证据，需补实现/接入与验收。

- **触发**：原活动支线和SideShops

- **效果与专属规则**：不同活动共享opcode时仍使用各自账本与回执

- **存储与异常**：活动ID、版本、账号/角色归属、周期与领取回执采用本活动源实现；先核对真实进度与库存，失败保留源已成功前缀，重复及并发不多领。若本操作只查询，应证明不产生进度或资产。

- **验收**：按本条独立操作核对原请求、窗口/ACK/通知、进度文档、资产及重登显示；覆盖活动不可用、资格不足及相应周期重置。

- **C# 依据**：[Activities03/GameServer.SideMissions.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/Activities03/GameServer.SideMissions.cs)

### 6.26 活动统一邮件奖励

#### A-147 活动统一邮件奖励／奖励队列

- **最新验收状态（2026-12-29 暂停）**：仅独立组件或静态证据；真实入口/整项验收未闭环。

- **优先级／状态**：P1；未取得本子操作完整 dev 交付证据，需补实现/接入与验收。

- **触发**：活动定时和领取后的邮件交付

- **效果与专属规则**：将应发但未能即时交付的源奖励保持在正确来源队列

- **存储与异常**：活动ID、版本、账号/角色归属、周期与领取回执采用本活动源实现；先核对真实进度与库存，失败保留源已成功前缀，重复及并发不多领。若本操作只查询，应证明不产生进度或资产。

- **验收**：按本条独立操作核对原请求、窗口/ACK/通知、进度文档、资产及重登显示；覆盖活动不可用、资格不足及相应周期重置。

- **C# 依据**：[Activities03/GameServer.RewardMail03.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/Activities03/GameServer.RewardMail03.cs)

#### A-148 活动统一邮件奖励／邮件容量限制

- **最新验收状态（2026-12-29 暂停）**：仅独立组件或静态证据；真实入口/整项验收未闭环。

- **优先级／状态**：P1；未取得本子操作完整 dev 交付证据，需补实现/接入与验收。

- **触发**：活动定时和领取后的邮件交付

- **效果与专属规则**：采用源邮件容量、批次和附件上限，不删除仍有效邮件腾位

- **存储与异常**：活动ID、版本、账号/角色归属、周期与领取回执采用本活动源实现；先核对真实进度与库存，失败保留源已成功前缀，重复及并发不多领。若本操作只查询，应证明不产生进度或资产。

- **验收**：按本条独立操作核对原请求、窗口/ACK/通知、进度文档、资产及重登显示；覆盖活动不可用、资格不足及相应周期重置。

- **C# 依据**：[Activities03/GameServer.RewardMail03.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/Activities03/GameServer.RewardMail03.cs)

#### A-149 活动统一邮件奖励／重试补发

- **最新验收状态（2026-12-29 暂停）**：实际窄范围已验；整项其余场景未当然闭环。

- **优先级／状态**：P1；未取得本子操作完整 dev 交付证据，需补实现/接入与验收。

- **触发**：活动定时和领取后的邮件交付

- **效果与专属规则**：重登或后续触发时只补未完成投递

- **存储与异常**：活动ID、版本、账号/角色归属、周期与领取回执采用本活动源实现；先核对真实进度与库存，失败保留源已成功前缀，重复及并发不多领。若本操作只查询，应证明不产生进度或资产。

- **验收**：按本条独立操作核对原请求、窗口/ACK/通知、进度文档、资产及重登显示；覆盖活动不可用、资格不足及相应周期重置。

- **C# 依据**：[Activities03/GameServer.RewardMail03.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/Activities03/GameServer.RewardMail03.cs)

#### A-150 活动统一邮件奖励／重复凭据

- **最新验收状态（2026-12-29 暂停）**：实际窄范围已验；整项其余场景未当然闭环。

- **优先级／状态**：P1；未取得本子操作完整 dev 交付证据，需补实现/接入与验收。

- **触发**：活动定时和领取后的邮件交付

- **效果与专属规则**：相同来源与周期只投递一次

- **存储与异常**：活动ID、版本、账号/角色归属、周期与领取回执采用本活动源实现；先核对真实进度与库存，失败保留源已成功前缀，重复及并发不多领。若本操作只查询，应证明不产生进度或资产。

- **验收**：按本条独立操作核对原请求、窗口/ACK/通知、进度文档、资产及重登显示；覆盖活动不可用、资格不足及相应周期重置。

- **C# 依据**：[Activities03/GameServer.RewardMail03.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/Activities03/GameServer.RewardMail03.cs)

#### A-151 活动统一邮件奖励／原时间与文字

- **最新验收状态（2026-12-29 暂停）**：仅独立组件或静态证据；真实入口/整项验收未闭环。

- **优先级／状态**：P1；未取得本子操作完整 dev 交付证据，需补实现/接入与验收。

- **触发**：活动定时和领取后的邮件交付

- **效果与专属规则**：标题、正文、创建及过期采样和附件元数据与源一致

- **存储与异常**：活动ID、版本、账号/角色归属、周期与领取回执采用本活动源实现；先核对真实进度与库存，失败保留源已成功前缀，重复及并发不多领。若本操作只查询，应证明不产生进度或资产。

- **验收**：按本条独立操作核对原请求、窗口/ACK/通知、进度文档、资产及重登显示；覆盖活动不可用、资格不足及相应周期重置。

- **C# 依据**：[Activities03/GameServer.RewardMail03.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/Activities03/GameServer.RewardMail03.cs)

### 6.27 活动名望与特殊门槛

#### A-152 活动名望与特殊门槛／动态资格显示

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；未取得本子操作完整 dev 交付证据，需补实现/接入与验收。

- **触发**：成长及特殊活动入场

- **效果与专属规则**：按原名望、等级、职业和前置决定入口可用

- **存储与异常**：活动ID、版本、账号/角色归属、周期与领取回执采用本活动源实现；先核对真实进度与库存，失败保留源已成功前缀，重复及并发不多领。若本操作只查询，应证明不产生进度或资产。

- **验收**：按本条独立操作核对原请求、窗口/ACK/通知、进度文档、资产及重登显示；覆盖活动不可用、资格不足及相应周期重置。

- **C# 依据**：[GameServer.GrowthDungeons.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.GrowthDungeons.cs)

#### A-153 活动名望与特殊门槛／实际入场再校验

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；未取得本子操作完整 dev 交付证据，需补实现/接入与验收。

- **触发**：成长及特殊活动入场

- **效果与专属规则**：页面曾显示可进不免除提交时的实时资格检查

- **存储与异常**：活动ID、版本、账号/角色归属、周期与领取回执采用本活动源实现；先核对真实进度与库存，失败保留源已成功前缀，重复及并发不多领。若本操作只查询，应证明不产生进度或资产。

- **验收**：按本条独立操作核对原请求、窗口/ACK/通知、进度文档、资产及重登显示；覆盖活动不可用、资格不足及相应周期重置。

- **C# 依据**：[GameServer.GrowthDungeons.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.GrowthDungeons.cs)

#### A-154 活动名望与特殊门槛／不足提示

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；未取得本子操作完整 dev 交付证据，需补实现/接入与验收。

- **触发**：成长及特殊活动入场

- **效果与专属规则**：给出源反馈而不扣票或启动运行

- **存储与异常**：活动ID、版本、账号/角色归属、周期与领取回执采用本活动源实现；先核对真实进度与库存，失败保留源已成功前缀，重复及并发不多领。若本操作只查询，应证明不产生进度或资产。

- **验收**：按本条独立操作核对原请求、窗口/ACK/通知、进度文档、资产及重登显示；覆盖活动不可用、资格不足及相应周期重置。

- **C# 依据**：[GameServer.GrowthDungeons.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.GrowthDungeons.cs)

#### A-155 活动名望与特殊门槛／资格变化

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；未取得本子操作完整 dev 交付证据，需补实现/接入与验收。

- **触发**：成长及特殊活动入场

- **效果与专属规则**：换装、升级、任务改变后原入口与原生属性重新同步

- **存储与异常**：活动ID、版本、账号/角色归属、周期与领取回执采用本活动源实现；先核对真实进度与库存，失败保留源已成功前缀，重复及并发不多领。若本操作只查询，应证明不产生进度或资产。

- **验收**：按本条独立操作核对原请求、窗口/ACK/通知、进度文档、资产及重登显示；覆盖活动不可用、资格不足及相应周期重置。

- **C# 依据**：[GameServer.GrowthDungeons.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.GrowthDungeons.cs)

<a id="dungeons"></a>

## 7. 地图及特殊玩法：按独立阶段交付

每个家族的入场、运行、结算恢复分开编号。入场阶段必须列全实际难度与模式；运行阶段必须列全该家族地图/房间/交互目录；结算阶段必须分别覆盖成功、失败、主动退出、断线及续关中源存在的路径。这里不新增 C# 未实现机制。

### 7.1 教程与初始主线房间

#### D-001 教程与初始主线房间／资格、入口与运行创建

- **最新验收状态（2026-12-29 暂停）**：实际窄范围已验；整项其余场景未当然闭环。

- **优先级／状态**：P0；基础或部分路径已有，本家族完整目录和阶段仍需补齐验收。

- **应达到的效果**：按原职业、教程待处理状态和任务路由启动，保留空心跳与有效就绪的区别

- **阶段验收**：开选择页不启动运行；合法进入后原入口包和门票/次数扣除时点一致；错误资格和重复入场不生成第二个运行。

- **状态与依赖**：先具备第 3 节权威、时间、资产和独立提交机制；只采用该家族当前运行，不能复用另一普通/团本家族的次数或牌局。具体门票、奖励和拓扑以冻结源目录为准。

- **C# 依据**：[GameServer.Tutorials.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.Tutorials.cs)

#### D-002 教程与初始主线房间／房间、机制与进度推进

- **最新验收状态（2026-12-29 暂停）**：实际窄范围已验；整项其余场景未当然闭环。

- **优先级／状态**：P0；基础或部分路径已有，本家族完整目录和阶段仍需补齐验收。

- **应达到的效果**：按完整TutorialCatalog推进初始地图、NPC、药剂、Boss检查和剧情过场，非7115教程不重复发布会导致原客户端异常的用户状态

- **阶段验收**：按实际目录逐房间、逐模式核对加载、交互、移动、怪物与进度；旧房间/非成员/错误阶段请求不能推进本局。

- **状态与依赖**：先具备第 3 节权威、时间、资产和独立提交机制；只采用该家族当前运行，不能复用另一普通/团本家族的次数或牌局。具体门票、奖励和拓扑以冻结源目录为准。

- **C# 依据**：[GameServer.Tutorials.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.Tutorials.cs)

#### D-003 教程与初始主线房间／结算、退出与恢复

- **最新验收状态（2026-12-29 暂停）**：实际窄范围已验；整项其余场景未当然闭环。

- **优先级／状态**：P0；基础或部分路径已有，本家族完整目录和阶段仍需补齐验收。

- **应达到的效果**：完成券投影、任务、等级与技能按原时点更新，重复过场及重新登录不多发奖励

- **阶段验收**：逐项比对奖励、次数、疲劳、钱包、背包、邮件、任务/活动事实和最终落点；成功后重复结束不多发，失败重试与源前缀一致。

- **状态与依赖**：先具备第 3 节权威、时间、资产和独立提交机制；只采用该家族当前运行，不能复用另一普通/团本家族的次数或牌局。具体门票、奖励和拓扑以冻结源目录为准。

- **C# 依据**：[GameServer.Tutorials.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.Tutorials.cs)

### 7.2 全职业主线剧情地图

#### D-004 全职业主线剧情地图／资格、入口与运行创建

- **最新验收状态（2026-12-29 暂停）**：实际窄范围已验；整项其余场景未当然闭环。 #220 等普通 3145 已有真实合法进入范围；非全职业地图目录。

- **优先级／状态**：P0；基础或部分路径已有，本家族完整目录和阶段仍需补齐验收。

- **应达到的效果**：按完整任务目录、职业等级和父子步骤选择对应剧情图，不只覆盖job9

- **阶段验收**：开选择页不启动运行；合法进入后原入口包和门票/次数扣除时点一致；错误资格和重复入场不生成第二个运行。

- **状态与依赖**：先具备第 3 节权威、时间、资产和独立提交机制；只采用该家族当前运行，不能复用另一普通/团本家族的次数或牌局。具体门票、奖励和拓扑以冻结源目录为准。

- **C# 依据**：[GameServer.StoryEntry.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.StoryEntry.cs)

#### D-005 全职业主线剧情地图／房间、机制与进度推进

- **最新验收状态（2026-12-29 暂停）**：实际窄范围已验；整项其余场景未当然闭环。 #220 等实际普通房间进度，仅已验证路线。

- **优先级／状态**：P0；基础或部分路径已有，本家族完整目录和阶段仍需补齐验收。

- **应达到的效果**：处理原扩展房间、脚本怪物、交互对象、剧情对白、传送与专用出口

- **阶段验收**：按实际目录逐房间、逐模式核对加载、交互、移动、怪物与进度；旧房间/非成员/错误阶段请求不能推进本局。

- **状态与依赖**：先具备第 3 节权威、时间、资产和独立提交机制；只采用该家族当前运行，不能复用另一普通/团本家族的次数或牌局。具体门票、奖励和拓扑以冻结源目录为准。

- **C# 依据**：[GameServer.StoryEntry.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.StoryEntry.cs)

#### D-006 全职业主线剧情地图／结算、退出与恢复

- **最新验收状态（2026-12-29 暂停）**：实际窄范围已验；整项其余场景未当然闭环。 #220 等实际普通结算与返回；#356 仅补源端回城状态观察。

- **优先级／状态**：P0；基础或部分路径已有，本家族完整目录和阶段仍需补齐验收。

- **应达到的效果**：奖励、任务物品、剧情完成与重试恢复使用各自凭据，不能把剧情图当普通通关统一发经验

- **阶段验收**：逐项比对奖励、次数、疲劳、钱包、背包、邮件、任务/活动事实和最终落点；成功后重复结束不多发，失败重试与源前缀一致。

- **状态与依赖**：先具备第 3 节权威、时间、资产和独立提交机制；只采用该家族当前运行，不能复用另一普通/团本家族的次数或牌局。具体门票、奖励和拓扑以冻结源目录为准。

- **C# 依据**：[GameServer.StoryEntry.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.StoryEntry.cs)

### 7.3 普通副本完整目录

#### D-007 普通副本完整目录／资格、入口与运行创建

- **最新验收状态（2026-12-29 暂停）**：实际窄范围已验；整项其余场景未当然闭环。

- **优先级／状态**：P0；基础或部分路径已有，本家族完整目录和阶段仍需补齐验收。

- **应达到的效果**：按实际门、区域、任务、难度、等级和疲劳支持全部源允许的普通地图

- **阶段验收**：开选择页不启动运行；合法进入后原入口包和门票/次数扣除时点一致；错误资格和重复入场不生成第二个运行。

- **状态与依赖**：先具备第 3 节权威、时间、资产和独立提交机制；只采用该家族当前运行，不能复用另一普通/团本家族的次数或牌局。具体门票、奖励和拓扑以冻结源目录为准。

- **C# 依据**：[GameServer.ExtendedRooms.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.ExtendedRooms.cs)

#### D-008 普通副本完整目录／房间、机制与进度推进

- **最新验收状态（2026-12-29 暂停）**：实际窄范围已验；整项其余场景未当然闭环。

- **优先级／状态**：P0；基础或部分路径已有，本家族完整目录和阶段仍需补齐验收。

- **应达到的效果**：加载完整房间拓扑、怪物、Boss、传送门和允许的切房顺序，保持当前房间权威

- **阶段验收**：按实际目录逐房间、逐模式核对加载、交互、移动、怪物与进度；旧房间/非成员/错误阶段请求不能推进本局。

- **状态与依赖**：先具备第 3 节权威、时间、资产和独立提交机制；只采用该家族当前运行，不能复用另一普通/团本家族的次数或牌局。具体门票、奖励和拓扑以冻结源目录为准。

- **C# 依据**：[GameServer.ExtendedRooms.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.ExtendedRooms.cs)

#### D-009 普通副本完整目录／结算、退出与恢复

- **最新验收状态（2026-12-29 暂停）**：实际窄范围已验；整项其余场景未当然闭环。

- **优先级／状态**：P0；基础或部分路径已有，本家族完整目录和阶段仍需补齐验收。

- **应达到的效果**：按各图原奖励与掉落数据结算，不能只验证普通3后声称所有普通图已接

- **阶段验收**：逐项比对奖励、次数、疲劳、钱包、背包、邮件、任务/活动事实和最终落点；成功后重复结束不多发，失败重试与源前缀一致。

- **状态与依赖**：先具备第 3 节权威、时间、资产和独立提交机制；只采用该家族当前运行，不能复用另一普通/团本家族的次数或牌局。具体门票、奖励和拓扑以冻结源目录为准。

- **C# 依据**：[GameServer.ExtendedRooms.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.ExtendedRooms.cs)

### 7.4 智慧引导与智慧相关地图

#### D-010 智慧引导与智慧相关地图／资格、入口与运行创建

- **最新验收状态（2026-12-30 证据复核）**：已有实际窄范围证据；来自既有已合并专项，不是本批新增业务完成，其他范围仍开放。

- **优先级／状态**：P1；需核对现有组件，补齐原生宿主对应玩法及独立阶段验收。

- **应达到的效果**：校验原前置、门票或引导资源和选图状态

- **阶段验收**：开选择页不启动运行；合法进入后原入口包和门票/次数扣除时点一致；错误资格和重复入场不生成第二个运行。

- **状态与依赖**：先具备第 3 节权威、时间、资产和独立提交机制；只采用该家族当前运行，不能复用另一普通/团本家族的次数或牌局。具体门票、奖励和拓扑以冻结源目录为准。

- **C# 依据**：[GameServer.Wisdom.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.Wisdom.cs)

#### D-011 智慧引导与智慧相关地图／房间、机制与进度推进

- **最新验收状态（2026-12-30 证据复核）**：已有实际窄范围证据；来自既有已合并专项，不是本批新增业务完成，其他范围仍开放。

- **优先级／状态**：P1；需核对现有组件，补齐原生宿主对应玩法及独立阶段验收。

- **应达到的效果**：按原地图、特殊掉落池和房间推进规则执行，只有有效怪物和通关才触发奖励

- **阶段验收**：按实际目录逐房间、逐模式核对加载、交互、移动、怪物与进度；旧房间/非成员/错误阶段请求不能推进本局。

- **状态与依赖**：先具备第 3 节权威、时间、资产和独立提交机制；只采用该家族当前运行，不能复用另一普通/团本家族的次数或牌局。具体门票、奖励和拓扑以冻结源目录为准。

- **C# 依据**：[GameServer.Wisdom.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.Wisdom.cs)

#### D-012 智慧引导与智慧相关地图／结算、退出与恢复

- **最新验收状态（2026-12-30 证据复核）**：已有实际窄范围证据；来自既有已合并专项，不是本批新增业务完成，其他范围仍开放。

- **优先级／状态**：P1；需核对现有组件，补齐原生宿主对应玩法及独立阶段验收。

- **应达到的效果**：独立保存门票、清图与产物回执，异常退出及重复拾取不重新生成奖励

- **阶段验收**：逐项比对奖励、次数、疲劳、钱包、背包、邮件、任务/活动事实和最终落点；成功后重复结束不多发，失败重试与源前缀一致。

- **状态与依赖**：先具备第 3 节权威、时间、资产和独立提交机制；只采用该家族当前运行，不能复用另一普通/团本家族的次数或牌局。具体门票、奖励和拓扑以冻结源目录为准。

- **C# 依据**：[GameServer.Wisdom.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.Wisdom.cs)

### 7.5 观察者追踪和终末相关玩法

#### D-013 观察者追踪和终末相关玩法／资格、入口与运行创建

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；需核对现有组件，补齐原生宿主对应玩法及独立阶段验收。

- **应达到的效果**：按原Watcher进度、前置和入口资源认定资格

- **阶段验收**：开选择页不启动运行；合法进入后原入口包和门票/次数扣除时点一致；错误资格和重复入场不生成第二个运行。

- **状态与依赖**：先具备第 3 节权威、时间、资产和独立提交机制；只采用该家族当前运行，不能复用另一普通/团本家族的次数或牌局。具体门票、奖励和拓扑以冻结源目录为准。

- **C# 依据**：[GameServer.WatcherPursuit.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.WatcherPursuit.cs)

#### D-014 观察者追踪和终末相关玩法／房间、机制与进度推进

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；需核对现有组件，补齐原生宿主对应玩法及独立阶段验收。

- **应达到的效果**：原进度条、特殊触发、地图切换和目标怪物使用同一运行状态

- **阶段验收**：按实际目录逐房间、逐模式核对加载、交互、移动、怪物与进度；旧房间/非成员/错误阶段请求不能推进本局。

- **状态与依赖**：先具备第 3 节权威、时间、资产和独立提交机制；只采用该家族当前运行，不能复用另一普通/团本家族的次数或牌局。具体门票、奖励和拓扑以冻结源目录为准。

- **C# 依据**：[GameServer.WatcherPursuit.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.WatcherPursuit.cs)

#### D-015 观察者追踪和终末相关玩法／结算、退出与恢复

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；需核对现有组件，补齐原生宿主对应玩法及独立阶段验收。

- **应达到的效果**：结算与进度消耗同步；旧运行回报不能再次增加追踪或发奖

- **阶段验收**：逐项比对奖励、次数、疲劳、钱包、背包、邮件、任务/活动事实和最终落点；成功后重复结束不多发，失败重试与源前缀一致。

- **状态与依赖**：先具备第 3 节权威、时间、资产和独立提交机制；只采用该家族当前运行，不能复用另一普通/团本家族的次数或牌局。具体门票、奖励和拓扑以冻结源目录为准。

- **C# 依据**：[GameServer.WatcherPursuit.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.WatcherPursuit.cs)

### 7.6 魔界大战特殊副本

#### D-016 魔界大战特殊副本／资格、入口与运行创建

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；需核对现有组件，补齐原生宿主对应玩法及独立阶段验收。

- **应达到的效果**：使用源对应特殊副本目录及任务、次数、门票和队伍门槛

- **阶段验收**：开选择页不启动运行；合法进入后原入口包和门票/次数扣除时点一致；错误资格和重复入场不生成第二个运行。

- **状态与依赖**：先具备第 3 节权威、时间、资产和独立提交机制；只采用该家族当前运行，不能复用另一普通/团本家族的次数或牌局。具体门票、奖励和拓扑以冻结源目录为准。

- **C# 依据**：[GameServer.SpecialDungeons.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.SpecialDungeons.cs)

#### D-017 魔界大战特殊副本／房间、机制与进度推进

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；需核对现有组件，补齐原生宿主对应玩法及独立阶段验收。

- **应达到的效果**：按原区域、房间与战斗机制推进，保留专门的剧情、加载和特殊对象

- **阶段验收**：按实际目录逐房间、逐模式核对加载、交互、移动、怪物与进度；旧房间/非成员/错误阶段请求不能推进本局。

- **状态与依赖**：先具备第 3 节权威、时间、资产和独立提交机制；只采用该家族当前运行，不能复用另一普通/团本家族的次数或牌局。具体门票、奖励和拓扑以冻结源目录为准。

- **C# 依据**：[GameServer.SpecialDungeons.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.SpecialDungeons.cs)

#### D-018 魔界大战特殊副本／结算、退出与恢复

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；需核对现有组件，补齐原生宿主对应玩法及独立阶段验收。

- **应达到的效果**：清图奖励、护石符文产物和退出计次按源，断线重进与重复结束有确定结果

- **阶段验收**：逐项比对奖励、次数、疲劳、钱包、背包、邮件、任务/活动事实和最终落点；成功后重复结束不多发，失败重试与源前缀一致。

- **状态与依赖**：先具备第 3 节权威、时间、资产和独立提交机制；只采用该家族当前运行，不能复用另一普通/团本家族的次数或牌局。具体门票、奖励和拓扑以冻结源目录为准。

- **C# 依据**：[GameServer.SpecialDungeons.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.SpecialDungeons.cs)

### 7.7 洞察之眼

#### D-019 洞察之眼／资格、入口与运行创建

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；需核对现有组件，补齐原生宿主对应玩法及独立阶段验收。

- **应达到的效果**：按原大厅、队伍、入场及次数限制启动，先完成原Movie或准备步骤

- **阶段验收**：开选择页不启动运行；合法进入后原入口包和门票/次数扣除时点一致；错误资格和重复入场不生成第二个运行。

- **状态与依赖**：先具备第 3 节权威、时间、资产和独立提交机制；只采用该家族当前运行，不能复用另一普通/团本家族的次数或牌局。具体门票、奖励和拓扑以冻结源目录为准。

- **C# 依据**：[GameServer.OculusFlow.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.OculusFlow.cs)

#### D-020 洞察之眼／房间、机制与进度推进

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；需核对现有组件，补齐原生宿主对应玩法及独立阶段验收。

- **应达到的效果**：实现原大厅准备、过场、房间阶段和专用运行路由，不以普通副本流程跳过过场

- **阶段验收**：按实际目录逐房间、逐模式核对加载、交互、移动、怪物与进度；旧房间/非成员/错误阶段请求不能推进本局。

- **状态与依赖**：先具备第 3 节权威、时间、资产和独立提交机制；只采用该家族当前运行，不能复用另一普通/团本家族的次数或牌局。具体门票、奖励和拓扑以冻结源目录为准。

- **C# 依据**：[GameServer.OculusFlow.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.OculusFlow.cs)

#### D-021 洞察之眼／结算、退出与恢复

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；需核对现有组件，补齐原生宿主对应玩法及独立阶段验收。

- **应达到的效果**：完成、失败、离队和断线分别清理运行，原奖励及次数不能重复结算

- **阶段验收**：逐项比对奖励、次数、疲劳、钱包、背包、邮件、任务/活动事实和最终落点；成功后重复结束不多发，失败重试与源前缀一致。

- **状态与依赖**：先具备第 3 节权威、时间、资产和独立提交机制；只采用该家族当前运行，不能复用另一普通/团本家族的次数或牌局。具体门票、奖励和拓扑以冻结源目录为准。

- **C# 依据**：[GameServer.OculusFlow.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.OculusFlow.cs)

### 7.8 流放者山脉

#### D-022 流放者山脉／资格、入口与运行创建

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；需核对现有组件，补齐原生宿主对应玩法及独立阶段验收。

- **应达到的效果**：校验原前置、门票、难度、队伍和可用次数

- **阶段验收**：开选择页不启动运行；合法进入后原入口包和门票/次数扣除时点一致；错误资格和重复入场不生成第二个运行。

- **状态与依赖**：先具备第 3 节权威、时间、资产和独立提交机制；只采用该家族当前运行，不能复用另一普通/团本家族的次数或牌局。具体门票、奖励和拓扑以冻结源目录为准。

- **C# 依据**：[GameServer.Exile.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.Exile.cs)

#### D-023 流放者山脉／房间、机制与进度推进

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；需核对现有组件，补齐原生宿主对应玩法及独立阶段验收。

- **应达到的效果**：按实际布局和房间规则执行C37/C45/C39，保持专门运行状态及机关

- **阶段验收**：按实际目录逐房间、逐模式核对加载、交互、移动、怪物与进度；旧房间/非成员/错误阶段请求不能推进本局。

- **状态与依赖**：先具备第 3 节权威、时间、资产和独立提交机制；只采用该家族当前运行，不能复用另一普通/团本家族的次数或牌局。具体门票、奖励和拓扑以冻结源目录为准。

- **C# 依据**：[GameServer.Exile.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.Exile.cs)

#### D-024 流放者山脉／结算、退出与恢复

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；需核对现有组件，补齐原生宿主对应玩法及独立阶段验收。

- **应达到的效果**：按原结算与重试邮件规则给奖，重试凭据、失败退出和材料消耗一致

- **阶段验收**：逐项比对奖励、次数、疲劳、钱包、背包、邮件、任务/活动事实和最终落点；成功后重复结束不多发，失败重试与源前缀一致。

- **状态与依赖**：先具备第 3 节权威、时间、资产和独立提交机制；只采用该家族当前运行，不能复用另一普通/团本家族的次数或牌局。具体门票、奖励和拓扑以冻结源目录为准。

- **C# 依据**：[GameServer.Exile.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.Exile.cs)

### 7.9 黑鸦之境

#### D-025 黑鸦之境／资格、入口与运行创建

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；需核对现有组件，补齐原生宿主对应玩法及独立阶段验收。

- **应达到的效果**：按原C1851及入口条件建立正确黑鸦运行

- **阶段验收**：开选择页不启动运行；合法进入后原入口包和门票/次数扣除时点一致；错误资格和重复入场不生成第二个运行。

- **状态与依赖**：先具备第 3 节权威、时间、资产和独立提交机制；只采用该家族当前运行，不能复用另一普通/团本家族的次数或牌局。具体门票、奖励和拓扑以冻结源目录为准。

- **C# 依据**：[GameServer.BlackCrow.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.BlackCrow.cs)

#### D-026 黑鸦之境／房间、机制与进度推进

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；需核对现有组件，补齐原生宿主对应玩法及独立阶段验收。

- **应达到的效果**：实现原路线选择、救援、房间状态和C1852/1853操作，不能由客户端直接决定完成

- **阶段验收**：按实际目录逐房间、逐模式核对加载、交互、移动、怪物与进度；旧房间/非成员/错误阶段请求不能推进本局。

- **状态与依赖**：先具备第 3 节权威、时间、资产和独立提交机制；只采用该家族当前运行，不能复用另一普通/团本家族的次数或牌局。具体门票、奖励和拓扑以冻结源目录为准。

- **C# 依据**：[GameServer.BlackCrow.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.BlackCrow.cs)

#### D-027 黑鸦之境／结算、退出与恢复

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；需核对现有组件，补齐原生宿主对应玩法及独立阶段验收。

- **应达到的效果**：按原路线和本次完成度结算，保存次数、奖励和退出状态，旧路线回报拒绝

- **阶段验收**：逐项比对奖励、次数、疲劳、钱包、背包、邮件、任务/活动事实和最终落点；成功后重复结束不多发，失败重试与源前缀一致。

- **状态与依赖**：先具备第 3 节权威、时间、资产和独立提交机制；只采用该家族当前运行，不能复用另一普通/团本家族的次数或牌局。具体门票、奖励和拓扑以冻结源目录为准。

- **C# 依据**：[GameServer.BlackCrow.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.BlackCrow.cs)

### 7.10 希洛克征战与挑战

#### D-028 希洛克征战与挑战／资格、入口与运行创建

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；需核对现有组件，补齐原生宿主对应玩法及独立阶段验收。

- **应达到的效果**：按角色资格、难度、前置和源次数范围进入

- **阶段验收**：开选择页不启动运行；合法进入后原入口包和门票/次数扣除时点一致；错误资格和重复入场不生成第二个运行。

- **状态与依赖**：先具备第 3 节权威、时间、资产和独立提交机制；只采用该家族当前运行，不能复用另一普通/团本家族的次数或牌局。具体门票、奖励和拓扑以冻结源目录为准。

- **C# 依据**：[GameServer.SiroccoChallenge.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.SiroccoChallenge.cs)

#### D-029 希洛克征战与挑战／房间、机制与进度推进

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；需核对现有组件，补齐原生宿主对应玩法及独立阶段验收。

- **应达到的效果**：原房间拓扑、阶段条件、连锁路线和战斗事件正确推进

- **阶段验收**：按实际目录逐房间、逐模式核对加载、交互、移动、怪物与进度；旧房间/非成员/错误阶段请求不能推进本局。

- **状态与依赖**：先具备第 3 节权威、时间、资产和独立提交机制；只采用该家族当前运行，不能复用另一普通/团本家族的次数或牌局。具体门票、奖励和拓扑以冻结源目录为准。

- **C# 依据**：[GameServer.SiroccoChallenge.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.SiroccoChallenge.cs)

#### D-030 希洛克征战与挑战／结算、退出与恢复

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；需核对现有组件，补齐原生宿主对应玩法及独立阶段验收。

- **应达到的效果**：各阶段、账号角色次数和奖励按源，失败、重进和重复请求不跳阶段

- **阶段验收**：逐项比对奖励、次数、疲劳、钱包、背包、邮件、任务/活动事实和最终落点；成功后重复结束不多发，失败重试与源前缀一致。

- **状态与依赖**：先具备第 3 节权威、时间、资产和独立提交机制；只采用该家族当前运行，不能复用另一普通/团本家族的次数或牌局。具体门票、奖励和拓扑以冻结源目录为准。

- **C# 依据**：[GameServer.SiroccoChallenge.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.SiroccoChallenge.cs)

### 7.11 希洛克团队模式

#### D-031 希洛克团队模式／资格、入口与运行创建

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；需核对现有组件，补齐原生宿主对应玩法及独立阶段验收。

- **应达到的效果**：根据实际频道、团队、任务、入场材料和原准备状态启动

- **阶段验收**：开选择页不启动运行；合法进入后原入口包和门票/次数扣除时点一致；错误资格和重复入场不生成第二个运行。

- **状态与依赖**：先具备第 3 节权威、时间、资产和独立提交机制；只采用该家族当前运行，不能复用另一普通/团本家族的次数或牌局。具体门票、奖励和拓扑以冻结源目录为准。

- **C# 依据**：[GameServer.SiroccoRaid.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.SiroccoRaid.cs)

#### D-032 希洛克团队模式／房间、机制与进度推进

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；需核对现有组件，补齐原生宿主对应玩法及独立阶段验收。

- **应达到的效果**：实现团队阶段、成员、房间、目标和源共享进度，单人辅助与原团队状态分开

- **阶段验收**：按实际目录逐房间、逐模式核对加载、交互、移动、怪物与进度；旧房间/非成员/错误阶段请求不能推进本局。

- **状态与依赖**：先具备第 3 节权威、时间、资产和独立提交机制；只采用该家族当前运行，不能复用另一普通/团本家族的次数或牌局。具体门票、奖励和拓扑以冻结源目录为准。

- **C# 依据**：[GameServer.SiroccoRaid.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.SiroccoRaid.cs)

#### D-033 希洛克团队模式／结算、退出与恢复

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；需核对现有组件，补齐原生宿主对应玩法及独立阶段验收。

- **应达到的效果**：按源团队完成条件、竞拍和成员奖励处理，退团、掉线和跨队伍隔离一致

- **阶段验收**：逐项比对奖励、次数、疲劳、钱包、背包、邮件、任务/活动事实和最终落点；成功后重复结束不多发，失败重试与源前缀一致。

- **状态与依赖**：先具备第 3 节权威、时间、资产和独立提交机制；只采用该家族当前运行，不能复用另一普通/团本家族的次数或牌局。具体门票、奖励和拓扑以冻结源目录为准。

- **C# 依据**：[GameServer.SiroccoRaid.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.SiroccoRaid.cs)

### 7.12 希洛克剧情链

#### D-034 希洛克剧情链／资格、入口与运行创建

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；需核对现有组件，补齐原生宿主对应玩法及独立阶段验收。

- **应达到的效果**：只在对应已接主线和当前剧情路由进入

- **阶段验收**：开选择页不启动运行；合法进入后原入口包和门票/次数扣除时点一致；错误资格和重复入场不生成第二个运行。

- **状态与依赖**：先具备第 3 节权威、时间、资产和独立提交机制；只采用该家族当前运行，不能复用另一普通/团本家族的次数或牌局。具体门票、奖励和拓扑以冻结源目录为准。

- **C# 依据**：[GameServer.SirocoQuestChain.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.SirocoQuestChain.cs)

#### D-035 希洛克剧情链／房间、机制与进度推进

- **最新验收状态（2026-12-30 #515/#533/#550）**：实际窄范围已验；#550 D035 实际原版/原生第三四房14个源演员事件、真实第五房76175展示加载及安全未完成返回 [52687674500](https://github.com/panliming666/dof100-rust/actions/runs/52687674500)/job163056623786 全绿；D035 既有叶扩展，无第五战斗/结算。

- **优先级／状态**：P1；需核对现有组件，补齐原生宿主对应玩法及独立阶段验收。

- **应达到的效果**：保持原故事层、怪物事件、移动和NPC交付的完整链路

- **阶段验收**：按实际目录逐房间、逐模式核对加载、交互、移动、怪物与进度；旧房间/非成员/错误阶段请求不能推进本局。

- **状态与依赖**：先具备第 3 节权威、时间、资产和独立提交机制；只采用该家族当前运行，不能复用另一普通/团本家族的次数或牌局。具体门票、奖励和拓扑以冻结源目录为准。

- **C# 依据**：[GameServer.SirocoQuestChain.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.SirocoQuestChain.cs)

#### D-036 希洛克剧情链／结算、退出与恢复

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；需核对现有组件，补齐原生宿主对应玩法及独立阶段验收。

- **应达到的效果**：任务专属奖励与普通团本奖励不混，失败保存和断线恢复不重复发奖

- **阶段验收**：逐项比对奖励、次数、疲劳、钱包、背包、邮件、任务/活动事实和最终落点；成功后重复结束不多发，失败重试与源前缀一致。

- **状态与依赖**：先具备第 3 节权威、时间、资产和独立提交机制；只采用该家族当前运行，不能复用另一普通/团本家族的次数或牌局。具体门票、奖励和拓扑以冻结源目录为准。

- **C# 依据**：[GameServer.SirocoQuestChain.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.SirocoQuestChain.cs)

### 7.13 安图恩

#### D-037 安图恩／资格、入口与运行创建

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；需核对现有组件，补齐原生宿主对应玩法及独立阶段验收。

- **应达到的效果**：原650—662命令、频道、单人或团队入口及资格分别支持

- **阶段验收**：开选择页不启动运行；合法进入后原入口包和门票/次数扣除时点一致；错误资格和重复入场不生成第二个运行。

- **状态与依赖**：先具备第 3 节权威、时间、资产和独立提交机制；只采用该家族当前运行，不能复用另一普通/团本家族的次数或牌局。具体门票、奖励和拓扑以冻结源目录为准。

- **C# 依据**：[GameServer.Anton.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.Anton.cs)

#### D-038 安图恩／房间、机制与进度推进

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；需核对现有组件，补齐原生宿主对应玩法及独立阶段验收。

- **应达到的效果**：实现源开放的选取、入场、成员、目标和阶段机制；源未开放子操作保留失败

- **阶段验收**：按实际目录逐房间、逐模式核对加载、交互、移动、怪物与进度；旧房间/非成员/错误阶段请求不能推进本局。

- **状态与依赖**：先具备第 3 节权威、时间、资产和独立提交机制；只采用该家族当前运行，不能复用另一普通/团本家族的次数或牌局。具体门票、奖励和拓扑以冻结源目录为准。

- **C# 依据**：[GameServer.Anton.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.Anton.cs)

#### D-039 安图恩／结算、退出与恢复

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；需核对现有组件，补齐原生宿主对应玩法及独立阶段验收。

- **应达到的效果**：完成和中止按源计次与奖励，不能使用旧667兼容入口绕过现代团本条件

- **阶段验收**：逐项比对奖励、次数、疲劳、钱包、背包、邮件、任务/活动事实和最终落点；成功后重复结束不多发，失败重试与源前缀一致。

- **状态与依赖**：先具备第 3 节权威、时间、资产和独立提交机制；只采用该家族当前运行，不能复用另一普通/团本家族的次数或牌局。具体门票、奖励和拓扑以冻结源目录为准。

- **C# 依据**：[GameServer.Anton.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.Anton.cs)

### 7.14 卢克普通模式与续关

#### D-040 卢克普通模式与续关／资格、入口与运行创建

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；需核对现有组件，补齐原生宿主对应玩法及独立阶段验收。

- **应达到的效果**：以Source实际Resolve及ContinueLuke入口和对应地图目录认定，不把名称猜测当新规则

- **阶段验收**：开选择页不启动运行；合法进入后原入口包和门票/次数扣除时点一致；错误资格和重复入场不生成第二个运行。

- **状态与依赖**：先具备第 3 节权威、时间、资产和独立提交机制；只采用该家族当前运行，不能复用另一普通/团本家族的次数或牌局。具体门票、奖励和拓扑以冻结源目录为准。

- **C# 依据**：[LukeNormal.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/LukeNormal.cs)

#### D-041 卢克普通模式与续关／房间、机制与进度推进

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；需核对现有组件，补齐原生宿主对应玩法及独立阶段验收。

- **应达到的效果**：按源普通卢克相关地图和后续继续分支执行，当前运行与延续目标一致

- **阶段验收**：按实际目录逐房间、逐模式核对加载、交互、移动、怪物与进度；旧房间/非成员/错误阶段请求不能推进本局。

- **状态与依赖**：先具备第 3 节权威、时间、资产和独立提交机制；只采用该家族当前运行，不能复用另一普通/团本家族的次数或牌局。具体门票、奖励和拓扑以冻结源目录为准。

- **C# 依据**：[LukeNormal.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/LukeNormal.cs)

#### D-042 卢克普通模式与续关／结算、退出与恢复

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；需核对现有组件，补齐原生宿主对应玩法及独立阶段验收。

- **应达到的效果**：翻牌后继续、退出和相关次数分别遵循原路由，未完成不提前记奖励

- **阶段验收**：逐项比对奖励、次数、疲劳、钱包、背包、邮件、任务/活动事实和最终落点；成功后重复结束不多发，失败重试与源前缀一致。

- **状态与依赖**：先具备第 3 节权威、时间、资产和独立提交机制；只采用该家族当前运行，不能复用另一普通/团本家族的次数或牌局。具体门票、奖励和拓扑以冻结源目录为准。

- **C# 依据**：[LukeNormal.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/LukeNormal.cs)

### 7.15 普雷团本

#### D-043 普雷团本／资格、入口与运行创建

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；需核对现有组件，补齐原生宿主对应玩法及独立阶段验收。

- **应达到的效果**：按原团本频道、票据、队伍和资格启动

- **阶段验收**：开选择页不启动运行；合法进入后原入口包和门票/次数扣除时点一致；错误资格和重复入场不生成第二个运行。

- **状态与依赖**：先具备第 3 节权威、时间、资产和独立提交机制；只采用该家族当前运行，不能复用另一普通/团本家族的次数或牌局。具体门票、奖励和拓扑以冻结源目录为准。

- **C# 依据**：[GameServer.PreyRaid.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.PreyRaid.cs)

#### D-044 普雷团本／房间、机制与进度推进

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；需核对现有组件，补齐原生宿主对应玩法及独立阶段验收。

- **应达到的效果**：实现原阶段与地图、成员共享运行、飞行及战斗转换，保持端点和成员身份

- **阶段验收**：按实际目录逐房间、逐模式核对加载、交互、移动、怪物与进度；旧房间/非成员/错误阶段请求不能推进本局。

- **状态与依赖**：先具备第 3 节权威、时间、资产和独立提交机制；只采用该家族当前运行，不能复用另一普通/团本家族的次数或牌局。具体门票、奖励和拓扑以冻结源目录为准。

- **C# 依据**：[GameServer.PreyRaid.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.PreyRaid.cs)

#### D-045 普雷团本／结算、退出与恢复

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；需核对现有组件，补齐原生宿主对应玩法及独立阶段验收。

- **应达到的效果**：完成、竞拍、失败及中止按源落账，成员奖励与团本状态隔离

- **阶段验收**：逐项比对奖励、次数、疲劳、钱包、背包、邮件、任务/活动事实和最终落点；成功后重复结束不多发，失败重试与源前缀一致。

- **状态与依赖**：先具备第 3 节权威、时间、资产和独立提交机制；只采用该家族当前运行，不能复用另一普通/团本家族的次数或牌局。具体门票、奖励和拓扑以冻结源目录为准。

- **C# 依据**：[GameServer.PreyRaid.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.PreyRaid.cs)

### 7.16 普雷飞行与剧情塔

#### D-046 普雷飞行与剧情塔／资格、入口与运行创建

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；需核对现有组件，补齐原生宿主对应玩法及独立阶段验收。

- **应达到的效果**：仅对应原普雷运行及允许角色进入相关子状态

- **阶段验收**：开选择页不启动运行；合法进入后原入口包和门票/次数扣除时点一致；错误资格和重复入场不生成第二个运行。

- **状态与依赖**：先具备第 3 节权威、时间、资产和独立提交机制；只采用该家族当前运行，不能复用另一普通/团本家族的次数或牌局。具体门票、奖励和拓扑以冻结源目录为准。

- **C# 依据**：[GameServer.PreyFlight.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.PreyFlight.cs)

#### D-047 普雷飞行与剧情塔／房间、机制与进度推进

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；需核对现有组件，补齐原生宿主对应玩法及独立阶段验收。

- **应达到的效果**：按原飞行时钟、房间状态、剧情塔与地面切换更新，禁止旧包覆盖新阶段

- **阶段验收**：按实际目录逐房间、逐模式核对加载、交互、移动、怪物与进度；旧房间/非成员/错误阶段请求不能推进本局。

- **状态与依赖**：先具备第 3 节权威、时间、资产和独立提交机制；只采用该家族当前运行，不能复用另一普通/团本家族的次数或牌局。具体门票、奖励和拓扑以冻结源目录为准。

- **C# 依据**：[GameServer.PreyFlight.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.PreyFlight.cs)

#### D-048 普雷飞行与剧情塔／结算、退出与恢复

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；需核对现有组件，补齐原生宿主对应玩法及独立阶段验收。

- **应达到的效果**：结束飞行或剧情节点后恢复正确主运行，相关事实只计算一次

- **阶段验收**：逐项比对奖励、次数、疲劳、钱包、背包、邮件、任务/活动事实和最终落点；成功后重复结束不多发，失败重试与源前缀一致。

- **状态与依赖**：先具备第 3 节权威、时间、资产和独立提交机制；只采用该家族当前运行，不能复用另一普通/团本家族的次数或牌局。具体门票、奖励和拓扑以冻结源目录为准。

- **C# 依据**：[GameServer.PreyFlight.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.PreyFlight.cs)

### 7.17 超时空漩涡

#### D-049 超时空漩涡／资格、入口与运行创建

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；需核对现有组件，补齐原生宿主对应玩法及独立阶段验收。

- **应达到的效果**：按原频道、任务、入场券与队伍条件启动

- **阶段验收**：开选择页不启动运行；合法进入后原入口包和门票/次数扣除时点一致；错误资格和重复入场不生成第二个运行。

- **状态与依赖**：先具备第 3 节权威、时间、资产和独立提交机制；只采用该家族当前运行，不能复用另一普通/团本家族的次数或牌局。具体门票、奖励和拓扑以冻结源目录为准。

- **C# 依据**：[GameServer.CosmoFiendWar.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.CosmoFiendWar.cs)

#### D-050 超时空漩涡／房间、机制与进度推进

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；需核对现有组件，补齐原生宿主对应玩法及独立阶段验收。

- **应达到的效果**：执行原行星、地图和团本阶段事件及单人辅助处理

- **阶段验收**：按实际目录逐房间、逐模式核对加载、交互、移动、怪物与进度；旧房间/非成员/错误阶段请求不能推进本局。

- **状态与依赖**：先具备第 3 节权威、时间、资产和独立提交机制；只采用该家族当前运行，不能复用另一普通/团本家族的次数或牌局。具体门票、奖励和拓扑以冻结源目录为准。

- **C# 依据**：[GameServer.CosmoFiendWar.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.CosmoFiendWar.cs)

#### D-051 超时空漩涡／结算、退出与恢复

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；需核对现有组件，补齐原生宿主对应玩法及独立阶段验收。

- **应达到的效果**：结束、退出、失败及再次进入时的次数与奖励保持Source，不用通用空结果替代

- **阶段验收**：逐项比对奖励、次数、疲劳、钱包、背包、邮件、任务/活动事实和最终落点；成功后重复结束不多发，失败重试与源前缀一致。

- **状态与依赖**：先具备第 3 节权威、时间、资产和独立提交机制；只采用该家族当前运行，不能复用另一普通/团本家族的次数或牌局。具体门票、奖励和拓扑以冻结源目录为准。

- **C# 依据**：[GameServer.CosmoFiendWar.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.CosmoFiendWar.cs)

### 7.18 奥兹玛团队与单人

#### D-052 奥兹玛团队与单人／资格、入口与运行创建

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；需核对现有组件，补齐原生宿主对应玩法及独立阶段验收。

- **应达到的效果**：区分原团队和单人入口、材料、频道与资格

- **阶段验收**：开选择页不启动运行；合法进入后原入口包和门票/次数扣除时点一致；错误资格和重复入场不生成第二个运行。

- **状态与依赖**：先具备第 3 节权威、时间、资产和独立提交机制；只采用该家族当前运行，不能复用另一普通/团本家族的次数或牌局。具体门票、奖励和拓扑以冻结源目录为准。

- **C# 依据**：[GameServer.OzmaRaid.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.OzmaRaid.cs)

#### D-053 奥兹玛团队与单人／房间、机制与进度推进

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；需核对现有组件，补齐原生宿主对应玩法及独立阶段验收。

- **应达到的效果**：处理原地图、阶段、理智和专用战斗状态；C1898理智不能修改其他运行

- **阶段验收**：按实际目录逐房间、逐模式核对加载、交互、移动、怪物与进度；旧房间/非成员/错误阶段请求不能推进本局。

- **状态与依赖**：先具备第 3 节权威、时间、资产和独立提交机制；只采用该家族当前运行，不能复用另一普通/团本家族的次数或牌局。具体门票、奖励和拓扑以冻结源目录为准。

- **C# 依据**：[GameServer.OzmaRaid.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.OzmaRaid.cs)

#### D-054 奥兹玛团队与单人／结算、退出与恢复

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；需核对现有组件，补齐原生宿主对应玩法及独立阶段验收。

- **应达到的效果**：按源完成、理智、竞拍及奖励文档结算，断线或放弃按源退出，不重复给牌

- **阶段验收**：逐项比对奖励、次数、疲劳、钱包、背包、邮件、任务/活动事实和最终落点；成功后重复结束不多发，失败重试与源前缀一致。

- **状态与依赖**：先具备第 3 节权威、时间、资产和独立提交机制；只采用该家族当前运行，不能复用另一普通/团本家族的次数或牌局。具体门票、奖励和拓扑以冻结源目录为准。

- **C# 依据**：[GameServer.OzmaRaid.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.OzmaRaid.cs)

### 7.19 红玉的诅咒

#### D-055 红玉的诅咒／资格、入口与运行创建

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；需核对现有组件，补齐原生宿主对应玩法及独立阶段验收。

- **应达到的效果**：按层数、账号或角色次数、疲劳和原入场状态进入

- **阶段验收**：开选择页不启动运行；合法进入后原入口包和门票/次数扣除时点一致；错误资格和重复入场不生成第二个运行。

- **状态与依赖**：先具备第 3 节权威、时间、资产和独立提交机制；只采用该家族当前运行，不能复用另一普通/团本家族的次数或牌局。具体门票、奖励和拓扑以冻结源目录为准。

- **C# 依据**：[Activities03/GameServer.Ruby03.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/Activities03/GameServer.Ruby03.cs)

#### D-056 红玉的诅咒／房间、机制与进度推进

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；需核对现有组件，补齐原生宿主对应玩法及独立阶段验收。

- **应达到的效果**：保存本次楼层、死亡、强力石掉落、选择与继续，按RubyFloor03真实拓扑推进

- **阶段验收**：按实际目录逐房间、逐模式核对加载、交互、移动、怪物与进度；旧房间/非成员/错误阶段请求不能推进本局。

- **状态与依赖**：先具备第 3 节权威、时间、资产和独立提交机制；只采用该家族当前运行，不能复用另一普通/团本家族的次数或牌局。具体门票、奖励和拓扑以冻结源目录为准。

- **C# 依据**：[Activities03/GameServer.Ruby03.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/Activities03/GameServer.Ruby03.cs)

#### D-057 红玉的诅咒／结算、退出与恢复

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；需核对现有组件，补齐原生宿主对应玩法及独立阶段验收。

- **应达到的效果**：通关箱子、等级选择、合成和领奖分别持久；退出、死亡和断线保留原楼层与可领记录

- **阶段验收**：逐项比对奖励、次数、疲劳、钱包、背包、邮件、任务/活动事实和最终落点；成功后重复结束不多发，失败重试与源前缀一致。

- **状态与依赖**：先具备第 3 节权威、时间、资产和独立提交机制；只采用该家族当前运行，不能复用另一普通/团本家族的次数或牌局。具体门票、奖励和拓扑以冻结源目录为准。

- **C# 依据**：[Activities03/GameServer.Ruby03.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/Activities03/GameServer.Ruby03.cs)

### 7.20 眩惑之塔

#### D-058 眩惑之塔／资格、入口与运行创建

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；需核对现有组件，补齐原生宿主对应玩法及独立阶段验收。

- **应达到的效果**：按原等级、角色名额、每日进入和周期条件验证

- **阶段验收**：开选择页不启动运行；合法进入后原入口包和门票/次数扣除时点一致；错误资格和重复入场不生成第二个运行。

- **状态与依赖**：先具备第 3 节权威、时间、资产和独立提交机制；只采用该家族当前运行，不能复用另一普通/团本家族的次数或牌局。具体门票、奖励和拓扑以冻结源目录为准。

- **C# 依据**：[GameServer.Dazzlement.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.Dazzlement.cs)

#### D-059 眩惑之塔／房间、机制与进度推进

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；需核对现有组件，补齐原生宿主对应玩法及独立阶段验收。

- **应达到的效果**：执行原层数、奖励箱、任务和专用清怪状态，不把其掉落混入普通地面

- **阶段验收**：按实际目录逐房间、逐模式核对加载、交互、移动、怪物与进度；旧房间/非成员/错误阶段请求不能推进本局。

- **状态与依赖**：先具备第 3 节权威、时间、资产和独立提交机制；只采用该家族当前运行，不能复用另一普通/团本家族的次数或牌局。具体门票、奖励和拓扑以冻结源目录为准。

- **C# 依据**：[GameServer.Dazzlement.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.Dazzlement.cs)

#### D-060 眩惑之塔／结算、退出与恢复

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；需核对现有组件，补齐原生宿主对应玩法及独立阶段验收。

- **应达到的效果**：按周或日记录可领奖箱与已领凭据，背包满与重复领取正确处理

- **阶段验收**：逐项比对奖励、次数、疲劳、钱包、背包、邮件、任务/活动事实和最终落点；成功后重复结束不多发，失败重试与源前缀一致。

- **状态与依赖**：先具备第 3 节权威、时间、资产和独立提交机制；只采用该家族当前运行，不能复用另一普通/团本家族的次数或牌局。具体门票、奖励和拓扑以冻结源目录为准。

- **C# 依据**：[GameServer.Dazzlement.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.Dazzlement.cs)

### 7.21 冥灵之塔

#### D-061 冥灵之塔／资格、入口与运行创建

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；需核对现有组件，补齐原生宿主对应玩法及独立阶段验收。

- **应达到的效果**：按原角色、挑战进度、入场次数与前置进入

- **阶段验收**：开选择页不启动运行；合法进入后原入口包和门票/次数扣除时点一致；错误资格和重复入场不生成第二个运行。

- **状态与依赖**：先具备第 3 节权威、时间、资产和独立提交机制；只采用该家族当前运行，不能复用另一普通/团本家族的次数或牌局。具体门票、奖励和拓扑以冻结源目录为准。

- **C# 依据**：[GameServer.GraveTower.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.GraveTower.cs)

#### D-062 冥灵之塔／房间、机制与进度推进

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；需核对现有组件，补齐原生宿主对应玩法及独立阶段验收。

- **应达到的效果**：处理真实塔层、击杀、层间移动和相关任务，保持当前层权威

- **阶段验收**：按实际目录逐房间、逐模式核对加载、交互、移动、怪物与进度；旧房间/非成员/错误阶段请求不能推进本局。

- **状态与依赖**：先具备第 3 节权威、时间、资产和独立提交机制；只采用该家族当前运行，不能复用另一普通/团本家族的次数或牌局。具体门票、奖励和拓扑以冻结源目录为准。

- **C# 依据**：[GameServer.GraveTower.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.GraveTower.cs)

#### D-063 冥灵之塔／结算、退出与恢复

- **最新验收状态（2026-12-29 暂停）**：实际窄范围已验；整项其余场景未当然闭环。

- **优先级／状态**：P1；需核对现有组件，补齐原生宿主对应玩法及独立阶段验收。

- **应达到的效果**：结束与1892/1893退出按源处理楼层、欠账奖励与邮件，重复清理不丢或多发

- **阶段验收**：逐项比对奖励、次数、疲劳、钱包、背包、邮件、任务/活动事实和最终落点；成功后重复结束不多发，失败重试与源前缀一致。

- **状态与依赖**：先具备第 3 节权威、时间、资产和独立提交机制；只采用该家族当前运行，不能复用另一普通/团本家族的次数或牌局。具体门票、奖励和拓扑以冻结源目录为准。

- **C# 依据**：[GameServer.GraveTower.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.GraveTower.cs)

### 7.22 Abaddon五狱

#### D-064 Abaddon五狱／资格、入口与运行创建

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；需核对现有组件，补齐原生宿主对应玩法及独立阶段验收。

- **应达到的效果**：源前两狱账号绑定至多三人共用当日层数，后三狱每角色共用扣费及奖励

- **阶段验收**：开选择页不启动运行；合法进入后原入口包和门票/次数扣除时点一致；错误资格和重复入场不生成第二个运行。

- **状态与依赖**：先具备第 3 节权威、时间、资产和独立提交机制；只采用该家族当前运行，不能复用另一普通/团本家族的次数或牌局。具体门票、奖励和拓扑以冻结源目录为准。

- **C# 依据**：[GameServer.Abaddon.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.Abaddon.cs)

#### D-065 Abaddon五狱／房间、机制与进度推进

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；需核对现有组件，补齐原生宿主对应玩法及独立阶段验收。

- **应达到的效果**：使用100000157—100000161对应难度、路线、层与时限，0占位不能当有效奖励物品

- **阶段验收**：按实际目录逐房间、逐模式核对加载、交互、移动、怪物与进度；旧房间/非成员/错误阶段请求不能推进本局。

- **状态与依赖**：先具备第 3 节权威、时间、资产和独立提交机制；只采用该家族当前运行，不能复用另一普通/团本家族的次数或牌局。具体门票、奖励和拓扑以冻结源目录为准。

- **C# 依据**：[GameServer.Abaddon.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.Abaddon.cs)

#### D-066 Abaddon五狱／结算、退出与恢复

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；需核对现有组件，补齐原生宿主对应玩法及独立阶段验收。

- **应达到的效果**：分别保存账号或角色范围的层数和奖励，退出、失败和重复回报不重复扣费或给奖

- **阶段验收**：逐项比对奖励、次数、疲劳、钱包、背包、邮件、任务/活动事实和最终落点；成功后重复结束不多发，失败重试与源前缀一致。

- **状态与依赖**：先具备第 3 节权威、时间、资产和独立提交机制；只采用该家族当前运行，不能复用另一普通/团本家族的次数或牌局。具体门票、奖励和拓扑以冻结源目录为准。

- **C# 依据**：[GameServer.Abaddon.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.Abaddon.cs)

### 7.23 悲叹之塔

#### D-067 悲叹之塔／资格、入口与运行创建

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；需核对现有组件，补齐原生宿主对应玩法及独立阶段验收。

- **应达到的效果**：按源90级、名望3778、本区前置、账号名额和当日挑战条件验证

- **阶段验收**：开选择页不启动运行；合法进入后原入口包和门票/次数扣除时点一致；错误资格和重复入场不生成第二个运行。

- **状态与依赖**：先具备第 3 节权威、时间、资产和独立提交机制；只采用该家族当前运行，不能复用另一普通/团本家族的次数或牌局。具体门票、奖励和拓扑以冻结源目录为准。

- **C# 依据**：[GameServer.GriefTower.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.GriefTower.cs)

#### D-068 悲叹之塔／房间、机制与进度推进

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；需核对现有组件，补齐原生宿主对应玩法及独立阶段验收。

- **应达到的效果**：只允许从当前层开始并按原塔层与挑战状态推进

- **阶段验收**：按实际目录逐房间、逐模式核对加载、交互、移动、怪物与进度；旧房间/非成员/错误阶段请求不能推进本局。

- **状态与依赖**：先具备第 3 节权威、时间、资产和独立提交机制；只采用该家族当前运行，不能复用另一普通/团本家族的次数或牌局。具体门票、奖励和拓扑以冻结源目录为准。

- **C# 依据**：[GameServer.GriefTower.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.GriefTower.cs)

#### D-069 悲叹之塔／结算、退出与恢复

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；需核对现有组件，补齐原生宿主对应玩法及独立阶段验收。

- **应达到的效果**：当日通关、次数用尽及账号名额不足按原反馈，保存进度与奖励后才完成相应后续

- **阶段验收**：逐项比对奖励、次数、疲劳、钱包、背包、邮件、任务/活动事实和最终落点；成功后重复结束不多发，失败重试与源前缀一致。

- **状态与依赖**：先具备第 3 节权威、时间、资产和独立提交机制；只采用该家族当前运行，不能复用另一普通/团本家族的次数或牌局。具体门票、奖励和拓扑以冻结源目录为准。

- **C# 依据**：[GameServer.GriefTower.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.GriefTower.cs)

### 7.24 灵魂之冢

#### D-070 灵魂之冢／资格、入口与运行创建

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；需核对现有组件，补齐原生宿主对应玩法及独立阶段验收。

- **应达到的效果**：按原入口、计时和本次运行资格进入

- **阶段验收**：开选择页不启动运行；合法进入后原入口包和门票/次数扣除时点一致；错误资格和重复入场不生成第二个运行。

- **状态与依赖**：先具备第 3 节权威、时间、资产和独立提交机制；只采用该家族当前运行，不能复用另一普通/团本家族的次数或牌局。具体门票、奖励和拓扑以冻结源目录为准。

- **C# 依据**：[GameServer.SoulRush.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.SoulRush.cs)

#### D-071 灵魂之冢／房间、机制与进度推进

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；需核对现有组件，补齐原生宿主对应玩法及独立阶段验收。

- **应达到的效果**：实现原限时挑战、怪物、时钟C1519、房间移动和结果展示

- **阶段验收**：按实际目录逐房间、逐模式核对加载、交互、移动、怪物与进度；旧房间/非成员/错误阶段请求不能推进本局。

- **状态与依赖**：先具备第 3 节权威、时间、资产和独立提交机制；只采用该家族当前运行，不能复用另一普通/团本家族的次数或牌局。具体门票、奖励和拓扑以冻结源目录为准。

- **C# 依据**：[GameServer.SoulRush.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.SoulRush.cs)

#### D-072 灵魂之冢／结算、退出与恢复

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；需核对现有组件，补齐原生宿主对应玩法及独立阶段验收。

- **应达到的效果**：奖励保存失败保留原可重试结果；直接回城按源放弃本局，不伪造成功到账

- **阶段验收**：逐项比对奖励、次数、疲劳、钱包、背包、邮件、任务/活动事实和最终落点；成功后重复结束不多发，失败重试与源前缀一致。

- **状态与依赖**：先具备第 3 节权威、时间、资产和独立提交机制；只采用该家族当前运行，不能复用另一普通/团本家族的次数或牌局。具体门票、奖励和拓扑以冻结源目录为准。

- **C# 依据**：[GameServer.SoulRush.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.SoulRush.cs)

### 7.25 遗忘之地

#### D-073 遗忘之地／资格、入口与运行创建

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；需核对现有组件，补齐原生宿主对应玩法及独立阶段验收。

- **应达到的效果**：按原次数、时间、等级和入口条件启动

- **阶段验收**：开选择页不启动运行；合法进入后原入口包和门票/次数扣除时点一致；错误资格和重复入场不生成第二个运行。

- **状态与依赖**：先具备第 3 节权威、时间、资产和独立提交机制；只采用该家族当前运行，不能复用另一普通/团本家族的次数或牌局。具体门票、奖励和拓扑以冻结源目录为准。

- **C# 依据**：[GameServer.LostLand.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.LostLand.cs)

#### D-074 遗忘之地／房间、机制与进度推进

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；需核对现有组件，补齐原生宿主对应玩法及独立阶段验收。

- **应达到的效果**：保持原地图移动、宝箱、召唤、掉落和钥匙等特殊状态

- **阶段验收**：按实际目录逐房间、逐模式核对加载、交互、移动、怪物与进度；旧房间/非成员/错误阶段请求不能推进本局。

- **状态与依赖**：先具备第 3 节权威、时间、资产和独立提交机制；只采用该家族当前运行，不能复用另一普通/团本家族的次数或牌局。具体门票、奖励和拓扑以冻结源目录为准。

- **C# 依据**：[GameServer.LostLand.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.LostLand.cs)

#### D-075 遗忘之地／结算、退出与恢复

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；需核对现有组件，补齐原生宿主对应玩法及独立阶段验收。

- **应达到的效果**：回城时处理原未支付宝箱及奖励，时间到、断线和重复打开不产生额外资产

- **阶段验收**：逐项比对奖励、次数、疲劳、钱包、背包、邮件、任务/活动事实和最终落点；成功后重复结束不多发，失败重试与源前缀一致。

- **状态与依赖**：先具备第 3 节权威、时间、资产和独立提交机制；只采用该家族当前运行，不能复用另一普通/团本家族的次数或牌局。具体门票、奖励和拓扑以冻结源目录为准。

- **C# 依据**：[GameServer.LostLand.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.LostLand.cs)

### 7.26 Gathering源特殊玩法

#### D-076 Gathering源特殊玩法／资格、入口与运行创建

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；需核对现有组件，补齐原生宿主对应玩法及独立阶段验收。

- **应达到的效果**：按源95级及同账号完成一次东边吹来的风等真实前置验证

- **阶段验收**：开选择页不启动运行；合法进入后原入口包和门票/次数扣除时点一致；错误资格和重复入场不生成第二个运行。

- **状态与依赖**：先具备第 3 节权威、时间、资产和独立提交机制；只采用该家族当前运行，不能复用另一普通/团本家族的次数或牌局。具体门票、奖励和拓扑以冻结源目录为准。

- **C# 依据**：[GameServer.Gathering.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.Gathering.cs)

#### D-077 Gathering源特殊玩法／房间、机制与进度推进

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；需核对现有组件，补齐原生宿主对应玩法及独立阶段验收。

- **应达到的效果**：执行该源目录的运行、精英或成员配置、实际击杀和结果发布，中文地图名以源表为准

- **阶段验收**：按实际目录逐房间、逐模式核对加载、交互、移动、怪物与进度；旧房间/非成员/错误阶段请求不能推进本局。

- **状态与依赖**：先具备第 3 节权威、时间、资产和独立提交机制；只采用该家族当前运行，不能复用另一普通/团本家族的次数或牌局。具体门票、奖励和拓扑以冻结源目录为准。

- **C# 依据**：[GameServer.Gathering.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.Gathering.cs)

#### D-078 Gathering源特殊玩法／结算、退出与恢复

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；需核对现有组件，补齐原生宿主对应玩法及独立阶段验收。

- **应达到的效果**：校验本次入场角色和账号次数未变化后计次及发奖，保存失败可重试而不多给

- **阶段验收**：逐项比对奖励、次数、疲劳、钱包、背包、邮件、任务/活动事实和最终落点；成功后重复结束不多发，失败重试与源前缀一致。

- **状态与依赖**：先具备第 3 节权威、时间、资产和独立提交机制；只采用该家族当前运行，不能复用另一普通/团本家族的次数或牌局。具体门票、奖励和拓扑以冻结源目录为准。

- **C# 依据**：[GameServer.Gathering.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.Gathering.cs)

### 7.27 再战或精英队伍配置

#### D-079 再战或精英队伍配置／资格、入口与运行创建

- **最新验收状态（2026-12-29 暂停）**：仅独立组件或静态证据；真实入口/整项验收未闭环。

- **优先级／状态**：P1；需核对现有组件，补齐原生宿主对应玩法及独立阶段验收。

- **应达到的效果**：按原精英成员归属、席位和玩法需要验证

- **阶段验收**：开选择页不启动运行；合法进入后原入口包和门票/次数扣除时点一致；错误资格和重复入场不生成第二个运行。

- **状态与依赖**：先具备第 3 节权威、时间、资产和独立提交机制；只采用该家族当前运行，不能复用另一普通/团本家族的次数或牌局。具体门票、奖励和拓扑以冻结源目录为准。

- **C# 依据**：[GameServer.TeamBuffs.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.TeamBuffs.cs)

#### D-080 再战或精英队伍配置／房间、机制与进度推进

- **最新验收状态（2026-12-29 暂停）**：仅独立组件或静态证据；真实入口/整项验收未闭环。

- **优先级／状态**：P1；需核对现有组件，补齐原生宿主对应玩法及独立阶段验收。

- **应达到的效果**：精英队伍的属性、支援及原显示与实际运行关联，不用普通组队名单替代

- **阶段验收**：按实际目录逐房间、逐模式核对加载、交互、移动、怪物与进度；旧房间/非成员/错误阶段请求不能推进本局。

- **状态与依赖**：先具备第 3 节权威、时间、资产和独立提交机制；只采用该家族当前运行，不能复用另一普通/团本家族的次数或牌局。具体门票、奖励和拓扑以冻结源目录为准。

- **C# 依据**：[GameServer.TeamBuffs.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.TeamBuffs.cs)

#### D-081 再战或精英队伍配置／结算、退出与恢复

- **最新验收状态（2026-12-29 暂停）**：仅独立组件或静态证据；真实入口/整项验收未闭环。

- **优先级／状态**：P1；需核对现有组件，补齐原生宿主对应玩法及独立阶段验收。

- **应达到的效果**：队伍配置保存、角色删除或变更后修复与玩法次数按原作用域处理

- **阶段验收**：逐项比对奖励、次数、疲劳、钱包、背包、邮件、任务/活动事实和最终落点；成功后重复结束不多发，失败重试与源前缀一致。

- **状态与依赖**：先具备第 3 节权威、时间、资产和独立提交机制；只采用该家族当前运行，不能复用另一普通/团本家族的次数或牌局。具体门票、奖励和拓扑以冻结源目录为准。

- **C# 依据**：[GameServer.TeamBuffs.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.TeamBuffs.cs)

### 7.28 暗黑维度

#### D-082 暗黑维度／资格、入口与运行创建

- **最新验收状态（2026-12-29 暂停）**：仅独立组件或静态证据；真实入口/整项验收未闭环。

- **优先级／状态**：P1；需核对现有组件，补齐原生宿主对应玩法及独立阶段验收。

- **应达到的效果**：按源御魔值、前置和对应入口校验；痕迹消耗5点，源日恢复150且上限300

- **阶段验收**：开选择页不启动运行；合法进入后原入口包和门票/次数扣除时点一致；错误资格和重复入场不生成第二个运行。

- **状态与依赖**：先具备第 3 节权威、时间、资产和独立提交机制；只采用该家族当前运行，不能复用另一普通/团本家族的次数或牌局。具体门票、奖励和拓扑以冻结源目录为准。

- **C# 依据**：[GameServer.DarkDimension.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.DarkDimension.cs)

#### D-083 暗黑维度／房间、机制与进度推进

- **最新验收状态（2026-12-29 暂停）**：仅独立组件或静态证据；真实入口/整项验收未闭环。

- **优先级／状态**：P1；需核对现有组件，补齐原生宿主对应玩法及独立阶段验收。

- **应达到的效果**：按各角色序列推进，同时保持账号共用的逐层周奖励范围

- **阶段验收**：按实际目录逐房间、逐模式核对加载、交互、移动、怪物与进度；旧房间/非成员/错误阶段请求不能推进本局。

- **状态与依赖**：先具备第 3 节权威、时间、资产和独立提交机制；只采用该家族当前运行，不能复用另一普通/团本家族的次数或牌局。具体门票、奖励和拓扑以冻结源目录为准。

- **C# 依据**：[GameServer.DarkDimension.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.DarkDimension.cs)

#### D-084 暗黑维度／结算、退出与恢复

- **最新验收状态（2026-12-29 暂停）**：仅独立组件或静态证据；真实入口/整项验收未闭环。

- **优先级／状态**：P1；需核对现有组件，补齐原生宿主对应玩法及独立阶段验收。

- **应达到的效果**：跨日恢复与周奖励分开，旧局迁移、重复层结算和账号并发不能多领或超上限

- **阶段验收**：逐项比对奖励、次数、疲劳、钱包、背包、邮件、任务/活动事实和最终落点；成功后重复结束不多发，失败重试与源前缀一致。

- **状态与依赖**：先具备第 3 节权威、时间、资产和独立提交机制；只采用该家族当前运行，不能复用另一普通/团本家族的次数或牌局。具体门票、奖励和拓扑以冻结源目录为准。

- **C# 依据**：[GameServer.DarkDimension.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.DarkDimension.cs)

### 7.29 冥域时空

#### D-085 冥域时空／资格、入口与运行创建

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；需核对现有组件，补齐原生宿主对应玩法及独立阶段验收。

- **应达到的效果**：按活动2552、角色、难度和次数进入

- **阶段验收**：开选择页不启动运行；合法进入后原入口包和门票/次数扣除时点一致；错误资格和重复入场不生成第二个运行。

- **状态与依赖**：先具备第 3 节权威、时间、资产和独立提交机制；只采用该家族当前运行，不能复用另一普通/团本家族的次数或牌局。具体门票、奖励和拓扑以冻结源目录为准。

- **C# 依据**：[GameServer.DarkWorld.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.DarkWorld.cs)

#### D-086 冥域时空／房间、机制与进度推进

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；需核对现有组件，补齐原生宿主对应玩法及独立阶段验收。

- **应达到的效果**：处理源专属地图、阶段、能量或进度，保留原离开和再次进入规则

- **阶段验收**：按实际目录逐房间、逐模式核对加载、交互、移动、怪物与进度；旧房间/非成员/错误阶段请求不能推进本局。

- **状态与依赖**：先具备第 3 节权威、时间、资产和独立提交机制；只采用该家族当前运行，不能复用另一普通/团本家族的次数或牌局。具体门票、奖励和拓扑以冻结源目录为准。

- **C# 依据**：[GameServer.DarkWorld.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.DarkWorld.cs)

#### D-087 冥域时空／结算、退出与恢复

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；需核对现有组件，补齐原生宿主对应玩法及独立阶段验收。

- **应达到的效果**：角色与账号账本、周日变化及结算奖励分别保持原边界

- **阶段验收**：逐项比对奖励、次数、疲劳、钱包、背包、邮件、任务/活动事实和最终落点；成功后重复结束不多发，失败重试与源前缀一致。

- **状态与依赖**：先具备第 3 节权威、时间、资产和独立提交机制；只采用该家族当前运行，不能复用另一普通/团本家族的次数或牌局。具体门票、奖励和拓扑以冻结源目录为准。

- **C# 依据**：[GameServer.DarkWorld.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.DarkWorld.cs)

### 7.30 魂异界彼方次元

#### D-088 魂异界彼方次元／资格、入口与运行创建

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；需核对现有组件，补齐原生宿主对应玩法及独立阶段验收。

- **应达到的效果**：需原前置、专属频道及Town等条件，活动开启才允许对应操作

- **阶段验收**：开选择页不启动运行；合法进入后原入口包和门票/次数扣除时点一致；错误资格和重复入场不生成第二个运行。

- **状态与依赖**：先具备第 3 节权威、时间、资产和独立提交机制；只采用该家族当前运行，不能复用另一普通/团本家族的次数或牌局。具体门票、奖励和拓扑以冻结源目录为准。

- **C# 依据**：[GameServer.NeoDimension.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.NeoDimension.cs)

#### D-089 魂异界彼方次元／房间、机制与进度推进

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；需核对现有组件，补齐原生宿主对应玩法及独立阶段验收。

- **应达到的效果**：运行与遗物系统、掉落、1938穿戴、1939出售、1940锁定、1941筛选、1942能力分配分别实现

- **阶段验收**：按实际目录逐房间、逐模式核对加载、交互、移动、怪物与进度；旧房间/非成员/错误阶段请求不能推进本局。

- **状态与依赖**：先具备第 3 节权威、时间、资产和独立提交机制；只采用该家族当前运行，不能复用另一普通/团本家族的次数或牌局。具体门票、奖励和拓扑以冻结源目录为准。

- **C# 依据**：[GameServer.NeoDimension.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.NeoDimension.cs)

#### D-090 魂异界彼方次元／结算、退出与恢复

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；需核对现有组件，补齐原生宿主对应玩法及独立阶段验收。

- **应达到的效果**：碎片进入账号，遗物与角色穿戴归属按源，日切及失败不损失或复制遗物

- **阶段验收**：逐项比对奖励、次数、疲劳、钱包、背包、邮件、任务/活动事实和最终落点；成功后重复结束不多发，失败重试与源前缀一致。

- **状态与依赖**：先具备第 3 节权威、时间、资产和独立提交机制；只采用该家族当前运行，不能复用另一普通/团本家族的次数或牌局。具体门票、奖励和拓扑以冻结源目录为准。

- **C# 依据**：[GameServer.NeoDimension.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.NeoDimension.cs)

### 7.31 圣域降临

#### D-091 圣域降临／资格、入口与运行创建

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；需核对现有组件，补齐原生宿主对应玩法及独立阶段验收。

- **应达到的效果**：按原2646活动、资格、入口及服务日或周兑换条件

- **阶段验收**：开选择页不启动运行；合法进入后原入口包和门票/次数扣除时点一致；错误资格和重复入场不生成第二个运行。

- **状态与依赖**：先具备第 3 节权威、时间、资产和独立提交机制；只采用该家族当前运行，不能复用另一普通/团本家族的次数或牌局。具体门票、奖励和拓扑以冻结源目录为准。

- **C# 依据**：[GameServer.Sanctuary.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.Sanctuary.cs)

#### D-092 圣域降临／房间、机制与进度推进

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；需核对现有组件，补齐原生宿主对应玩法及独立阶段验收。

- **应达到的效果**：处理原地图、掉落、宝箱及入口显示，宠物成长在源调用点执行

- **阶段验收**：按实际目录逐房间、逐模式核对加载、交互、移动、怪物与进度；旧房间/非成员/错误阶段请求不能推进本局。

- **状态与依赖**：先具备第 3 节权威、时间、资产和独立提交机制；只采用该家族当前运行，不能复用另一普通/团本家族的次数或牌局。具体门票、奖励和拓扑以冻结源目录为准。

- **C# 依据**：[GameServer.Sanctuary.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.Sanctuary.cs)

#### D-093 圣域降临／结算、退出与恢复

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；需核对现有组件，补齐原生宿主对应玩法及独立阶段验收。

- **应达到的效果**：原版明确缺少Lv105装备的盒子继续拒绝，不凭空补造掉落；每周限兑和已兑记录正确

- **阶段验收**：逐项比对奖励、次数、疲劳、钱包、背包、邮件、任务/活动事实和最终落点；成功后重复结束不多发，失败重试与源前缀一致。

- **状态与依赖**：先具备第 3 节权威、时间、资产和独立提交机制；只采用该家族当前运行，不能复用另一普通/团本家族的次数或牌局。具体门票、奖励和拓扑以冻结源目录为准。

- **C# 依据**：[GameServer.Sanctuary.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.Sanctuary.cs)

### 7.32 永恒大陆远征

#### D-094 永恒大陆远征／资格、入口与运行创建

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；需核对现有组件，补齐原生宿主对应玩法及独立阶段验收。

- **应达到的效果**：按原账号、角色、地图、任务和入场条件进入

- **阶段验收**：开选择页不启动运行；合法进入后原入口包和门票/次数扣除时点一致；错误资格和重复入场不生成第二个运行。

- **状态与依赖**：先具备第 3 节权威、时间、资产和独立提交机制；只采用该家族当前运行，不能复用另一普通/团本家族的次数或牌局。具体门票、奖励和拓扑以冻结源目录为准。

- **C# 依据**：[GameServer.Aeterna.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.Aeterna.cs)

#### D-095 永恒大陆远征／房间、机制与进度推进

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；需核对现有组件，补齐原生宿主对应玩法及独立阶段验收。

- **应达到的效果**：远征伪装、战斗、角笛、材料、精华、工坊和图鉴均由对应源状态驱动

- **阶段验收**：按实际目录逐房间、逐模式核对加载、交互、移动、怪物与进度；旧房间/非成员/错误阶段请求不能推进本局。

- **状态与依赖**：先具备第 3 节权威、时间、资产和独立提交机制；只采用该家族当前运行，不能复用另一普通/团本家族的次数或牌局。具体门票、奖励和拓扑以冻结源目录为准。

- **C# 依据**：[GameServer.Aeterna.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.Aeterna.cs)

#### D-096 永恒大陆远征／结算、退出与恢复

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；需核对现有组件，补齐原生宿主对应玩法及独立阶段验收。

- **应达到的效果**：等级奖励、每日奖励和图鉴奖励各有凭据，重复通关、换角与周期重置不多领

- **阶段验收**：逐项比对奖励、次数、疲劳、钱包、背包、邮件、任务/活动事实和最终落点；成功后重复结束不多发，失败重试与源前缀一致。

- **状态与依赖**：先具备第 3 节权威、时间、资产和独立提交机制；只采用该家族当前运行，不能复用另一普通/团本家族的次数或牌局。具体门票、奖励和拓扑以冻结源目录为准。

- **C# 依据**：[GameServer.Aeterna.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.Aeterna.cs)

### 7.33 五陵与未央

#### D-097 五陵与未央／资格、入口与运行创建

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；需核对现有组件，补齐原生宿主对应玩法及独立阶段验收。

- **应达到的效果**：按五陵各区域等级与未央门票、难度、属性和次数条件进入

- **阶段验收**：开选择页不启动运行；合法进入后原入口包和门票/次数扣除时点一致；错误资格和重复入场不生成第二个运行。

- **状态与依赖**：先具备第 3 节权威、时间、资产和独立提交机制；只采用该家族当前运行，不能复用另一普通/团本家族的次数或牌局。具体门票、奖励和拓扑以冻结源目录为准。

- **C# 依据**：[GameServer.Miang.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.Miang.cs)

#### D-098 五陵与未央／房间、机制与进度推进

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；需核对现有组件，补齐原生宿主对应玩法及独立阶段验收。

- **应达到的效果**：支持票据和玉荣等原操作、未央房间与退出回传，参数由真实未央目录确定

- **阶段验收**：按实际目录逐房间、逐模式核对加载、交互、移动、怪物与进度；旧房间/非成员/错误阶段请求不能推进本局。

- **状态与依赖**：先具备第 3 节权威、时间、资产和独立提交机制；只采用该家族当前运行，不能复用另一普通/团本家族的次数或牌局。具体门票、奖励和拓扑以冻结源目录为准。

- **C# 依据**：[GameServer.Miang.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.Miang.cs)

#### D-099 五陵与未央／结算、退出与恢复

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；需核对现有组件，补齐原生宿主对应玩法及独立阶段验收。

- **应达到的效果**：掉落、票据返回、消耗及结算凭据一致，失败回退不能制造门票或覆盖其他角色

- **阶段验收**：逐项比对奖励、次数、疲劳、钱包、背包、邮件、任务/活动事实和最终落点；成功后重复结束不多发，失败重试与源前缀一致。

- **状态与依赖**：先具备第 3 节权威、时间、资产和独立提交机制；只采用该家族当前运行，不能复用另一普通/团本家族的次数或牌局。具体门票、奖励和拓扑以冻结源目录为准。

- **C# 依据**：[GameServer.Miang.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.Miang.cs)

### 7.34 祭坛与遗迹相关运行

#### D-100 祭坛与遗迹相关运行／资格、入口与运行创建

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；需核对现有组件，补齐原生宿主对应玩法及独立阶段验收。

- **应达到的效果**：按原入口、等级、次数和允许的源地区进入

- **阶段验收**：开选择页不启动运行；合法进入后原入口包和门票/次数扣除时点一致；错误资格和重复入场不生成第二个运行。

- **状态与依赖**：先具备第 3 节权威、时间、资产和独立提交机制；只采用该家族当前运行，不能复用另一普通/团本家族的次数或牌局。具体门票、奖励和拓扑以冻结源目录为准。

- **C# 依据**：[GameServer.AltarEntries.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.AltarEntries.cs)

#### D-101 祭坛与遗迹相关运行／房间、机制与进度推进

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；需核对现有组件，补齐原生宿主对应玩法及独立阶段验收。

- **应达到的效果**：处理原255/258/317交互、房间、机关、计时和加载状态

- **阶段验收**：按实际目录逐房间、逐模式核对加载、交互、移动、怪物与进度；旧房间/非成员/错误阶段请求不能推进本局。

- **状态与依赖**：先具备第 3 节权威、时间、资产和独立提交机制；只采用该家族当前运行，不能复用另一普通/团本家族的次数或牌局。具体门票、奖励和拓扑以冻结源目录为准。

- **C# 依据**：[GameServer.AltarEntries.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.AltarEntries.cs)

#### D-102 祭坛与遗迹相关运行／结算、退出与恢复

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；需核对现有组件，补齐原生宿主对应玩法及独立阶段验收。

- **应达到的效果**：完成、主动退出和断线分别按原奖励、计次及邮件保留，不以通用副本退出代替

- **阶段验收**：逐项比对奖励、次数、疲劳、钱包、背包、邮件、任务/活动事实和最终落点；成功后重复结束不多发，失败重试与源前缀一致。

- **状态与依赖**：先具备第 3 节权威、时间、资产和独立提交机制；只采用该家族当前运行，不能复用另一普通/团本家族的次数或牌局。具体门票、奖励和拓扑以冻结源目录为准。

- **C# 依据**：[GameServer.AltarEntries.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.AltarEntries.cs)

### 7.35 婚礼试炼

#### D-103 婚礼试炼／资格、入口与运行创建

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；需核对现有组件，补齐原生宿主对应玩法及独立阶段验收。

- **应达到的效果**：按源婚礼或试炼任务、角色关系及入口条件进入

- **阶段验收**：开选择页不启动运行；合法进入后原入口包和门票/次数扣除时点一致；错误资格和重复入场不生成第二个运行。

- **状态与依赖**：先具备第 3 节权威、时间、资产和独立提交机制；只采用该家族当前运行，不能复用另一普通/团本家族的次数或牌局。具体门票、奖励和拓扑以冻结源目录为准。

- **C# 依据**：[GameServer.WeddingTrial.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.WeddingTrial.cs)

#### D-104 婚礼试炼／房间、机制与进度推进

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；需核对现有组件，补齐原生宿主对应玩法及独立阶段验收。

- **应达到的效果**：执行原试炼对话、怪物、房间或组队条件，关系身份不可由客户端任意声明

- **阶段验收**：按实际目录逐房间、逐模式核对加载、交互、移动、怪物与进度；旧房间/非成员/错误阶段请求不能推进本局。

- **状态与依赖**：先具备第 3 节权威、时间、资产和独立提交机制；只采用该家族当前运行，不能复用另一普通/团本家族的次数或牌局。具体门票、奖励和拓扑以冻结源目录为准。

- **C# 依据**：[GameServer.WeddingTrial.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.WeddingTrial.cs)

#### D-105 婚礼试炼／结算、退出与恢复

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；需核对现有组件，补齐原生宿主对应玩法及独立阶段验收。

- **应达到的效果**：完成或退出后的任务与奖励按原规则落账，重复交付不多奖

- **阶段验收**：逐项比对奖励、次数、疲劳、钱包、背包、邮件、任务/活动事实和最终落点；成功后重复结束不多发，失败重试与源前缀一致。

- **状态与依赖**：先具备第 3 节权威、时间、资产和独立提交机制；只采用该家族当前运行，不能复用另一普通/团本家族的次数或牌局。具体门票、奖励和拓扑以冻结源目录为准。

- **C# 依据**：[GameServer.WeddingTrial.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.WeddingTrial.cs)

### 7.36 单人对练与锦标赛

#### D-106 单人对练与锦标赛／资格、入口与运行创建

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；需核对现有组件，补齐原生宿主对应玩法及独立阶段验收。

- **应达到的效果**：按源NPC、任务、等级和本轮状态开始

- **阶段验收**：开选择页不启动运行；合法进入后原入口包和门票/次数扣除时点一致；错误资格和重复入场不生成第二个运行。

- **状态与依赖**：先具备第 3 节权威、时间、资产和独立提交机制；只采用该家族当前运行，不能复用另一普通/团本家族的次数或牌局。具体门票、奖励和拓扑以冻结源目录为准。

- **C# 依据**：[GameServer.SoulTournament.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.SoulTournament.cs)

#### D-107 单人对练与锦标赛／房间、机制与进度推进

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；需核对现有组件，补齐原生宿主对应玩法及独立阶段验收。

- **应达到的效果**：推进原对手、轮次、计时、胜负与C449/450八牌位布局，不能以普通四张牌替代

- **阶段验收**：按实际目录逐房间、逐模式核对加载、交互、移动、怪物与进度；旧房间/非成员/错误阶段请求不能推进本局。

- **状态与依赖**：先具备第 3 节权威、时间、资产和独立提交机制；只采用该家族当前运行，不能复用另一普通/团本家族的次数或牌局。具体门票、奖励和拓扑以冻结源目录为准。

- **C# 依据**：[GameServer.SoulTournament.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.SoulTournament.cs)

#### D-108 单人对练与锦标赛／结算、退出与恢复

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；需核对现有组件，补齐原生宿主对应玩法及独立阶段验收。

- **应达到的效果**：任务进度与本轮奖励保存失败按原反馈，离场和重复结束不多记胜场

- **阶段验收**：逐项比对奖励、次数、疲劳、钱包、背包、邮件、任务/活动事实和最终落点；成功后重复结束不多发，失败重试与源前缀一致。

- **状态与依赖**：先具备第 3 节权威、时间、资产和独立提交机制；只采用该家族当前运行，不能复用另一普通/团本家族的次数或牌局。具体门票、奖励和拓扑以冻结源目录为准。

- **C# 依据**：[GameServer.SoulTournament.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.SoulTournament.cs)

### 7.37 觉醒与启迪专属场景

#### D-109 觉醒与启迪专属场景／资格、入口与运行创建

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；需核对现有组件，补齐原生宿主对应玩法及独立阶段验收。

- **应达到的效果**：按对应已接觉醒或启迪任务及NPC进入

- **阶段验收**：开选择页不启动运行；合法进入后原入口包和门票/次数扣除时点一致；错误资格和重复入场不生成第二个运行。

- **状态与依赖**：先具备第 3 节权威、时间、资产和独立提交机制；只采用该家族当前运行，不能复用另一普通/团本家族的次数或牌局。具体门票、奖励和拓扑以冻结源目录为准。

- **C# 依据**：[GameServer.EnlightenmentScene.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.EnlightenmentScene.cs)

#### D-110 觉醒与启迪专属场景／房间、机制与进度推进

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；需核对现有组件，补齐原生宿主对应玩法及独立阶段验收。

- **应达到的效果**：逐步执行场景演员、怪物、移动和对白，使用原任务专用布局

- **阶段验收**：按实际目录逐房间、逐模式核对加载、交互、移动、怪物与进度；旧房间/非成员/错误阶段请求不能推进本局。

- **状态与依赖**：先具备第 3 节权威、时间、资产和独立提交机制；只采用该家族当前运行，不能复用另一普通/团本家族的次数或牌局。具体门票、奖励和拓扑以冻结源目录为准。

- **C# 依据**：[GameServer.EnlightenmentScene.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.EnlightenmentScene.cs)

#### D-111 觉醒与启迪专属场景／结算、退出与恢复

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；需核对现有组件，补齐原生宿主对应玩法及独立阶段验收。

- **应达到的效果**：任务奖励和场景完成只在原条件后保存；断线、重登和放弃恢复正确步骤

- **阶段验收**：逐项比对奖励、次数、疲劳、钱包、背包、邮件、任务/活动事实和最终落点；成功后重复结束不多发，失败重试与源前缀一致。

- **状态与依赖**：先具备第 3 节权威、时间、资产和独立提交机制；只采用该家族当前运行，不能复用另一普通/团本家族的次数或牌局。具体门票、奖励和拓扑以冻结源目录为准。

- **C# 依据**：[GameServer.EnlightenmentScene.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.EnlightenmentScene.cs)

### 7.38 风暴及成长地图

#### D-112 风暴及成长地图／资格、入口与运行创建

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；需核对现有组件，补齐原生宿主对应玩法及独立阶段验收。

- **应达到的效果**：按原等级、主线、门票、周次数和专用注册条件进入

- **阶段验收**：开选择页不启动运行；合法进入后原入口包和门票/次数扣除时点一致；错误资格和重复入场不生成第二个运行。

- **状态与依赖**：先具备第 3 节权威、时间、资产和独立提交机制；只采用该家族当前运行，不能复用另一普通/团本家族的次数或牌局。具体门票、奖励和拓扑以冻结源目录为准。

- **C# 依据**：[GameServer.StormCleanup.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.StormCleanup.cs)

#### D-113 风暴及成长地图／房间、机制与进度推进

- **最新验收状态（2026-12-29 暂停）**：仅独立组件或静态证据；真实入口/整项验收未闭环。

- **优先级／状态**：P1；需核对现有组件，补齐原生宿主对应玩法及独立阶段验收。

- **应达到的效果**：原清理目标、材料、成长道具、周账本及地图转换分别实现

- **阶段验收**：按实际目录逐房间、逐模式核对加载、交互、移动、怪物与进度；旧房间/非成员/错误阶段请求不能推进本局。

- **状态与依赖**：先具备第 3 节权威、时间、资产和独立提交机制；只采用该家族当前运行，不能复用另一普通/团本家族的次数或牌局。具体门票、奖励和拓扑以冻结源目录为准。

- **C# 依据**：[GameServer.StormCleanup.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.StormCleanup.cs)

#### D-114 风暴及成长地图／结算、退出与恢复

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；需核对现有组件，补齐原生宿主对应玩法及独立阶段验收。

- **应达到的效果**：结算、角色进度与材料回执按源，查询或重复结算不能额外增加周进度

- **阶段验收**：逐项比对奖励、次数、疲劳、钱包、背包、邮件、任务/活动事实和最终落点；成功后重复结束不多发，失败重试与源前缀一致。

- **状态与依赖**：先具备第 3 节权威、时间、资产和独立提交机制；只采用该家族当前运行，不能复用另一普通/团本家族的次数或牌局。具体门票、奖励和拓扑以冻结源目录为准。

- **C# 依据**：[GameServer.StormCleanup.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.StormCleanup.cs)

### 7.39 天空之城和扩展路线

#### D-115 天空之城和扩展路线／资格、入口与运行创建

- **最新验收状态（2026-12-29 暂停）**：仅独立组件或静态证据；真实入口/整项验收未闭环。

- **优先级／状态**：P1；需核对现有组件，补齐原生宿主对应玩法及独立阶段验收。

- **应达到的效果**：按源区域、等级、任务与已解锁状态开放对应地图

- **阶段验收**：开选择页不启动运行；合法进入后原入口包和门票/次数扣除时点一致；错误资格和重复入场不生成第二个运行。

- **状态与依赖**：先具备第 3 节权威、时间、资产和独立提交机制；只采用该家族当前运行，不能复用另一普通/团本家族的次数或牌局。具体门票、奖励和拓扑以冻结源目录为准。

- **C# 依据**：[GameServer.SkyCastle.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.SkyCastle.cs)

#### D-116 天空之城和扩展路线／房间、机制与进度推进

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；需核对现有组件，补齐原生宿主对应玩法及独立阶段验收。

- **应达到的效果**：原地图变体、普通和任务路线不能互相替代，切房及专用交互使用正确规则

- **阶段验收**：按实际目录逐房间、逐模式核对加载、交互、移动、怪物与进度；旧房间/非成员/错误阶段请求不能推进本局。

- **状态与依赖**：先具备第 3 节权威、时间、资产和独立提交机制；只采用该家族当前运行，不能复用另一普通/团本家族的次数或牌局。具体门票、奖励和拓扑以冻结源目录为准。

- **C# 依据**：[GameServer.SkyCastle.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.SkyCastle.cs)

#### D-117 天空之城和扩展路线／结算、退出与恢复

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；需核对现有组件，补齐原生宿主对应玩法及独立阶段验收。

- **应达到的效果**：通关事实只计源允许的推荐任务或活动，任务专图不被错误算普通活动图

- **阶段验收**：逐项比对奖励、次数、疲劳、钱包、背包、邮件、任务/活动事实和最终落点；成功后重复结束不多发，失败重试与源前缀一致。

- **状态与依赖**：先具备第 3 节权威、时间、资产和独立提交机制；只采用该家族当前运行，不能复用另一普通/团本家族的次数或牌局。具体门票、奖励和拓扑以冻结源目录为准。

- **C# 依据**：[GameServer.SkyCastle.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.SkyCastle.cs)

### 7.40 命运抉择Ⅱ

#### D-118 命运抉择Ⅱ／资格、入口与运行创建

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；需核对现有组件，补齐原生宿主对应玩法及独立阶段验收。

- **应达到的效果**：100级、活动可见及源旅馆/礼拜堂等入口条件有效，选择合法流派并准备本局

- **阶段验收**：开选择页不启动运行；合法进入后原入口包和门票/次数扣除时点一致；错误资格和重复入场不生成第二个运行。

- **状态与依赖**：先具备第 3 节权威、时间、资产和独立提交机制；只采用该家族当前运行，不能复用另一普通/团本家族的次数或牌局。具体门票、奖励和拓扑以冻结源目录为准。

- **C# 依据**：[GameServer.DestinyRun.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.DestinyRun.cs)

#### D-119 命运抉择Ⅱ／房间、机制与进度推进

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；需核对现有组件，补齐原生宿主对应玩法及独立阶段验收。

- **应达到的效果**：按源DestinyBoard推进阶段节点、战斗、休息、商店、选牌与混沌点，保留账号奖励配置和本次尝试的独立作用域

- **阶段验收**：按实际目录逐房间、逐模式核对加载、交互、移动、怪物与进度；旧房间/非成员/错误阶段请求不能推进本局。

- **状态与依赖**：先具备第 3 节权威、时间、资产和独立提交机制；只采用该家族当前运行，不能复用另一普通/团本家族的次数或牌局。具体门票、奖励和拓扑以冻结源目录为准。

- **C# 依据**：[GameServer.DestinyRun.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.DestinyRun.cs)

#### D-120 命运抉择Ⅱ／结算、退出与恢复

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P1；需核对现有组件，补齐原生宿主对应玩法及独立阶段验收。

- **应达到的效果**：实际阶段与最终结果提交账号祝福、故事章节和原奖励，失败、退出及重复回报不多发，换角清理本局而不丢账号进度

- **阶段验收**：逐项比对奖励、次数、疲劳、钱包、背包、邮件、任务/活动事实和最终落点；成功后重复结束不多发，失败重试与源前缀一致。

- **状态与依赖**：先具备第 3 节权威、时间、资产和独立提交机制；只采用该家族当前运行，不能复用另一普通/团本家族的次数或牌局。具体门票、奖励和拓扑以冻结源目录为准。

- **C# 依据**：[GameServer.DestinyRun.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.DestinyRun.cs)

<a id="gm"></a>

## 8. GM 管理：全部 49 个源动作

所有 G 项都要保持 GmApplication 实际请求/结果结构，并通过本地管理入口及源允许的远程能力集合接入。只读动作不产生玩家写入；写动作使用真实状态锁序、审计及回执。离线专用动作必须同时核对源要求的同账号在线情况。

#### G-001 读取运营规则

- **最新验收状态（2026-12-29 暂停）**：实际窄范围已验；整项其余场景未当然闭环。

- **优先级／状态**：P2；未建立本动作完整 dev 管理链路交付证据，需核对后实现/接入。

- **入口**：`operating-settings`；GmApplication 请求分发。

- **功能效果**：返回真实运营商品、拾取规则、开关及修订数据；查询不创建或修改运营配置。

- **边界与验收**：按源校验参数、目标、权限与当前在线状态；核对返回结构和实际库。读动作证明无副作用；写动作验证成功、冲突、重复请求、失败、在线缓存及重登，适用审计/回执/撤销的操作必须关联实际记录。

- **C# 依据**：[GmApplication.cs:48](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GmApplication.cs#L48)

#### G-002 读取公会管理配置

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P2；未建立本动作完整 dev 管理链路交付证据，需核对后实现/接入。

- **入口**：`guild-management`；GmApplication 请求分发。

- **功能效果**：返回源公会管理策略，供管理端展示权限和限制，不把公会玩家资料当管理设置。

- **边界与验收**：按源校验参数、目标、权限与当前在线状态；核对返回结构和实际库。读动作证明无副作用；写动作验证成功、冲突、重复请求、失败、在线缓存及重登，适用审计/回执/撤销的操作必须关联实际记录。

- **C# 依据**：[GmApplication.cs:50](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GmApplication.cs#L50)

#### G-003 读取客户端显示设置

- **最新验收状态（2026-12-30 #537）**：实际窄范围已验；G003 #537 显式本地受控现有库读取单一客户端展示设置，只输出原 typed Revision 与 HideStory，固定原源码默认值、6 个持久化场景、9 个合法 JSON 但类型/结构错误 CLI 拒绝及 1 个非法 JSON 被原生数据库 CHECK 拒绝，均无写入、不自动建库；专项 [52685175803](https://github.com/panliming666/dof100-rust/actions/runs/52685175803)/job163048468609 全绿。open→narrow；无远程 GM、跨角色资料、G004 修改权限，未宣称全部 GM 入口。

- **优先级／状态**：P2；未建立本动作完整 dev 管理链路交付证据，需核对后实现/接入。

- **入口**：`client-view-settings`；GmApplication 请求分发。

- **功能效果**：返回当前隐藏、提示或展示策略，重新打开管理页看到已保存值。

- **边界与验收**：按源校验参数、目标、权限与当前在线状态；核对返回结构和实际库。读动作证明无副作用；写动作验证成功、冲突、重复请求、失败、在线缓存及重登，适用审计/回执/撤销的操作必须关联实际记录。

- **C# 依据**：[GmApplication.cs:51](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GmApplication.cs#L51)

#### G-004 保存客户端显示设置

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P2；未建立本动作完整 dev 管理链路交付证据，需核对后实现/接入。

- **入口**：`client-view-settings-update`；GmApplication 请求分发。

- **功能效果**：严格反序列化原ClientViewSettings，校验字段后保存；游戏端后续显示按原生刷新时点采用新设置。

- **边界与验收**：按源校验参数、目标、权限与当前在线状态；核对返回结构和实际库。读动作证明无副作用；写动作验证成功、冲突、重复请求、失败、在线缓存及重登，适用审计/回执/撤销的操作必须关联实际记录。

- **C# 依据**：[GmApplication.cs:52](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GmApplication.cs#L52)

#### G-005 保存公会管理配置

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P2；未建立本动作完整 dev 管理链路交付证据，需核对后实现/接入。

- **入口**：`guild-management-update`；GmApplication 请求分发。

- **功能效果**：通过游戏管理串行入口校验并修改公会管理规则，同时更新原要求的在线公会相关状态。

- **边界与验收**：按源校验参数、目标、权限与当前在线状态；核对返回结构和实际库。读动作证明无副作用；写动作验证成功、冲突、重复请求、失败、在线缓存及重登，适用审计/回执/撤销的操作必须关联实际记录。

- **C# 依据**：[GmApplication.cs:53](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GmApplication.cs#L53)

#### G-006 保存运营规则

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P2；未建立本动作完整 dev 管理链路交付证据，需核对后实现/接入。

- **入口**：`operating-settings-update`；GmApplication 请求分发。

- **功能效果**：按原OperatingSettings结构保存价格、限购、拾取或运营配置；格式不完整及修订冲突不覆盖现有规则。

- **边界与验收**：按源校验参数、目标、权限与当前在线状态；核对返回结构和实际库。读动作证明无副作用；写动作验证成功、冲突、重复请求、失败、在线缓存及重登，适用审计/回执/撤销的操作必须关联实际记录。

- **C# 依据**：[GmApplication.cs:54](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GmApplication.cs#L54)

#### G-007 查询运营变更历史

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P2；未建立本动作完整 dev 管理链路交付证据，需核对后实现/接入。

- **入口**：`operating-history`；GmApplication 请求分发。

- **功能效果**：返回原运营规则的变更记录，包含原排序及可核对信息；不修改玩家资产。

- **边界与验收**：按源校验参数、目标、权限与当前在线状态；核对返回结构和实际库。读动作证明无副作用；写动作验证成功、冲突、重复请求、失败、在线缓存及重登，适用审计/回执/撤销的操作必须关联实际记录。

- **C# 依据**：[GmApplication.cs:57](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GmApplication.cs#L57)

#### G-008 读取活动配置

- **最新验收状态（2026-12-29 暂停）**：实际窄范围已验；整项其余场景未当然闭环。

- **优先级／状态**：P2；未建立本动作完整 dev 管理链路交付证据，需核对后实现/接入。

- **入口**：`events-status`；GmApplication 请求分发。

- **功能效果**：返回MasterEnabled、Revision及各活动ID、名称、开关、起止时段。

- **边界与验收**：按源校验参数、目标、权限与当前在线状态；核对返回结构和实际库。读动作证明无副作用；写动作验证成功、冲突、重复请求、失败、在线缓存及重登，适用审计/回执/撤销的操作必须关联实际记录。

- **C# 依据**：[GmApplication.cs:59](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GmApplication.cs#L59)

#### G-009 保存活动配置

- **最新验收状态（2026-12-29 暂停）**：实际窄范围已验；整项其余场景未当然闭环。

- **优先级／状态**：P2；未建立本动作完整 dev 管理链路交付证据，需核对后实现/接入。

- **入口**：`events-update`；GmApplication 请求分发。

- **功能效果**：使用预期revision提交活动增量，保留原起止日期默认规则；保存后按源更新在线活动可见性。

- **边界与验收**：按源校验参数、目标、权限与当前在线状态；核对返回结构和实际库。读动作证明无副作用；写动作验证成功、冲突、重复请求、失败、在线缓存及重登，适用审计/回执/撤销的操作必须关联实际记录。

- **C# 依据**：[GmApplication.cs:61](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GmApplication.cs#L61)

#### G-010 查询服务状态

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P2；未建立本动作完整 dev 管理链路交付证据，需核对后实现/接入。

- **入口**：`status`；GmApplication 请求分发。

- **功能效果**：返回真实进程、数据库、在线及原Status字段；故障不得显示伪正常或自动建立空库。

- **边界与验收**：按源校验参数、目标、权限与当前在线状态；核对返回结构和实际库。读动作证明无副作用；写动作验证成功、冲突、重复请求、失败、在线缓存及重登，适用审计/回执/撤销的操作必须关联实际记录。

- **C# 依据**：[GmApplication.cs:76](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GmApplication.cs#L76)

#### G-011 开发确认的清图操作

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P2；未建立本动作完整 dev 管理链路交付证据，需核对后实现/接入。

- **入口**：`test-clear-room-now`；GmApplication 请求分发。

- **功能效果**：只有明确developer=true且合法当前角色才执行源调试清图；未确认和错误角色必须拒绝，不作为普通玩家接口开放。

- **边界与验收**：按源校验参数、目标、权限与当前在线状态；核对返回结构和实际库。读动作证明无副作用；写动作验证成功、冲突、重复请求、失败、在线缓存及重登，适用审计/回执/撤销的操作必须关联实际记录。

- **C# 依据**：[GmApplication.cs:78](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GmApplication.cs#L78)

#### G-012 查询角色列表

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P2；未建立本动作完整 dev 管理链路交付证据，需核对后实现/接入。

- **入口**：`characters`；GmApplication 请求分发。

- **功能效果**：返回原管理范围中的实际角色身份和存档摘要；只读查询不初始化或修复角色。

- **边界与验收**：按源校验参数、目标、权限与当前在线状态；核对返回结构和实际库。读动作证明无副作用；写动作验证成功、冲突、重复请求、失败、在线缓存及重登，适用审计/回执/撤销的操作必须关联实际记录。

- **C# 依据**：[GmApplication.cs:82](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GmApplication.cs#L82)

#### G-013 读取GM角色面板

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P2；未建立本动作完整 dev 管理链路交付证据，需核对后实现/接入。

- **入口**：`gm-panel`；GmApplication 请求分发。

- **功能效果**：按合法charId读取原GM面板的完整字段和可编辑状态，在线与离线限制真实反映。

- **边界与验收**：按源校验参数、目标、权限与当前在线状态；核对返回结构和实际库。读动作证明无副作用；写动作验证成功、冲突、重复请求、失败、在线缓存及重登，适用审计/回执/撤销的操作必须关联实际记录。

- **C# 依据**：[GmApplication.cs:84](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GmApplication.cs#L84)

#### G-014 修改GM角色面板

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P2；未建立本动作完整 dev 管理链路交付证据，需核对后实现/接入。

- **入口**：`gm-panel-edit`；GmApplication 请求分发。

- **功能效果**：在原游戏会话与数据库一致性入口内校验并更新允许字段，在线角色按源采用新记录，禁止任意JSON覆盖。

- **边界与验收**：按源校验参数、目标、权限与当前在线状态；核对返回结构和实际库。读动作证明无副作用；写动作验证成功、冲突、重复请求、失败、在线缓存及重登，适用审计/回执/撤销的操作必须关联实际记录。

- **C# 依据**：[GmApplication.cs:85](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GmApplication.cs#L85)

#### G-015 查询本人拍卖管理信息

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P2；未建立本动作完整 dev 管理链路交付证据，需核对后实现/接入。

- **入口**：`gm-auction-own`；GmApplication 请求分发。

- **功能效果**：使用原只读边界返回目标归属的订单与状态，不把只读接口扩展为管理端强制成交。

- **边界与验收**：按源校验参数、目标、权限与当前在线状态；核对返回结构和实际库。读动作证明无副作用；写动作验证成功、冲突、重复请求、失败、在线缓存及重登，适用审计/回执/撤销的操作必须关联实际记录。

- **C# 依据**：[GmApplication.cs:87](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GmApplication.cs#L87)

#### G-016 读取疲劳管理信息

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P2；未建立本动作完整 dev 管理链路交付证据，需核对后实现/接入。

- **入口**：`fatigue-status`；GmApplication 请求分发。

- **功能效果**：返回目标角色及相关周期、上限和当前疲劳信息，保持源Getter和日期行为。

- **边界与验收**：按源校验参数、目标、权限与当前在线状态；核对返回结构和实际库。读动作证明无副作用；写动作验证成功、冲突、重复请求、失败、在线缓存及重登，适用审计/回执/撤销的操作必须关联实际记录。

- **C# 依据**：[GmApplication.cs:89](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GmApplication.cs#L89)

#### G-017 修改疲劳

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P2；未建立本动作完整 dev 管理链路交付证据，需核对后实现/接入。

- **入口**：`fatigue`；GmApplication 请求分发。

- **功能效果**：使用GmWrite审计和原合法范围修改疲劳，在线缓存与物理记录按源同步；失败不只改一边。

- **边界与验收**：按源校验参数、目标、权限与当前在线状态；核对返回结构和实际库。读动作证明无副作用；写动作验证成功、冲突、重复请求、失败、在线缓存及重登，适用审计/回执/撤销的操作必须关联实际记录。

- **C# 依据**：[GmApplication.cs:91](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GmApplication.cs#L91)

#### G-018 读取金币管理信息

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P2；未建立本动作完整 dev 管理链路交付证据，需核对后实现/接入。

- **入口**：`gold-status`；GmApplication 请求分发。

- **功能效果**：显示目标角色实际金币及原管理状态，不以旧Selected显示缓存替代权威查询。

- **边界与验收**：按源校验参数、目标、权限与当前在线状态；核对返回结构和实际库。读动作证明无副作用；写动作验证成功、冲突、重复请求、失败、在线缓存及重登，适用审计/回执/撤销的操作必须关联实际记录。

- **C# 依据**：[GmApplication.cs:93](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GmApplication.cs#L93)

#### G-019 修改金币

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P2；未建立本动作完整 dev 管理链路交付证据，需核对后实现/接入。

- **入口**：`gold`；GmApplication 请求分发。

- **功能效果**：校验目标和金额，保存原金币修改记录及审计，在线状态按原同步；上限、负数和并发处理一致。

- **边界与验收**：按源校验参数、目标、权限与当前在线状态；核对返回结构和实际库。读动作证明无副作用；写动作验证成功、冲突、重复请求、失败、在线缓存及重登，适用审计/回执/撤销的操作必须关联实际记录。

- **C# 依据**：[GmApplication.cs:95](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GmApplication.cs#L95)

#### G-020 读取点券管理信息

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P2；未建立本动作完整 dev 管理链路交付证据，需核对后实现/接入。

- **入口**：`cera-status`；GmApplication 请求分发。

- **功能效果**：返回账号或角色原点券归属的余额及管理状态，不能把共享点券重复算到每个角色。

- **边界与验收**：按源校验参数、目标、权限与当前在线状态；核对返回结构和实际库。读动作证明无副作用；写动作验证成功、冲突、重复请求、失败、在线缓存及重登，适用审计/回执/撤销的操作必须关联实际记录。

- **C# 依据**：[GmApplication.cs:97](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GmApplication.cs#L97)

#### G-021 修改点券

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P2；未建立本动作完整 dev 管理链路交付证据，需核对后实现/接入。

- **入口**：`cera`；GmApplication 请求分发。

- **功能效果**：按原Cera归属、范围和审计入口修改余额，相关角色重开界面时读到同一账本。

- **边界与验收**：按源校验参数、目标、权限与当前在线状态；核对返回结构和实际库。读动作证明无副作用；写动作验证成功、冲突、重复请求、失败、在线缓存及重登，适用审计/回执/撤销的操作必须关联实际记录。

- **C# 依据**：[GmApplication.cs:99](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GmApplication.cs#L99)

#### G-022 修改角色等级

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P2；未建立本动作完整 dev 管理链路交付证据，需核对后实现/接入。

- **入口**：`level`；GmApplication 请求分发。

- **功能效果**：按原等级范围和经验规则变更，保留源技能、任务和在线同步要求，不能仅写Level字段而不处理配套状态。

- **边界与验收**：按源校验参数、目标、权限与当前在线状态；核对返回结构和实际库。读动作证明无副作用；写动作验证成功、冲突、重复请求、失败、在线缓存及重登，适用审计/回执/撤销的操作必须关联实际记录。

- **C# 依据**：[GmApplication.cs:101](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GmApplication.cs#L101)

#### G-023 读取角色任务

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P2；未建立本动作完整 dev 管理链路交付证据，需核对后实现/接入。

- **入口**：`quests`；GmApplication 请求分发。

- **功能效果**：返回目标角色的原任务资料，区分已接、已完成和可修改项。

- **边界与验收**：按源校验参数、目标、权限与当前在线状态；核对返回结构和实际库。读动作证明无副作用；写动作验证成功、冲突、重复请求、失败、在线缓存及重登，适用审计/回执/撤销的操作必须关联实际记录。

- **C# 依据**：[GmApplication.cs:103](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GmApplication.cs#L103)

#### G-024 查询任务管理目录

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P2；未建立本动作完整 dev 管理链路交付证据，需核对后实现/接入。

- **入口**：`task-list`；GmApplication 请求分发。

- **功能效果**：按原筛选、分页和账号角色条件返回可管理任务及状态，不把不允许管理的任务混入。

- **边界与验收**：按源校验参数、目标、权限与当前在线状态；核对返回结构和实际库。读动作证明无副作用；写动作验证成功、冲突、重复请求、失败、在线缓存及重登，适用审计/回执/撤销的操作必须关联实际记录。

- **C# 依据**：[GmApplication.cs:105](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GmApplication.cs#L105)

#### G-025 离线编辑任务状态

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P2；未建立本动作完整 dev 管理链路交付证据，需核对后实现/接入。

- **入口**：`task-edit`；GmApplication 请求分发。

- **功能效果**：要求目标离线且同账号角色已返回选角，按原管理动作修改任务，保持共享及特殊任务限制。

- **边界与验收**：按源校验参数、目标、权限与当前在线状态；核对返回结构和实际库。读动作证明无副作用；写动作验证成功、冲突、重复请求、失败、在线缓存及重登，适用审计/回执/撤销的操作必须关联实际记录。

- **C# 依据**：[GmApplication.cs:107](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GmApplication.cs#L107)

#### G-026 解锁副本前置

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P2；未建立本动作完整 dev 管理链路交付证据，需核对后实现/接入。

- **入口**：`quest-dungeons`；GmApplication 请求分发。

- **功能效果**：按原token与可编辑角色条件解锁允许的副本前置，审计和角色变更由GmWrite记录。

- **边界与验收**：按源校验参数、目标、权限与当前在线状态；核对返回结构和实际库。读动作证明无副作用；写动作验证成功、冲突、重复请求、失败、在线缓存及重登，适用审计/回执/撤销的操作必须关联实际记录。

- **C# 依据**：[GmApplication.cs:115](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GmApplication.cs#L115)

#### G-027 GM完成指定任务

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P2；未建立本动作完整 dev 管理链路交付证据，需核对后实现/接入。

- **入口**：`quest-complete`；GmApplication 请求分发。

- **功能效果**：按原管理员可操作任务和输入完成任务，保存审计及对应状态，不越过源限制去发非管理范围的奖励。

- **边界与验收**：按源校验参数、目标、权限与当前在线状态；核对返回结构和实际库。读动作证明无副作用；写动作验证成功、冲突、重复请求、失败、在线缓存及重登，适用审计/回执/撤销的操作必须关联实际记录。

- **C# 依据**：[GmApplication.cs:123](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GmApplication.cs#L123)

#### G-028 取消任务完成状态

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P2；未建立本动作完整 dev 管理链路交付证据，需核对后实现/接入。

- **入口**：`quest-uncomplete`；GmApplication 请求分发。

- **功能效果**：按原规则移除目标完成记录并修复相关状态，禁止误清其他任务或共享账号记录。

- **边界与验收**：按源校验参数、目标、权限与当前在线状态；核对返回结构和实际库。读动作证明无副作用；写动作验证成功、冲突、重复请求、失败、在线缓存及重登，适用审计/回执/撤销的操作必须关联实际记录。

- **C# 依据**：[GmApplication.cs:125](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GmApplication.cs#L125)

#### G-029 发送GM邮件

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P2；未建立本动作完整 dev 管理链路交付证据，需核对后实现/接入。

- **入口**：`mail`；GmApplication 请求分发。

- **功能效果**：按目标归属、物品数量、货币、标题正文与批次规则投递真实邮件，返回实际邮件ID和数量。

- **边界与验收**：按源校验参数、目标、权限与当前在线状态；核对返回结构和实际库。读动作证明无副作用；写动作验证成功、冲突、重复请求、失败、在线缓存及重登，适用审计/回执/撤销的操作必须关联实际记录。

- **C# 依据**：[GmApplication.cs:127](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GmApplication.cs#L127)

#### G-030 任务完成券目录

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P2；未建立本动作完整 dev 管理链路交付证据，需核对后实现/接入。

- **入口**：`quest-ticket-list`；GmApplication 请求分发。

- **功能效果**：返回原CompletionTickets.GmCatalog的全部有效券及说明，不向管理端展示无效或本版不支持的券。

- **边界与验收**：按源校验参数、目标、权限与当前在线状态；核对返回结构和实际库。读动作证明无副作用；写动作验证成功、冲突、重复请求、失败、在线缓存及重登，适用审计/回执/撤销的操作必须关联实际记录。

- **C# 依据**：[GmApplication.cs:129](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GmApplication.cs#L129)

#### G-031 发送任务完成券

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P2；未建立本动作完整 dev 管理链路交付证据，需核对后实现/接入。

- **入口**：`quest-ticket-send`；GmApplication 请求分发。

- **功能效果**：验证charId与accountId一致、券在原目录、数量1—99、标题1—40且无控制字符，按原批量邮件交付并返回全部mailIds。

- **边界与验收**：按源校验参数、目标、权限与当前在线状态；核对返回结构和实际库。读动作证明无副作用；写动作验证成功、冲突、重复请求、失败、在线缓存及重登，适用审计/回执/撤销的操作必须关联实际记录。

- **C# 依据**：[GmApplication.cs:131](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GmApplication.cs#L131)

#### G-032 恢复副本次数

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P2；未建立本动作完整 dev 管理链路交付证据，需核对后实现/接入。

- **入口**：`gm-count-reset`；GmApplication 请求分发。

- **功能效果**：要求角色及同账号角色离线，按原范围重置次数并保存GmWrite审计，不能误改永久通关或领取记录。

- **边界与验收**：按源校验参数、目标、权限与当前在线状态；核对返回结构和实际库。读动作证明无副作用；写动作验证成功、冲突、重复请求、失败、在线缓存及重登，适用审计/回执/撤销的操作必须关联实际记录。

- **C# 依据**：[GmApplication.cs:155](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GmApplication.cs#L155)

#### G-033 读取目标邮箱

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P2；未建立本动作完整 dev 管理链路交付证据，需核对后实现/接入。

- **入口**：`inbox`；GmApplication 请求分发。

- **功能效果**：返回目标角色原邮件列表与附件状态，查询不自动领取或删除未领取邮件。

- **边界与验收**：按源校验参数、目标、权限与当前在线状态；核对返回结构和实际库。读动作证明无副作用；写动作验证成功、冲突、重复请求、失败、在线缓存及重登，适用审计/回执/撤销的操作必须关联实际记录。

- **C# 依据**：[GmApplication.cs:164](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GmApplication.cs#L164)

#### G-034 编译开关下的便利指令

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P2；未建立本动作完整 dev 管理链路交付证据，需核对后实现/接入。

- **入口**：`convenience-shortcut`；GmApplication 请求分发。

- **功能效果**：仅CN100_SHORTCUTS启用时按原快捷规则处理，禁用构建不开放该操作，也不静默扩大管理能力。

- **边界与验收**：按源校验参数、目标、权限与当前在线状态；核对返回结构和实际库。读动作证明无副作用；写动作验证成功、冲突、重复请求、失败、在线缓存及重登，适用审计/回执/撤销的操作必须关联实际记录。

- **C# 依据**：[GmApplication.cs:167](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GmApplication.cs#L167)

#### G-035 读取便利配置

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P2；未建立本动作完整 dev 管理链路交付证据，需核对后实现/接入。

- **入口**：`convenience-get`；GmApplication 请求分发。

- **功能效果**：按charId返回源保存的角色便利设置，不初始化业务奖励或改变在线状态。

- **边界与验收**：按源校验参数、目标、权限与当前在线状态；核对返回结构和实际库。读动作证明无副作用；写动作验证成功、冲突、重复请求、失败、在线缓存及重登，适用审计/回执/撤销的操作必须关联实际记录。

- **C# 依据**：[GmApplication.cs:170](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GmApplication.cs#L170)

#### G-036 保存便利配置

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P2；未建立本动作完整 dev 管理链路交付证据，需核对后实现/接入。

- **入口**：`convenience-set`；GmApplication 请求分发。

- **功能效果**：校验角色及配置结构后持久化原便利设置，后续读取和实际便利功能使用相同配置。

- **边界与验收**：按源校验参数、目标、权限与当前在线状态；核对返回结构和实际库。读动作证明无副作用；写动作验证成功、冲突、重复请求、失败、在线缓存及重登，适用审计/回执/撤销的操作必须关联实际记录。

- **C# 依据**：[GmApplication.cs:176](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GmApplication.cs#L176)

#### G-037 查询发放回执

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P2；未建立本动作完整 dev 管理链路交付证据，需核对后实现/接入。

- **入口**：`receipt`；GmApplication 请求分发。

- **功能效果**：按源发放请求标识读取真实执行结果，不能查询到就重新执行原奖励。

- **边界与验收**：按源校验参数、目标、权限与当前在线状态；核对返回结构和实际库。读动作证明无副作用；写动作验证成功、冲突、重复请求、失败、在线缓存及重登，适用审计/回执/撤销的操作必须关联实际记录。

- **C# 依据**：[GmApplication.cs:182](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GmApplication.cs#L182)

#### G-038 准备完整发放方案

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P2；未建立本动作完整 dev 管理链路交付证据，需核对后实现/接入。

- **入口**：`full-prepare`；GmApplication 请求分发。

- **功能效果**：验证角色及原批量方案、约束和材料，产生可审阅准备结果，准备阶段不得伪报资产已到账。

- **边界与验收**：按源校验参数、目标、权限与当前在线状态；核对返回结构和实际库。读动作证明无副作用；写动作验证成功、冲突、重复请求、失败、在线缓存及重登，适用审计/回执/撤销的操作必须关联实际记录。

- **C# 依据**：[GmApplication.cs:183](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GmApplication.cs#L183)

#### G-039 查询完整发放回执

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P2；未建立本动作完整 dev 管理链路交付证据，需核对后实现/接入。

- **入口**：`full-receipt`；GmApplication 请求分发。

- **功能效果**：返回原完整发放的真实批次、状态及结果，对提交结果不明采用原回执恢复方式。

- **边界与验收**：按源校验参数、目标、权限与当前在线状态；核对返回结构和实际库。读动作证明无副作用；写动作验证成功、冲突、重复请求、失败、在线缓存及重登，适用审计/回执/撤销的操作必须关联实际记录。

- **C# 依据**：[GmApplication.cs:184](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GmApplication.cs#L184)

#### G-040 执行完整邮件发放

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P2；未建立本动作完整 dev 管理链路交付证据，需核对后实现/接入。

- **入口**：`full-mail`；GmApplication 请求分发。

- **功能效果**：按已校验方案和原幂等标识实际发放，部分成功、失败重试及全部返回结果可核对。

- **边界与验收**：按源校验参数、目标、权限与当前在线状态；核对返回结构和实际库。读动作证明无副作用；写动作验证成功、冲突、重复请求、失败、在线缓存及重登，适用审计/回执/撤销的操作必须关联实际记录。

- **C# 依据**：[GmApplication.cs:185](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GmApplication.cs#L185)

#### G-041 查询物品可用选项

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P2；未建立本动作完整 dev 管理链路交付证据，需核对后实现/接入。

- **入口**：`item-options`；GmApplication 请求分发。

- **功能效果**：按原itemId返回真实可配置属性或选项，不凭客户端自造参数列表。

- **边界与验收**：按源校验参数、目标、权限与当前在线状态；核对返回结构和实际库。读动作证明无副作用；写动作验证成功、冲突、重复请求、失败、在线缓存及重登，适用审计/回执/撤销的操作必须关联实际记录。

- **C# 依据**：[GmApplication.cs:187](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GmApplication.cs#L187)

#### G-042 读取GM次数字段

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P2；未建立本动作完整 dev 管理链路交付证据，需核对后实现/接入。

- **入口**：`gm-counts`；GmApplication 请求分发。

- **功能效果**：返回原CharStore.GmCounts的全部支持计数，区分账号共享与角色字段。

- **边界与验收**：按源校验参数、目标、权限与当前在线状态；核对返回结构和实际库。读动作证明无副作用；写动作验证成功、冲突、重复请求、失败、在线缓存及重登，适用审计/回执/撤销的操作必须关联实际记录。

- **C# 依据**：[GmApplication.cs:189](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GmApplication.cs#L189)

#### G-043 读取GM装备字段

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P2；未建立本动作完整 dev 管理链路交付证据，需核对后实现/接入。

- **入口**：`gm-gear`；GmApplication 请求分发。

- **功能效果**：返回目标装备的原可管理字段、实例和属性，不丢失复杂打造或期限元数据。

- **边界与验收**：按源校验参数、目标、权限与当前在线状态；核对返回结构和实际库。读动作证明无副作用；写动作验证成功、冲突、重复请求、失败、在线缓存及重登，适用审计/回执/撤销的操作必须关联实际记录。

- **C# 依据**：[GmApplication.cs:190](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GmApplication.cs#L190)

#### G-044 读取GM修改历史

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P2；未建立本动作完整 dev 管理链路交付证据，需核对后实现/接入。

- **入口**：`gm-history`；GmApplication 请求分发。

- **功能效果**：返回目标角色原审计历史和可关联快照，数据只读且归属准确。

- **边界与验收**：按源校验参数、目标、权限与当前在线状态；核对返回结构和实际库。读动作证明无副作用；写动作验证成功、冲突、重复请求、失败、在线缓存及重登，适用审计/回执/撤销的操作必须关联实际记录。

- **C# 依据**：[GmApplication.cs:191](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GmApplication.cs#L191)

#### G-045 预览任务变更

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P2；未建立本动作完整 dev 管理链路交付证据，需核对后实现/接入。

- **入口**：`quest-preview`；GmApplication 请求分发。

- **功能效果**：按当前活动、日期、觉醒及阵营参数给出原任务预览；预览不实际修改任务或发奖。

- **边界与验收**：按源校验参数、目标、权限与当前在线状态；核对返回结构和实际库。读动作证明无副作用；写动作验证成功、冲突、重复请求、失败、在线缓存及重登，适用审计/回执/撤销的操作必须关联实际记录。

- **C# 依据**：[GmApplication.cs:192](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GmApplication.cs#L192)

#### G-046 回退指定GM快照

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P2；未建立本动作完整 dev 管理链路交付证据，需核对后实现/接入。

- **入口**：`gm-undo`；GmApplication 请求分发。

- **功能效果**：按原snapshot和可编辑钱包条件回退合法管理变更，检查当前状态及冲突并记录审计；不能覆盖更新后的合法资产。

- **边界与验收**：按源校验参数、目标、权限与当前在线状态；核对返回结构和实际库。读动作证明无副作用；写动作验证成功、冲突、重复请求、失败、在线缓存及重登，适用审计/回执/撤销的操作必须关联实际记录。

- **C# 依据**：[GmApplication.cs:193](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GmApplication.cs#L193)

#### G-047 编辑指定次数

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P2；未建立本动作完整 dev 管理链路交付证据，需核对后实现/接入。

- **入口**：`gm-count-set`；GmApplication 请求分发。

- **功能效果**：按原可编辑计数字段、作用域和范围设置，持久化后原游戏查询显示一致。

- **边界与验收**：按源校验参数、目标、权限与当前在线状态；核对返回结构和实际库。读动作证明无副作用；写动作验证成功、冲突、重复请求、失败、在线缓存及重登，适用审计/回执/撤销的操作必须关联实际记录。

- **C# 依据**：[GmApplication.cs:194](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GmApplication.cs#L194)

#### G-048 编辑指定装备

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P2；未建立本动作完整 dev 管理链路交付证据，需核对后实现/接入。

- **入口**：`gm-gear-set`；GmApplication 请求分发。

- **功能效果**：按原允许字段编辑真实装备实例，保留无关字段，在线或离线采用原限制及更新路径。

- **边界与验收**：按源校验参数、目标、权限与当前在线状态；核对返回结构和实际库。读动作证明无副作用；写动作验证成功、冲突、重复请求、失败、在线缓存及重登，适用审计/回执/撤销的操作必须关联实际记录。

- **C# 依据**：[GmApplication.cs:195](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GmApplication.cs#L195)

#### G-049 按等级处理任务状态

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P2；未建立本动作完整 dev 管理链路交付证据，需核对后实现/接入。

- **入口**：`quest-level`；GmApplication 请求分发。

- **功能效果**：依据原等级任务管理规则修改允许的任务范围，保持特殊任务与账号共享约束，并记录可追踪结果。

- **边界与验收**：按源校验参数、目标、权限与当前在线状态；核对返回结构和实际库。读动作证明无副作用；写动作验证成功、冲突、重复请求、失败、在线缓存及重登，适用审计/回执/撤销的操作必须关联实际记录。

- **C# 依据**：[GmApplication.cs:196](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GmApplication.cs#L196)

<a id="operations"></a>

## 9. 运行、数据和管理服务

#### O-001 常驻运行

- **最新验收状态（2026-12-29 暂停）**：实际窄范围已验；整项其余场景未当然闭环。

- **优先级／状态**：P0/P1；按实际原生运行入口补齐并验收。

- **入口或时机**：CLI run

- **功能效果**：按原配置载入数据库、认证、游戏、GM及可选远程服务，进入真实长驻运行。

- **验收边界**：配置或数据库失败不显示就绪；停止信号和致命错误能够释放端口和本进程持有的状态。

- **C# 依据**：[Program.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/Program.cs)

#### O-002 后台启动

- **最新验收状态（2026-12-29 暂停）**：实际窄范围已验；整项其余场景未当然闭环。

- **优先级／状态**：P2；需核对现有运行组件与源管理能力。

- **入口或时机**：CLI start

- **功能效果**：按原根目录和进程锁启动正确发行版，状态查询可找到该进程。

- **验收边界**：重复启动不创建两个竞争写入同一状态的实例，工作目录和配置不会误用其他版本。

- **C# 依据**：[Program.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/Program.cs)

#### O-003 主动停止

- **最新验收状态（2026-12-29 暂停）**：实际窄范围已验；整项其余场景未当然闭环。

- **优先级／状态**：P2；需核对现有运行组件与源管理能力。

- **入口或时机**：CLI stop

- **功能效果**：向正确进程请求停止，原连接、日志和持久资源按源释放。

- **验收边界**：不误杀86/95或其他根目录的服务；新请求停止接入，正在执行的存储结果可核对。

- **C# 依据**：[Program.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/Program.cs)

#### O-004 状态查询

- **最新验收状态（2026-12-29 暂停）**：实际窄范围已验；整项其余场景未当然闭环。

- **优先级／状态**：P2；需核对现有运行组件与源管理能力。

- **入口或时机**：CLI status

- **功能效果**：显示原配置、进程及数据库的真实运行状态和错误。

- **验收边界**：服务未启动、进程锁陈旧和数据库不可用分别可判定，查询不改变状态。

- **C# 依据**：[Program.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/Program.cs)

#### O-005 启动预检

- **最新验收状态（2026-12-29 暂停）**：卡级专项已有证据；最终全量回归待做。

- **优先级／状态**：P2；需核对现有运行组件与源管理能力。

- **入口或时机**：CLI preflight

- **功能效果**：检查配置、资源、端口及数据库等原启动条件并返回明确结果。

- **验收边界**：预检与实际运行共用真实规则，不因预检成功而跳过启动时检查。

- **C# 依据**：[Program.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/Program.cs)

#### O-006 显式数据库初始化

- **最新验收状态（2026-12-29 暂停）**：卡级专项已有证据；最终全量回归待做。

- **优先级／状态**：P0/P1；按实际原生运行入口补齐并验收。

- **入口或时机**：CLI initialize-db

- **功能效果**：只在明确初始化命令下建立原表和初始结构，初始化结果可供原服务打开。

- **验收边界**：已有玩家库的重复初始化不能破坏账号、角色、世界或文档；主运行入口不隐式建库。

- **C# 依据**：[Program.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/Program.cs)

#### O-007 数据库验证

- **最新验收状态（2026-12-29 暂停）**：卡级专项已有证据；最终全量回归待做。

- **优先级／状态**：P0/P1；按实际原生运行入口补齐并验收。

- **入口或时机**：CLI validate-db

- **功能效果**：验证原MySQL结构、必须记录和数据一致性，输出实际验证结果。

- **验收边界**：不能用独立测试schema通过代表玩家运行库正确；坏结构和不兼容数据明确失败。

- **C# 依据**：[Program.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/Program.cs)

#### O-008 MySQL备份

- **最新验收状态（2026-12-30 #532）**：实际窄范围已验；O008 #532 显式自有私有运行目录锁与规范新路径，本地现有 MySQL 的 REPEATABLE READ READ ONLY 一致性源格式 ZIP，原始物理行交由 O009 检查；真实生成隔离库的并发快照、无 SQL 写、拒绝非法路径/锁/已存在/坏记录和不覆盖发布，专项 [52682960420](https://github.com/panliming666/dof100-rust/actions/runs/52682960420)/job163041243336 全绿。open→narrow；不含可选 solo-profile、真实数据操作、恢复或远程入口。

- **优先级／状态**：P2；需核对现有运行组件与源管理能力。

- **入口或时机**：CLI backup-mysql

- **功能效果**：在源状态锁和一致性边界下生成原可检验备份及所需配置或状态。

- **验收边界**：备份期间资产不能出现角色/world/doc来自不同时间的组合；不将密码写入普通日志。

- **C# 依据**：[Program.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/Program.cs)

#### O-009 备份检查

- **最新验收状态（2026-12-29 暂停）**：实际窄范围已验；整项其余场景未当然闭环。

- **优先级／状态**：P2；需核对现有运行组件与源管理能力。

- **入口或时机**：CLI inspect-backup

- **功能效果**：读取备份清单、格式、来源与完整性信息，供操作者确认恢复对象。

- **验收边界**：只读检查不覆盖当前库；损坏或不支持版本明确拒绝。

- **C# 依据**：[Program.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/Program.cs)

#### O-010 MySQL恢复

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P2；需核对现有运行组件与源管理能力。

- **入口或时机**：CLI restore-mysql

- **功能效果**：根据源明确恢复流程将验证后的备份恢复到指定运行数据。

- **验收边界**：恢复对象、兼容版本和覆盖条件明确；恢复后账号角色资产与文档可完整核对。

- **C# 依据**：[Program.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/Program.cs)

#### O-011 显式建立账号

- **最新验收状态（2026-12-30 #527）**：实际窄范围已验；O011 #527 显式本地普通新账号 CLI 使用既有账号创建服务，真实新账号普通认证及拒绝专项 [52681454450](https://github.com/panliming666/dof100-rust/actions/runs/52681454450)/job163036266250 全绿；不自动建立/重置库或修改已有账号，不变更权限。open→narrow；非全部运维、数据库故障和源 CLI 参数完全验收。

- **优先级／状态**：P2；需核对现有运行组件与源管理能力。

- **入口或时机**：CLI create-account

- **功能效果**：按原命令参数验证并创建账号，结果能被同发行版认证使用。

- **验收边界**：同名、密码格式、数据库故障和重复执行按源处理，不在业务请求失败时自动建立空账号。

- **C# 依据**：[Program.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/Program.cs)

#### O-012 运行配置读取与校验

- **最新验收状态（2026-12-29 暂停）**：实际窄范围已验；整项其余场景未当然闭环。

- **优先级／状态**：P0/P1；按实际原生运行入口补齐并验收。

- **入口或时机**：AppConfig加载

- **功能效果**：正确读取网络、市场、远程、数据库、资源和原默认值，启动前校验非法组合。

- **验收边界**：配置变化不能悄悄切换到其他版本资源或存储后端；默认本地限制与显式远程能力区分。

- **C# 依据**：[AppConfig.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/AppConfig.cs)

#### O-013 本地默认地址策略

- **最新验收状态（2026-12-29 暂停）**：实际窄范围已验；整项其余场景未当然闭环。

- **优先级／状态**：P2；需核对现有运行组件与源管理能力。

- **入口或时机**：--game-ip与原网络设置

- **功能效果**：保留Source默认回环地址约束和对不支持地址参数的原拒绝。

- **验收边界**：不能为了上线而静默放开所有监听；确需新增部署能力单列变更需求，不冒充既有C#行为。

- **C# 依据**：[Program.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/Program.cs)

#### O-014 游戏监听与多频道共享

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P0/P1；按实际原生运行入口补齐并验收。

- **入口或时机**：原GameServer监听配置

- **功能效果**：按原频道拓扑共享在线角色、队伍、文档缓存和命令权威，各连接绑定正确频道。

- **验收边界**：唯一性范围至少与源拓扑一致；跨进程扩展属于另行设计，不能用分散私有缓存冒充源共享状态。

- **C# 依据**：[GameServer.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs)

#### O-015 UDP监听及转发资源管理

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P0/P1；按实际原生运行入口补齐并验收。

- **入口或时机**：Relay启动与端点变化

- **功能效果**：启动原UDP接收与合法房间转发，过期成员和端点及时清理。

- **验收边界**：有界包长、无效包、未知端点和断线处理正确，不向无关角色转发。

- **C# 依据**：[GameServer.Relay.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.Relay.cs)

#### O-016 本地GM管道

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P2；需核对现有运行组件与源管理能力。

- **入口或时机**：GmPipeHost请求

- **功能效果**：管理客户端可按原本机管道协议读取或提交已开放GM操作。

- **验收边界**：保持原本地权限、请求长度和错误结构；管道故障不破坏进行中的玩家写入。

- **C# 依据**：[GmPipeHost.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GmPipeHost.cs)

#### O-017 远程GM静态页面

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P2；需核对现有运行组件与源管理能力。

- **入口或时机**：GET根页面及脚本样式

- **功能效果**：按原RemoteGmWebHost路径提供匹配版本页面及资源，未启用远程功能时不开放。

- **验收边界**：正确内容类型和原缓存策略；未知路径、错误方法和超限请求按原响应。

- **C# 依据**：[RemoteGmWebHost.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/RemoteGmWebHost.cs)

#### O-018 远程管理会话建立

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P2；需核对现有运行组件与源管理能力。

- **入口或时机**：/api/session

- **功能效果**：按原身份、会话与请求校验建立管理会话，返回原会话状态和防跨站所需字段。

- **验收边界**：使用成熟库保持现有认证与TLS集成；登录失败、频率和过期策略与源一致，不设计密码算法或破解路径。

- **C# 依据**：[RemoteGmWebHost.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/RemoteGmWebHost.cs)

#### O-019 远程管理会话查询

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P2；需核对现有运行组件与源管理能力。

- **入口或时机**：GET /api/session

- **功能效果**：返回当前管理登录状态及原允许信息，不返回口令或私钥。

- **验收边界**：无会话与过期会话的响应和缓存边界保持，查询不产生写操作权限。

- **C# 依据**：[RemoteGmWebHost.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/RemoteGmWebHost.cs)

#### O-020 远程管理注销

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P2；需核对现有运行组件与源管理能力。

- **入口或时机**：/api/logout

- **功能效果**：撤销当前会话并按源清除Cookie或状态，后续管理命令需重新认证。

- **验收边界**：重复注销幂等，不撤销其他独立操作者的会话。

- **C# 依据**：[RemoteGmWebHost.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/RemoteGmWebHost.cs)

#### O-021 远程只读能力集合

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P2；需核对现有运行组件与源管理能力。

- **入口或时机**：/api/command读取操作

- **功能效果**：仅开放原Reads集合，保持账号摘要等只读数据的真实归属及响应结构。

- **验收边界**：读操作不建立资产发放回执、不触发写副作用，未开放命令返回原错误。

- **C# 依据**：[RemoteGmWebHost.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/RemoteGmWebHost.cs)

#### O-022 远程写能力与回执

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P2；需核对现有运行组件与源管理能力。

- **入口或时机**：/api/command写操作

- **功能效果**：按原Writes、操作者、请求ID和payload关联一次真实管理写入，返回并保存实际结果。

- **验收边界**：同ID同请求重放返回原结果，冲突payload、执行中或结果不明按原状态处理；避免双发邮件和双改资产。

- **C# 依据**：[RemoteGmWebHost.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/RemoteGmWebHost.cs)

#### O-023 独立赠礼管理能力

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P2；需核对现有运行组件与源管理能力。

- **入口或时机**：源gift-management能力

- **功能效果**：只有源单独开关允许时读取或保存赠礼活动管理配置，不能复用一般GM读写权限扩大能力。

- **验收边界**：未启用时在建立业务回执前拒绝；配置修订和启用中的二次确认与源一致。

- **C# 依据**：[GmGiftManagementWire.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GmGiftManagementWire.cs)

#### O-024 管理端账号摘要与创建

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P2；需核对现有运行组件与源管理能力。

- **入口或时机**：accounts/create-account远程动作

- **功能效果**：返回真实账号摘要，写动作按原校验建立账号，后续可以正常认证。

- **验收边界**：源只开放的字段与操作范围保持，不返回密码散列等非必要资料。

- **C# 依据**：[RemoteGmWebHost.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/RemoteGmWebHost.cs)

#### O-025 管理写入与在线角色同步

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P2；需核对现有运行组件与源管理能力。

- **入口或时机**：所有原EditGmCharacter动作

- **功能效果**：同一管理修改通过原会话锁序执行，角色逻辑缓存和物理记录在源规定点采用。

- **验收边界**：不能只改SQL使在线玩家继续用旧钱包覆盖；离线专用操作拒绝同账号仍在线的冲突情况。

- **C# 依据**：[GameServer.GmPanel.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.GmPanel.cs)

#### O-026 管理审计与回退

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P2；需核对现有运行组件与源管理能力。

- **入口或时机**：GmWrite/GmHistory/GmUndo

- **功能效果**：按原记录操作来源、目标、变更和回退所需快照，管理界面可查。

- **验收边界**：不记录密码、私钥或玩家敏感令牌；回退需要原状态与钱包条件校验，不盲覆盖新合法修改。

- **C# 依据**：[GmApplication.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GmApplication.cs)

#### O-027 断线清理和未完成业务恢复

- **最新验收状态（2026-12-29 暂停）**：仅独立组件或静态证据；真实入口/整项验收未闭环。

- **优先级／状态**：P2；需核对现有运行组件与源管理能力。

- **入口或时机**：socket finally

- **功能效果**：按原顺序处理公共城镇记忆、交易、队伍、活动时间、在线所有权与休息保存。

- **验收边界**：仅清理本peer实际拥有状态；清理失败不误删新连接或其他角色的运行。

- **C# 依据**：[GameServer.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs)

#### O-028 源数据目录发布

- **最新验收状态（2026-12-29 暂停）**：仅独立组件或静态证据；真实入口/整项验收未闭环。

- **优先级／状态**：P0/P1；按实际原生运行入口补齐并验收。

- **入口或时机**：发行版构建与运行

- **功能效果**：打包同提交的任务、地图、物品、职业、配方、活动和通知资源，运行无需C#参考服务器或测试响应文件。

- **验收边界**：所有目录有来源、版本和散列；不能把生成的预期整包当生产返回文件。

- **C# 依据**：[FreshRoot.csproj](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/FreshRoot.csproj)

#### O-029 100版本部署隔离

- **最新验收状态（2026-12-30 #565）**：实际窄范围已验；O029 #565 实际固定原版与 Rust 显式本地 `validate-db`，仅生成独立源格式空库与另一不兼容空库；源版本1原版/原生各两次通过，受控版本2原版和原生各真实拒绝，恢复1后重新通过，外部格式空库各拒绝、不自动初始化或继承本地数据，所有库元数据/world哈希/空表计数及配置不变；专项 [52690522346](https://github.com/panliming666/dof100-rust/actions/runs/52690522346)/job163065934424 全绿。open→narrow；仅100版本本地数据库模式/版本隔离拒绝证据，不含实际部署、其他版本客户端兼容、远程认证或网络能力。

- **优先级／状态**：P2；需核对现有运行组件与源管理能力。

- **入口或时机**：未来明确部署任务

- **功能效果**：采用100独立端口、挂载、数据库和资源限制，保持客户端与服务端发行版匹配。

- **验收边界**：本文不授权部署，不修改86/95；实施前核对真实目标、备份和可回滚配置。

- **C# 依据**：[Program.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/Program.cs)

#### O-030 完整源对照验收

- **最新验收状态（2026-12-29 暂停）**：仅独立组件或静态证据；真实入口/整项验收未闭环。

- **优先级／状态**：P0/P1；按实际原生运行入口补齐并验收。

- **入口或时机**：每功能交付门禁

- **功能效果**：在GitHub Actions用固定C#与Rust提交运行实际源、真实MySQL与TCP，核对客户端响应和最终持久状态。

- **验收边界**：所有编译和测试遵守用户仅Actions要求；不存在执行的用例不算通过，组件通过不替代宿主链路。

- **C# 依据**：[Program.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/Program.cs)

#### O-031 客户端界面验收记录

- **最新验收状态（2026-12-29 暂停）**：仅独立组件或静态证据；真实入口/整项验收未闭环。

- **优先级／状态**：P0/P1；按实际原生运行入口补齐并验收。

- **入口或时机**：后续明确客户端回归

- **功能效果**：针对真实功能核查按钮、列表、人物外观、提示、到账和断线恢复，将图形结果与接口结果分开记。

- **验收边界**：当前不启动本机客户端；未来依用户指定dnf-test插件及实际版本目标执行，不能用OCR基础通过代表领取到账。

- **C# 依据**：[Program.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/Program.cs)

#### O-032 远程游戏网关注册

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P2；需核对现有运行组件与源管理能力。

- **入口或时机**：RemoteGateway action register

- **功能效果**：注册开放且客户端PVF散列匹配时，按3—30位账号、6—64位密码等源规则新建一个账号，回复实际注册结果。

- **验收边界**：同名只报告已存在，禁止替换已有密码；数据库或并发失败不生成空账号；源地址频率限制和开关生效。

- **C# 依据**：[CharStore.RemoteRegistration.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/CharStore.RemoteRegistration.cs)

#### O-033 远程游戏网关登录

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P2；需核对现有运行组件与源管理能力。

- **入口或时机**：RemoteGateway action login

- **功能效果**：验证真实账号及客户端资源版本，成功建立8小时lease，返回源Ticket、Expires和排序后的开放端口；最大128个有效会话。

- **验收边界**：成熟TLS库使用源TLS1.2/1.3及证书校验；资源不符、错误身份、满会话和频率限制采用源错误；不记录明文密码或票据。

- **C# 依据**：[RemoteGateway.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/RemoteGateway.cs)

#### O-034 远程游戏端口打开

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P2；需核对现有运行组件与源管理能力。

- **入口或时机**：RemoteGateway action open

- **功能效果**：仅有效lease且端口在原允许集合时建立与本地原生服务的双向连接，认证建链后原游戏帧原样传输。

- **验收边界**：单lease最多32条活动连接；非法端口、过期或注销状态拒绝；完成或出错释放计数和资源。

- **C# 依据**：[RemoteGateway.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/RemoteGateway.cs)

#### O-035 远程peer身份桥接及重连

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P2；需核对现有运行组件与源管理能力。

- **入口或时机**：RemotePeerRegistry与OpenAsync

- **功能效果**：将账号、lease和本机桥接地址按源端口注册，第二个游戏连接按源标记重连，真实游戏服务获得匹配身份。

- **验收边界**：桥接端口冲突拒绝，退出finally移除对应注册；不得让另一账号占用旧注册，也不得把任意本机连接当远程已认证。

- **C# 依据**：[RemoteGateway.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/RemoteGateway.cs)

#### O-036 远程游戏注销及到期

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P2；需核对现有运行组件与源管理能力。

- **入口或时机**：RemoteGateway action logout/PruneLeases

- **功能效果**：注销立即撤销lease并取消关联连接；过期lease移除，活跃转发在期限结束时关闭。

- **验收边界**：旧Ticket不能重新open；注销不取消其他独立lease；断开及取消释放监听和活动任务。

- **C# 依据**：[RemoteGateway.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/RemoteGateway.cs)

#### O-037 客户端本地转发兼容

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P2；需核对现有运行组件与源管理能力。

- **入口或时机**：与原配套LoopbackForwarders互通

- **功能效果**：支持原辅助端15秒建链、来源归属检查、回环端口和open应答后原生流转发，无需改原客户端游戏帧。

- **验收边界**：协议Version1与4字节小端长度/2—8192字节JSON限制保持；端口占用及停止按源反馈，不静默另开端口。

- **C# 依据**：[RemoteGateway.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/RemoteGateway.cs)

#### O-038 源修复开关及编译变体

- **最新验收状态（2026-12-29 暂停）**：已审计未闭环；保留具体业务前置/范围差距，未确认整项通过。

- **优先级／状态**：P0/P1；按实际原生运行入口补齐并验收。

- **入口或时机**：ModRules与CN100_SHORTCUTS

- **功能效果**：以源csproj默认开启CN100_SHORTCUTS的发行配置对齐快捷助手；显式关闭变体保持对应功能缺席，同时采用实际修复资源开关。

- **验收边界**：默认发行不能遗漏源已开启功能；缺少宝石/黑鸦等资源修复时保留源不可用，不伪造地图与奖励。

- **C# 依据**：[FreshRoot.csproj](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/FreshRoot.csproj)

<a id="source-noops"></a>

## 10. 原版明确占位、拒绝与静默的范围

| 请求 | 本版应有的效果 | 验收限制 |
|---|---|---|
| C0 | 仅基础确认 | 无账号、角色、位置或资产变化 |
| C65534/SPO1 | 分别处理20/28/30字节的既有兼容布局 | 28字节静默；不扩展身份能力；仅功能互操作 |
| C682 | 源诊断记录后静默 | 无新回包和业务修改 |
| C105 | 源固定拒绝 | 不补造通用宠物入口 |
| C663 | 固定失败1 | 不当作完整团本管理 |
| C668/669/670/696/867 | 固定失败1 | 不添加源未开放能力 |
| C667 | 仅源允许空请求启动对应旧团本入口 | 非空体、错误频道/资格/运行拒绝 |
| C433 | 参数合法后返回源在途空队伍 | 不自行实现派遣收益 |
| C1499 的未结算月榜路径 | 合法筛选返回空榜 | 不把实时贡献伪装成月榜结果 |
| C1256/1270/1314/1929/1957/1959 | 静默 | 无额外状态变化 |
| 未注册 opcode | 源日志及静默 | 无通用成功或资产变更 |
| 圣域原缺失Lv105装备的盒子 | 保持源拒绝 | 不创设源不存在的掉落 |

<a id="delivery"></a>

## 11. 开发依赖、验收和合入安排（未来恢复后采用）

| 阶段 | 必须完成的效果 | 离开阶段的条件 |
|---|---|---|
| M0：基准冻结 | 两仓库dev、资源和数据库结构可追溯；复用既有106证据 | 每条需求建立证据链接和状态；缺证据不默认为已实现 |
| M1：会话与进城 | HTTP认证→585/1/8→创建→C4→完整进城→C7→同/跨角重选→断线重连 | 全阶段包序、独立保存、发送失败、日刷、真实初始Arad、公共落点均通过原生TCP |
| M2：通用资产 | 背包、穿戴、个人/账号仓库、邮件与固定材料实际操作闭环 | 所有实例元数据、满包、并发、幂等和raw/CAS验收通过 |
| M3：普通冒险 | 全源任务/职业/技能，普通图→击杀/拾取→结算→翻牌→退出/续关 | 组件与真正宿主链路均通过，不止ordinary3样例 |
| M4：城镇经济与多人 | 打造、商城、拍卖、交易、组队、公会和UDP | 每个操作的成本、产物、多人视图及断线清理通过 |
| M5：全部运营与特殊玩法 | 第6/7节全部适用子操作、目录、周期及各模式 | 开启活动的真实运行与重复领奖、跨周期、退出恢复通过 |
| M6：管理与发行 | GM49、远程管理、CLI、数据发布、备份恢复 | 发行版独立运行，管理动作可核对；按单独任务安排部署及客户端验收 |

未来可并行实施互不冲突的业务包，但验证和合入必须绑定具体提交；测试进行时允许开发后续独立内容，不能修改正在验收的提交。当前所有并行工作保持停止。本文件不新建会话或代替恢复授权。

每次合入只认该候选提交的证据。Actions 必须实际执行声明的用例，缺少用例、过滤掉失败、零测试、仅编译成功、使用测试schema代替真实存储或读取预期包代替生产计算，都不算本条验收通过。合入 dev 后复核目标SHA，跨模块变更补受影响门禁；不要求与变更无关的重复测试。

故障验收至少区分：业务拒绝、保存前失败、某个独立保存成功后失败、ACK前断线、ACK后通知失败、源捕获发送异常后继续保存、重登恢复、同账号并发与旧peer迟到。具体故障点必须来自该操作实际源调用，不能把某功能的故障证据挪给另一个功能。

<a id="coverage"></a>

## 12. 覆盖索引与可核对证据

### 12.1 主路由 308 个 case/default 标签逐条索引

| C# 行 | 原始标签/条件 | 对应父需求 |
|---|---|---|
| 2543 | `1015 or 1016 or 1017 or 1018` | R-001 |
| 2546 | `17 when RequestStoryResume(body)` | R-002 |
| 2549 | `21` | R-003 |
| 2550 | `25` | R-004 |
| 2551 | `806` | R-005 |
| 2552 | `17 when ChestTownFavorInput(s,body)` | R-006 |
| 2555 | `17 when PriestRequest(s,body)` | R-007 |
| 2558 | `272` | R-008 |
| 2559 | `1956` | R-009 |
| 2560 | `1724` | R-010 |
| 2561 | `1786` | R-011 |
| 2562 | `1782` | R-012 |
| 2562 | `1783` | R-012 |
| 2562 | `1784` | R-012 |
| 2562 | `1822` | R-012 |
| 2562 | `1823` | R-012 |
| 2562 | `1891` | R-012 |
| 2563 | `780` | R-013 |
| 2564 | `1409` | R-014 |
| 2564 | `1411` | R-014 |
| 2564 | `1412` | R-014 |
| 2565 | `1421` | R-015 |
| 2566 | `874` | R-016 |
| 2567 | `1902` | R-017 |
| 2568 | `1903` | R-018 |
| 2569 | `1901` | R-019 |
| 2570 | `17 when LocalBid(s,body,out int offerRaid)` | R-020 |
| 2572 | `17 when TrialTurnInInput(s,body)` | R-021 |
| 2575 | `17` | R-022 |
| 2578 | `290` | R-023 |
| 2578 | `291` | R-023 |
| 2581 | `1405` | R-024 |
| 2582 | `202` | R-025 |
| 2583 | `251` | R-026 |
| 2584 | `256` | R-027 |
| 2585 | `823` | R-028 |
| 2586 | `907` | R-029 |
| 2586 | `908` | R-029 |
| 2587 | `1788` | R-030 |
| 2588 | `81` | R-031 |
| 2588 | `1538` | R-031 |
| 2588 | `1733` | R-031 |
| 2588 | `1826` | R-031 |
| 2589 | `1632` | R-032 |
| 2590 | `1633` | R-033 |
| 2591 | `1769` | R-034 |
| 2592 | `680` | R-035 |
| 2593 | `1107` | R-035 |
| 2594 | `1285` | R-035 |
| 2595 | `1286` | R-035 |
| 2596 | `1287` | R-035 |
| 2597 | `1288` | R-035 |
| 2598 | `1953` | R-035 |
| 2599 | `1954` | R-035 |
| 2600 | `1955` | R-035 |
| 2631 | `613` | R-036 |
| 2632 | `614` | R-036 |
| 2640 | `520 when s.Land!=null` | R-037 |
| 2641 | `1892` | R-038 |
| 2641 | `1893` | R-038 |
| 2642 | `1894` | R-039 |
| 2643 | `1895` | R-040 |
| 2644 | `1896` | R-041 |
| 2645 | `1920` | R-042 |
| 2646 | `1921` | R-043 |
| 2647 | `1593` | R-044 |
| 2647 | `1594` | R-044 |
| 2648 | `681` | R-045 |
| 2649 | `1919` | R-046 |
| 2650 | `1938` | R-047 |
| 2651 | `1939` | R-048 |
| 2652 | `1940` | R-049 |
| 2653 | `1941` | R-050 |
| 2654 | `1942` | R-051 |
| 2655 | `1767` | R-052 |
| 2656 | `1768` | R-053 |
| 2657 | `1772` | R-054 |
| 2658 | `1721` | R-055 |
| 2659 | `1722` | R-056 |
| 2660 | `1561` | R-057 |
| 2661 | `1738` | R-058 |
| 2661 | `1739` | R-058 |
| 2661 | `1740` | R-058 |
| 2662 | `204` | R-059 |
| 2664 | `205` | R-060 |
| 2666 | `80` | R-061 |
| 2668 | `430` | R-062 |
| 2670 | `208` | R-063 |
| 2672 | `1644` | R-064 |
| 2672 | `1736` | R-064 |
| 2674 | `1816` | R-065 |
| 2676 | `1851` | R-066 |
| 2678 | `1852` | R-067 |
| 2679 | `1853` | R-067 |
| 2681 | `1734` | R-068 |
| 2683 | `1908` | R-069 |
| 2685 | `1937` | R-070 |
| 2687 | `1854` | R-071 |
| 2689 | `1855` | R-072 |
| 2691 | `1856` | R-073 |
| 2693 | `1857` | R-074 |
| 2695 | `1859` | R-075 |
| 2697 | `1860` | R-076 |
| 2699 | `1861` | R-077 |
| 2701 | `1862` | R-078 |
| 2703 | `1923` | R-079 |
| 2705 | `1924` | R-080 |
| 2707 | `0` | R-081 |
| 2710 | `65534` | R-082 |
| 2761 | `27` | R-083 |
| 2763 | `1650` | R-084 |
| 2765 | `1651` | R-085 |
| 2766 | `1652` | R-085 |
| 2768 | `1766` | R-086 |
| 2769 | `1818` | R-086 |
| 2770 | `1819` | R-086 |
| 2771 | `1820` | R-086 |
| 2773 | `1817` | R-087 |
| 2775 | `44` | R-088 |
| 2777 | `211` | R-089 |
| 2779 | `212` | R-090 |
| 2781 | `1551` | R-091 |
| 2783 | `1443` | R-092 |
| 2785 | `1565` | R-093 |
| 2787 | `1584` | R-094 |
| 2789 | `1542` | R-095 |
| 2790 | `1629` | R-095 |
| 2793 | `2` | R-096 |
| 2821 | `20` | R-097 |
| 2823 | `19` | R-098 |
| 2833 | `23` | R-099 |
| 2838 | `857` | R-100 |
| 2840 | `305` | R-101 |
| 2842 | `306` | R-102 |
| 2844 | `549` | R-103 |
| 2846 | `462` | R-104 |
| 2849 | `682` | R-105 |
| 2852 | `469` | R-106 |
| 2855 | `495` | R-107 |
| 2858 | `475` | R-108 |
| 2889 | `191` | R-109 |
| 2931 | `1` | R-110 |
| 2956 | `1422` | R-111 |
| 2957 | `1449` | R-111 |
| 2960 | `11` | R-112 |
| 2963 | `10` | R-113 |
| 2966 | `8` | R-114 |
| 2969 | `295` | R-115 |
| 2972 | `637` | R-116 |
| 2981 | `3` | R-117 |
| 3001 | `5` | R-118 |
| 3071 | `6` | R-119 |
| 3101 | `4` | R-120 |
| 3269 | `7` | R-121 |
| 3337 | `63` | R-122 |
| 3346 | `64` | R-123 |
| 3608 | `160` | R-124 |
| 3609 | `510` | R-124 |
| 3612 | `118` | R-125 |
| 3612 | `119` | R-125 |
| 3612 | `1530` | R-125 |
| 3614 | `120` | R-126 |
| 3618 | `777` | R-127 |
| 3620 | `1880` | R-128 |
| 3622 | `494` | R-129 |
| 3624 | `483` | R-130 |
| 3627 | `485` | R-131 |
| 3637 | `28` | R-132 |
| 3640 | `331` | R-133 |
| 3643 | `29` | R-134 |
| 3646 | `30` | R-135 |
| 3649 | `31` | R-136 |
| 3747 | `32` | R-137 |
| 3793 | `33` | R-138 |
| 3903 | `34` | R-139 |
| 3920 | `35` | R-140 |
| 3921 | `623` | R-140 |
| 3956 | `745` | R-141 |
| 3959 | `36` | R-142 |
| 4081 | `132` | R-143 |
| 4087 | `143` | R-144 |
| 4120 | `15` | R-145 |
| 4145 | `1858` | R-146 |
| 4146 | `16` | R-146 |
| 4985 | `37` | R-147 |
| 5092 | `40` | R-148 |
| 5101 | `41` | R-149 |
| 5109 | `255` | R-150 |
| 5110 | `258` | R-150 |
| 5111 | `317` | R-150 |
| 5114 | `39` | R-151 |
| 5579 | `45` | R-152 |
| 5738 | `43` | R-153 |
| 5792 | `1519` | R-154 |
| 5796 | `46` | R-155 |
| 6080 | `449` | R-156 |
| 6081 | `450` | R-156 |
| 6084 | `69` | R-157 |
| 6095 | `70` | R-158 |
| 6118 | `71` | R-159 |
| 6124 | `72` | R-160 |
| 6185 | `507` | R-161 |
| 6191 | `117` | R-162 |
| 6225 | `42` | R-163 |
| 6458 | `12` | R-164 |
| 6461 | `13` | R-165 |
| 6464 | `166` | R-166 |
| 6471 | `1430` | R-167 |
| 6472 | `1436` | R-167 |
| 6475 | `684` | R-168 |
| 6478 | `781` | R-169 |
| 6479 | `782` | R-169 |
| 6480 | `783` | R-169 |
| 6483 | `1793` | R-170 |
| 6484 | `1794` | R-170 |
| 6485 | `1795` | R-170 |
| 6486 | `1798` | R-170 |
| 6487 | `1799` | R-170 |
| 6488 | `1800` | R-170 |
| 6489 | `1801` | R-170 |
| 6490 | `1802` | R-170 |
| 6491 | `1803` | R-170 |
| 6492 | `1804` | R-170 |
| 6493 | `1805` | R-170 |
| 6494 | `1833` | R-170 |
| 6495 | `1834` | R-170 |
| 6496 | `1835` | R-170 |
| 6497 | `1836` | R-170 |
| 6500 | `1395` | R-171 |
| 6501 | `1406` | R-171 |
| 6502 | `1468` | R-171 |
| 6503 | `1469` | R-171 |
| 6504 | `1470` | R-171 |
| 6505 | `1491` | R-171 |
| 6508 | `1810` | R-172 |
| 6511 | `1718` | R-173 |
| 6514 | `1719` | R-174 |
| 6517 | `1875` | R-175 |
| 6520 | `1723` | R-176 |
| 6523 | `1715` | R-177 |
| 6565 | `585` | R-178 |
| 6568 | `100` | R-179 |
| 6571 | `105` | R-180 |
| 6574 | `197` | R-181 |
| 6574 | `198` | R-181 |
| 6574 | `368` | R-181 |
| 6574 | `439` | R-181 |
| 6574 | `1932` | R-181 |
| 6577 | `18` | R-182 |
| 6580 | `22` | R-183 |
| 6583 | `26` | R-184 |
| 6584 | `235` | R-184 |
| 6587 | `9` | R-185 |
| 6590 | `897` | R-186 |
| 6593 | `451` | R-187 |
| 6596 | `99` | R-188 |
| 6599 | `1113` | R-189 |
| 6602 | `338` | R-190 |
| 6605 | `490` | R-191 |
| 6608 | `254` | R-192 |
| 6611 | `236` | R-193 |
| 6611 | `238` | R-193 |
| 6611 | `239` | R-193 |
| 6611 | `240` | R-193 |
| 6611 | `593` | R-193 |
| 6611 | `603` | R-193 |
| 6614 | `590` | R-194 |
| 6617 | `135` | R-195 |
| 6620 | `501` | R-196 |
| 6623 | `592` | R-197 |
| 6626 | `591` | R-198 |
| 6629 | `95` | R-199 |
| 6632 | `96` | R-200 |
| 6635 | `134` | R-201 |
| 6638 | `393` | R-202 |
| 6641 | `>=182 and <=190 or 334 when !AuctionServicesEnabled` | R-203 |
| 6644 | `182` | R-204 |
| 6647 | `183` | R-205 |
| 6650 | `184` | R-206 |
| 6653 | `185` | R-207 |
| 6656 | `186` | R-208 |
| 6659 | `187` | R-209 |
| 6662 | `188` | R-210 |
| 6665 | `189` | R-211 |
| 6668 | `190` | R-212 |
| 6671 | `334` | R-213 |
| 6674 | `863` | R-214 |
| 6677 | `1361` | R-215 |
| 6681 | `1898` | R-216 |
| 6684 | `1353` | R-217 |
| 6689 | `663` | R-218 |
| 6692 | `668` | R-219 |
| 6693 | `669` | R-219 |
| 6694 | `670` | R-219 |
| 6695 | `696` | R-219 |
| 6696 | `867` | R-219 |
| 6699 | `667` | R-220 |
| 6721 | `default` | R-221 |
| 6724 | `38` | R-222 |
| 6727 | `409` | R-223 |
| 6747 | `433` | R-224 |
| 6766 | `1499` | R-225 |
| 6777 | `1256` | R-226 |
| 6778 | `1270` | R-226 |
| 6779 | `1314` | R-226 |
| 6780 | `1929` | R-226 |
| 6781 | `1957` | R-226 |
| 6782 | `1959` | R-226 |

### 12.2 18 个预分发条件与处理顺序

这些条件不是额外18个opcode；它们会改变相同opcode的实际处理者，与第5节专门功能和对应R入口共同验收。

| 顺序 | C# 行 | 原始触发/调用 |
|---|---|---|
| 1 | 2514 | `if(s.Selected!=null && !CurrentPlayer(s) && op is not (1 or 4 or 7 or 8 or 469 or 1715))` |
| 2 | 2519 | `if(await TryPlayerTradeAsync(stream,s,op,body))return;` |
| 3 | 2520 | `if(await TryFreeDuelAsync(stream,s,op,body))return;` |
| 4 | 2521 | `if(op==1438&&CurrentPlayer(s)&&body.Length<=32)` |
| 5 | 2523 | `if(await TryNativeAuctionAsync(stream,s,op,body))return;` |
| 6 | 2524 | `await MaybeAutomaticCardAsync(stream,s,DateTimeOffset.UtcNow);` |
| 7 | 2525 | `if(await HandleOculusMovieAsync(stream,s,remote,op,body))return;` |
| 8 | 2526 | `if(await RouteSpecialPartyAsync(stream,s,remote,op,body))return;` |
| 9 | 2527 | `if(await RouteOrdinaryPartyAsync(stream,s,remote,op,body))return;` |
| 10 | 2528 | `if (await TryGuildAsync(stream,s,op,body)) return;` |
| 11 | 2529 | `if (op is 4 or 36 or 37) _terraniumWindows.Remove(s);` |
| 12 | 2530 | `if (op is 21 or 707 or 885 && await TryTerraniumAsync(stream,s,op,body)) return;` |
| 13 | 2531 | `if (op==17 && await TryEarringTradeAsync(stream,s,body)) return;` |
| 14 | 2532 | `if (op==17 && await TryGrowthRegistrationAsync(stream,s,body)) return;` |
| 15 | 2533 | `if (op==17 && await TryStormChatAsync(stream,s,body)) return;` |
| 16 | 2534 | `if (op==17 && await TrySoloLessonAsync(stream,s,remote,body)) return;` |
| 17 | 2535 | `if(op is 17 or 416 && body.Length!=0 && body[0] is 11 or 12 or 61 or 62 or 77)` |
| 18 | 2540 | `if(op>=650&&op<=662){await HandleAntonOpAsync(stream,s,op,body);return;}` |

### 12.3 Rust dev 原生 TCP 主分发静态入口

以下只列冻结 dev 中显式匹配行，用来识别“组件已有”和“生产主入口可达”的差别。条件内部分流、完整目录和错误路径仍依需求逐项验证；此表不是实现完成率。

| Rust dev 行 | 显式分发 |
|---|---|
| 607 | `9 => {` |
| 620 | `16 => {` |
| 671 | `35 \| 36 \| 623 \| 15 => {` |
| 718 | `585 => {` |
| 738 | `1 => {` |
| 754 | `8 => {` |
| 766 | `5 => {` |
| 811 | `4 => {` |
| 922 | `39 \| 43 => {` |
| 965 | `40 \| 41 => {` |
| 1007 | `46 \| 117 => {` |
| 1042 | `37 \| 42 \| 45 => {` |
| 1156 | `143 => {` |
| 1282 | `120 if session.account.is_some() => {` |
| 1400 | `7 if session.account.is_some() => {` |
| 1421 | `684 => {` |
| 1446 | `637 => {` |
| 1465 | `3 => {` |

依据：[apps/native-host/src/game.rs](https://github.com/panliming666/dof100-rust/blob/8b1fd53184feca002dfa28be22a372fc1ad9311f/apps/native-host/src/game.rs)。原生主分发没有列出某入口不证明整个仓库没有任何相关组件；它意味着还需找到真实接入位置并给出对应业务验收。

### 12.4 源数据与全目录验收清单

| 目录族 | 必须核对的集合与效果 |
|---|---|
| 账号/角色/职业 | 源支持账号字段、所有职业/分支/性别组合、初始技能、装备、转职觉醒、删除限制、名字编码与名册容量 |
| 技能 | 技能ID、等级、前置、点数、固定技能、学习/洗点/封印/切装及命令集全部关系 |
| 任务 | 全任务ID、接受/放弃/完成条件、互斥、前置、脚本目标、分支奖励、完成券、剧情和NPC链 |
| 地图/城镇 | 公共地区、门与坐标、特殊频道、登录房间、普通/剧情/特殊图、全部房间及拓扑、怪物/机关/掉落 |
| 道具/实例 | 栏位、容量、堆叠、锁定、过期/周期、可交易/绑定、品级、打造、宝珠徽章、宠物时装和特殊票据 |
| 商城/配方 | NPC、商品、币种、价格、数量、限购、赠礼、随机池、各类打造配方与失败产物 |
| 活动/玩法 | ActivityControl登记全集、活动窗口和领取子操作、服务日/周、阶段、次数、奖励目录及账号/角色作用域 |
| 运营/管理 | 活动/运营/公会/显示设置结构、默认值、revision、GM动作、远程能力集合、管理回执与审计 |
| 发行资源 | csproj实际EmbeddedResource、压缩JSON、外部链接源与ModRules的实际生效配置；运行不依赖Source测试目录 |

每族记录应有冻结Source与Rust版本的集合差集、记录数、散列、引用完整性、代表行为及异常行为。对缺失项逐ID补齐；对源显式占位项保留占位。目录数据不必为每个同构ID制造一个重复PRD功能，但任何ID缺失都属于该目录需求未完成。

**实际项目链接源也在对齐范围内**：RemoteTransport 的原请求布局、TLS集成与双向转发协议应与第9节网关需求共同验收；ModRules决定部分修复和玩法资源是否可用。不能只扫描FreshRoot目录后漏掉这些构建输入。

- [100CN/02-开发源码/RemoteTransport/LoopbackForwarders.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/RemoteTransport/LoopbackForwarders.cs)
- [100CN/02-开发源码/RemoteTransport/RemoteProtocol.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/RemoteTransport/RemoteProtocol.cs)
- [100CN/02-开发源码/RemoteTransport/RemoteServerCertificate.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/RemoteTransport/RemoteServerCertificate.cs)
- [100CN/02-开发源码/MOD管理核心/PVF合并/ModRules.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/MOD%E7%AE%A1%E7%90%86%E6%A0%B8%E5%BF%83/PVF%E5%90%88%E5%B9%B6/ModRules.cs)

**冻结发行资源逐文件清单**：下表来自实际csproj全部EmbeddedResource声明，含CN100_SHORTCUTS默认开启时的资源和RemoteGm静态资源；所有文件都需有Rust发行对应物或经过说明且不改变行为的等价目录。散列是Source文件原始字节的散列，用于追踪来源，不要求Rust采用同一压缩容器或文本排版。

| 资源 | Source字节数 | SHA-256 |
|---|---:|---|
| [100CN/02-开发源码/精灵的诗歌/src/FreshRoot/RemoteGm/app.css](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/RemoteGm/app.css) | 5612 | `ca481b3b436e555a5dccc5f490d49542804af1c401b66376efbed226136d1258` |
| [100CN/02-开发源码/精灵的诗歌/src/FreshRoot/RemoteGm/app.js](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/RemoteGm/app.js) | 15669 | `c805699937f451cbc1f557c1f841387961b9d68c92afd23d265c054948e26639` |
| [100CN/02-开发源码/精灵的诗歌/src/FreshRoot/RemoteGm/guild-management.js](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/RemoteGm/guild-management.js) | 3857 | `b18974c8ff83917bae7d839cce3aec01b7843fc290880b8b54cbc7365f56ebac` |
| [100CN/02-开发源码/精灵的诗歌/src/FreshRoot/RemoteGm/index.html](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/RemoteGm/index.html) | 17454 | `280da16e4b05e4ba1539241c224f5c96353e73f3d386ce91b492e7717bbbf8b3` |
| [100CN/02-开发源码/精灵的诗歌/src/FreshRoot/RemoteGm/management.js](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/RemoteGm/management.js) | 34022 | `92f337cb9dad3399715bf4d491419e1108b8022298bdd3dc7aead3140e95dd2e` |
| [100CN/02-开发源码/精灵的诗歌/src/FreshRoot/RemoteGm/operating.js](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/RemoteGm/operating.js) | 11352 | `98c7d2e6c3d0e2d03ef6b0fa20a53295913c64271a8a462112a97ebc3bf936cb` |
| [100CN/02-开发源码/精灵的诗歌/src/FreshRoot/account-cargo-policy.json.gz](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/account-cargo-policy.json.gz) | 853535 | `89c1352042bdf7e924a4d7a10bb8cef8cf729f2a13caa64135dd1cb0ee6f3daf` |
| [100CN/02-开发源码/精灵的诗歌/src/FreshRoot/all-job-skills.json](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/all-job-skills.json) | 454036 | `b3be92796defd4f2c2c1e7b589f9ae4dc541edc1178b41f84287441e7d453bd6` |
| [100CN/02-开发源码/精灵的诗歌/src/FreshRoot/armor-craft-cn.json.gz](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/armor-craft-cn.json.gz) | 127532 | `6e2e523cd2c1ee1aaaf7488f451a9593e89b05cfe66573c7fe10bc6b7db03469` |
| [100CN/02-开发源码/精灵的诗歌/src/FreshRoot/attendance-names.json.gz](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/attendance-names.json.gz) | 70059 | `0bfb0ac7a2a00ce3f2ef9f6b32491b5ef4082ec8d447bb2c5d60466ccc73443c` |
| [100CN/02-开发源码/精灵的诗歌/src/FreshRoot/aura-travel.json](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/aura-travel.json) | 6720 | `5cc87290f8112a26274955b9a1a41272320e897439b90dff6bf3e17827a2a21d` |
| [100CN/02-开发源码/精灵的诗歌/src/FreshRoot/avatar-model-jobs.json.gz](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/avatar-model-jobs.json.gz) | 313480 | `b8a3b7a4a8e9d3e385a8a4e6728589ed05e4cad462c00e0b0d6a24ac6a8328a3` |
| [100CN/02-开发源码/精灵的诗歌/src/FreshRoot/avatar-option-rules.json](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/avatar-option-rules.json) | 1576129 | `1f59b748fe2804f7eba37ac5bc62e3c9d837d83d4db6b70fb53003bf01e23659` |
| [100CN/02-开发源码/精灵的诗歌/src/FreshRoot/awakening-profiles.json](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/awakening-profiles.json) | 30812 | `ac9b1946809ae9ba4b80df988b8a57a55847ea6869293dbf9269e33cd284e935` |
| [100CN/02-开发源码/精灵的诗歌/src/FreshRoot/awakening-skill-caps.json](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/awakening-skill-caps.json) | 42666 | `7531cfcc326ae7b951d0a6f03d3710cd87020f41e183e2cf532dfbd5c13be490` |
| [100CN/02-开发源码/精灵的诗歌/src/FreshRoot/battlepass-catalog.json](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/battlepass-catalog.json) | 47395 | `02bb7e185551a316d20417dfe101526b8b4997d284530d25a5b95744e1e0eb5b` |
| [100CN/02-开发源码/精灵的诗歌/src/FreshRoot/blade-dungeon-layouts.json](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/blade-dungeon-layouts.json) | 89906 | `f280625807840be31fd1019f39122225ddebdca3e41c32f6ab422c0dae8318ec` |
| [100CN/02-开发源码/精灵的诗歌/src/FreshRoot/blade-dungeon-rooms.json](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/blade-dungeon-rooms.json) | 60747 | `ff3de3d76cb697aaddee704cb8594571b28900e01a52922f0a1a9d9698e4bd1e` |
| [100CN/02-开发源码/精灵的诗歌/src/FreshRoot/blade-quest-catalog.json](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/blade-quest-catalog.json) | 11994 | `f520983f9b93e0e1a9d3a4f8c4ccf48fdeea2ea9598c1969a7dcbb6d4962cebf` |
| [100CN/02-开发源码/精灵的诗歌/src/FreshRoot/blade-shop.json](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/blade-shop.json) | 11523 | `5ac47127329bc7a9395cc8b73029cb2945307e8d26e5566e907da70b74b86d0d` |
| [100CN/02-开发源码/精灵的诗歌/src/FreshRoot/branch-grants.json](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/branch-grants.json) | 517 | `3f0614356a1792a1980d28fafd3ceeaa2df98d6ce85afa5aa3b39afeb1ba549f` |
| [100CN/02-开发源码/精灵的诗歌/src/FreshRoot/card-reward-items.json](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/card-reward-items.json) | 29929 | `7e25ad8886a5ff109c1fce6b047354f3e340b93b595b928f946a3863fcdde726` |
| [100CN/02-开发源码/精灵的诗歌/src/FreshRoot/dungeon-rewards.json](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/dungeon-rewards.json) | 191555 | `e48c4579232ca69abf03fba863732418e25ac1fb7e2980f275ecf4c2e72cfe88` |
| [100CN/02-开发源码/精灵的诗歌/src/FreshRoot/epic-quest-layouts.json.gz](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/epic-quest-layouts.json.gz) | 23346 | `27e2355ed01cbde6115154e3df05c71a14f061b688738ebb168192de641262ef` |
| [100CN/02-开发源码/精灵的诗歌/src/FreshRoot/epic-quest-rooms.json.gz](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/epic-quest-rooms.json.gz) | 94452 | `68b7bef32b42531a12c702c947c1eb61c2560637936c6b3401769c76bc0522dc` |
| [100CN/02-开发源码/精灵的诗歌/src/FreshRoot/epic-quests-meta.json](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/epic-quests-meta.json) | 50795 | `6609b5027b846acab7be7c5ef4c0a3fafc6caf0ae8f2b17c619b3f79b27d3eb8` |
| [100CN/02-开发源码/精灵的诗歌/src/FreshRoot/equipment-adjustments.json](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/equipment-adjustments.json) | 206272 | `255cbac137be0bc9b866062a76f2cfd6710e5bf5649414f909c8fc8620f2fb04` |
| [100CN/02-开发源码/精灵的诗歌/src/FreshRoot/equipment-craft.json.gz](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/equipment-craft.json.gz) | 17991 | `c8d814cdaeab067cc8391706aa5b41a77392d608856199c3c08e410fe65da80d` |
| [100CN/02-开发源码/精灵的诗歌/src/FreshRoot/equipment-kinds.json.gz](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/equipment-kinds.json.gz) | 524858 | `ada7a58dc242280f34266c4ecad63c0b8ec62d6113c38a86fdd24bfeeec65fc3` |
| [100CN/02-开发源码/精灵的诗歌/src/FreshRoot/equipment-meta.json.gz](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/equipment-meta.json.gz) | 656605 | `79d71de806ef2ae6ef21fc073fb0c71a6b06a26d3242e90c5c00f645ba1a8b40` |
| [100CN/02-开发源码/精灵的诗歌/src/FreshRoot/equipment-price.json.gz](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/equipment-price.json.gz) | 104624 | `6d2fa7f0cbe886a58298ef9114361a5bbd4138bda28e093289b58802136f2d78` |
| [100CN/02-开发源码/精灵的诗歌/src/FreshRoot/equipment-repair.json](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/equipment-repair.json) | 1484552 | `7715ba7e3391311d08cea6c8e595d9ce27361816675840c395f7e8c9c5806ef5` |
| [100CN/02-开发源码/精灵的诗歌/src/FreshRoot/evildom-boss-runes.json](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/evildom-boss-runes.json) | 148336 | `6c1a6c936491368fc102da3d0b8608b4ad5319a21aa63dc4d67c9a8635b6a194` |
| [100CN/02-开发源码/精灵的诗歌/src/FreshRoot/exile-blackcrow-layouts.json](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/exile-blackcrow-layouts.json) | 6959 | `104f7ae93ae80fd15881cc7d453e969fd3c94a93bda6e3da803b453604bf568f` |
| [100CN/02-开发源码/精灵的诗歌/src/FreshRoot/exile-blackcrow-rooms.json](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/exile-blackcrow-rooms.json) | 137522 | `0936bdf6f05142d3c794985b13d419826b3559e46a818a3ac753170d5706bc75` |
| [100CN/02-开发源码/精灵的诗歌/src/FreshRoot/extended-quest-rooms.json](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/extended-quest-rooms.json) | 513156 | `e895ee790c954c23f69507b8345f143effaa9f5099603c53e5f33367def0e70c` |
| [100CN/02-开发源码/精灵的诗歌/src/FreshRoot/gift-resources.json.gz](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/gift-resources.json.gz) | 3277463 | `db929185d18d6f5f2d1cd0797b0843136d889a264a447147a9f352aa76b9fd77` |
| [100CN/02-开发源码/精灵的诗歌/src/FreshRoot/gm-quest-names.json](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/gm-quest-names.json) | 91738 | `d5eb1d9adf59c1db963d25ad9d4cb724b45f29164509ebba3b5ef4c2037aaf92` |
| [100CN/02-开发源码/精灵的诗歌/src/FreshRoot/growth-rune-pools.json](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/growth-rune-pools.json) | 49716 | `6d92970700cb44c3c9c1220b7a0f8d9e370fa455a7e36c6547c2178e7d4bd610` |
| [100CN/02-开发源码/精灵的诗歌/src/FreshRoot/initial-job-skills.json](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/initial-job-skills.json) | 8567 | `5deed1bc6eaaa5975c3c67d62374b62c336dd76a00cb41c5befdd0855bfef7e8` |
| [100CN/02-开发源码/精灵的诗歌/src/FreshRoot/jade-options.json](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/jade-options.json) | 25743 | `ac2a87e0bd100e6647c63a4dd034bb0c1af91328e1ee436ab422b4a3624687a9` |
| [100CN/02-开发源码/精灵的诗歌/src/FreshRoot/legacy-jars.json.gz](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/legacy-jars.json.gz) | 42679 | `aa92f2b72bcb9e7310c7de6346d2a115de67ab71c0b2dcaf24b5a04fb98dd2a6` |
| [100CN/02-开发源码/精灵的诗歌/src/FreshRoot/level-acceleration.json](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/level-acceleration.json) | 67045 | `c73013a51ab4390f06c32586acca52b85907c348b1c9d2d823e81c5f715afcd2` |
| [100CN/02-开发源码/精灵的诗歌/src/FreshRoot/medal-daphne.json](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/medal-daphne.json) | 297542 | `ce0e787a35a047abc2f602dd8bc463ff79440efb15f75c66258c77f5fb230c74` |
| [100CN/02-开发源码/精灵的诗歌/src/FreshRoot/miang-catalog.json.gz](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/miang-catalog.json.gz) | 90892 | `0499b66b2cc2316ee84cf1a6ccb21921885f166f3f2bf8774d37ac271fbf7aeb` |
| [100CN/02-开发源码/精灵的诗歌/src/FreshRoot/miang-dungeons.json.gz](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/miang-dungeons.json.gz) | 13811 | `156b15f5efc75167244b97cab71c8107f0884bf81c155bcd72a2c5663d9621ad` |
| [100CN/02-开发源码/精灵的诗歌/src/FreshRoot/npc-quests.json](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/npc-quests.json) | 143785 | `0fd47111c430859335fe40877127e5b18e362fde2682541a978ca5a024be65cc` |
| [100CN/02-开发源码/精灵的诗歌/src/FreshRoot/oculus-rules.json](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/oculus-rules.json) | 2720 | `53a4027187b5df44661bf66e996fa284b9a83f8396868e61ce3a43250bb3a85a` |
| [100CN/02-开发源码/精灵的诗歌/src/FreshRoot/ozma-raid-layouts.json](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/ozma-raid-layouts.json) | 8767 | `535366783cddef868e6164d871b02fed91f1c9ce16a9d18484abdbaaf0cee7fe` |
| [100CN/02-开发源码/精灵的诗歌/src/FreshRoot/ozma-raid-rooms.json](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/ozma-raid-rooms.json) | 13240 | `54bea7d1cd144c337fac7b71e49d5dba08c7f22070326068a4bc5c794b6e4817` |
| [100CN/02-开发源码/精灵的诗歌/src/FreshRoot/past-quests.json](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/past-quests.json) | 253148 | `5d4a03f7508e34cca7e10d5e5493aa648b9b55d67aa9428dfb0d5f236bcd7d6f` |
| [100CN/02-开发源码/精灵的诗歌/src/FreshRoot/pet-beads.json](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/pet-beads.json) | 39772 | `1ff7931dd42f63f4329625c7d338f73ec43b6acca6989b35a3137337b5538e6c` |
| [100CN/02-开发源码/精灵的诗歌/src/FreshRoot/prey-fiendwar-layouts.json](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/prey-fiendwar-layouts.json) | 11645 | `8da895920863cf4078d0ae66b56bfff39339efab11bc0cfc7ea2d98be84bfed8` |
| [100CN/02-开发源码/精灵的诗歌/src/FreshRoot/prey-fiendwar-rooms.json](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/prey-fiendwar-rooms.json) | 78613 | `8e1daa38d486af45fb60cca46d1161532e90b3e1fd1671d3b1d5a25b6913e189` |
| [100CN/02-开发源码/精灵的诗歌/src/FreshRoot/quest-catalog.json](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/quest-catalog.json) | 526670 | `60bb7c90c301028ee67558341f6f0e14b6a24885ec030b6f8aba413082fd0019` |
| [100CN/02-开发源码/精灵的诗歌/src/FreshRoot/quest-collection-drops.json](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/quest-collection-drops.json) | 40933 | `7857a36a9dfc32fd3dcb2a6f2ebcc6bf02998ffc07b9d99a8f6cf983a6a30f0c` |
| [100CN/02-开发源码/精灵的诗歌/src/FreshRoot/quest-rewards.json.gz](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/quest-rewards.json.gz) | 52527 | `a8940945471ebc102c61c20d1e4796cf0fb42b6e48d04eed647ead332a011280` |
| [100CN/02-开发源码/精灵的诗歌/src/FreshRoot/rune-book.json.gz](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/rune-book.json.gz) | 71308 | `dd326f08ef7c0a7b0f35b0a52c0cfb9150836031777e1a3fa14adfaa55dab1e0` |
| [100CN/02-开发源码/精灵的诗歌/src/FreshRoot/rune-gifts.json.gz](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/rune-gifts.json.gz) | 279411 | `b9dc9f57cac3525fe03b5f341a7434f134cff9966e776753b1ab4c1825a0a151` |
| [100CN/02-开发源码/精灵的诗歌/src/FreshRoot/saint-talisman-box-pool.json](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/saint-talisman-box-pool.json) | 30485 | `7719a886d93043114428a18b7a283931509d75f04faa26a07b2726b8e16c9f9d` |
| [100CN/02-开发源码/精灵的诗歌/src/FreshRoot/sewing-cn.json.gz](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/sewing-cn.json.gz) | 134241 | `9943458dbdf5947d0c52bcda7077008a3e78b36371cb69c6939f7b78960264ba` |
| [100CN/02-开发源码/精灵的诗歌/src/FreshRoot/sewing-pool.json.gz](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/sewing-pool.json.gz) | 43996 | `eafd199df3ab6ed9c0519607b9954ba7a25266ef07fbfa7fcfae99acce6e18dd` |
| [100CN/02-开发源码/精灵的诗歌/src/FreshRoot/shortcut-rules.json](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/shortcut-rules.json) | 1046516 | `398799da84cd3deac4cfafd552087648fc3d1a207c7197bf6b93525b916b3525` |
| [100CN/02-开发源码/精灵的诗歌/src/FreshRoot/sirocco-challenge-layouts.json](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/sirocco-challenge-layouts.json) | 2491 | `7236cc97c14d23ec426eefc335f45aa718e8a812ed6dcb00d7a6ef67ee2e62d1` |
| [100CN/02-开发源码/精灵的诗歌/src/FreshRoot/sirocco-challenge-rooms.json](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/sirocco-challenge-rooms.json) | 3146 | `d3593c07d2aacbe98da6dbb0dc20c3f47d12d6cb9f60b6904292025694575bc7` |
| [100CN/02-开发源码/精灵的诗歌/src/FreshRoot/sirocco-raid-layouts.json](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/sirocco-raid-layouts.json) | 24012 | `e2bf8e7645f46a2a73b569014ef3f071080cd200c376ab21f555015237ce7d42` |
| [100CN/02-开发源码/精灵的诗歌/src/FreshRoot/sirocco-raid-rooms.json](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/sirocco-raid-rooms.json) | 45484 | `2569fe7557f874882471fcc5f834aa4563f73d39fb45f19de73a5cc788e51c72` |
| [100CN/02-开发源码/精灵的诗歌/src/FreshRoot/siroco-quest-layouts.json](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/siroco-quest-layouts.json) | 97125 | `d2118948623965ae29c31a6e5eed330cbf9b3981fd494fb81bd6bd653e27b977` |
| [100CN/02-开发源码/精灵的诗歌/src/FreshRoot/special-dungeon-layouts.json](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/special-dungeon-layouts.json) | 10408 | `62be3115889ba0c2bbf4fa19846057493b2bf41b265de84d62cd288e15f8d465` |
| [100CN/02-开发源码/精灵的诗歌/src/FreshRoot/special-dungeon-rooms.json](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/special-dungeon-rooms.json) | 58838 | `1dabdcdfba395fe7d582cce95368164f5c566307afece93fb65819eee63d5646` |
| [100CN/02-开发源码/精灵的诗歌/src/FreshRoot/story-drops.json.gz](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/story-drops.json.gz) | 32490 | `77dae7f96d3ff76417e9aa7200539009eec72f986870f212893db94faa6e8837` |
| [100CN/02-开发源码/精灵的诗歌/src/FreshRoot/swordman-skills.json](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/swordman-skills.json) | 33519 | `631dfd4d3adbe12d308b179d8f7380917303f51c3eb815137668f13b65605bf7` |
| [100CN/02-开发源码/精灵的诗歌/src/FreshRoot/talisman-box-pool.json](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/talisman-box-pool.json) | 21460 | `1528c28c5149447e7671c2a3a71af2e6652371fdca16a75fe20f5bfb81c41794` |
| [100CN/02-开发源码/精灵的诗歌/src/FreshRoot/tutorial-data.json](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/tutorial-data.json) | 21804 | `bc551d727a73be0076c49bef32ce953558014a1307ad00201335ffa194f72f62` |
| [100CN/02-开发源码/精灵的诗歌/src/FreshRoot/vagabond-lightsabers.json](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/vagabond-lightsabers.json) | 8146 | `edab01797c719be01f229d761ec77166467f74ae91deea0083e16560b293b25c` |
| [100CN/02-开发源码/精灵的诗歌/src/FreshRoot/weapon-craft-cn.json.gz](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/weapon-craft-cn.json.gz) | 90725 | `980eaefaeb67ce940e2eca0721d758351301a359fe6e07befad38ac8d873b7de` |
| [100CN/02-开发源码/精灵的诗歌/src/FreshRoot/wear-sale.json.gz](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/wear-sale.json.gz) | 289926 | `701831dfcf94cf3e16ddc34b10f57ca4603793802bb7360b82ae7ba2bcb2d0d2` |
| [100CN/02-开发源码/精灵的诗歌/src/FreshRoot/wisdom-drops.json](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/wisdom-drops.json) | 2288 | `82c10d6f3b1ed900adfc1dccf36201acac888c12c4ea4031ebb02981682c843e` |
| [100CN/02-开发源码/精灵的诗歌/src/FreshRoot/wisdom-pools.json](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/wisdom-pools.json) | 15068 | `7086bb912d54582d4192076ccc6ab124bd82c776acc9141cb36f32a8cc0c2d6d` |

### 12.5 需求直接引用的 C# 文件

链接均固定到本文C#基准，防止后续dev变化使需求依据漂移。

- [Activities03/GameServer.BrokenJar.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/Activities03/GameServer.BrokenJar.cs)
- [Activities03/GameServer.ElfDefenseRoutes03.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/Activities03/GameServer.ElfDefenseRoutes03.cs)
- [Activities03/GameServer.FlowerAttendance.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/Activities03/GameServer.FlowerAttendance.cs)
- [Activities03/GameServer.GoldenDust.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/Activities03/GameServer.GoldenDust.cs)
- [Activities03/GameServer.HoneyTime.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/Activities03/GameServer.HoneyTime.cs)
- [Activities03/GameServer.JewelWorkshop03.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/Activities03/GameServer.JewelWorkshop03.cs)
- [Activities03/GameServer.JoustWindow03.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/Activities03/GameServer.JoustWindow03.cs)
- [Activities03/GameServer.PandaMatch.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/Activities03/GameServer.PandaMatch.cs)
- [Activities03/GameServer.PixelView03.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/Activities03/GameServer.PixelView03.cs)
- [Activities03/GameServer.RecommendedTasks03.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/Activities03/GameServer.RecommendedTasks03.cs)
- [Activities03/GameServer.RewardMail03.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/Activities03/GameServer.RewardMail03.cs)
- [Activities03/GameServer.Ruby03.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/Activities03/GameServer.Ruby03.cs)
- [Activities03/GameServer.RubyMix.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/Activities03/GameServer.RubyMix.cs)
- [Activities03/GameServer.RubyWindow.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/Activities03/GameServer.RubyWindow.cs)
- [Activities03/GameServer.SideMissions.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/Activities03/GameServer.SideMissions.cs)
- [Activities03/GameServer.SkyView03.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/Activities03/GameServer.SkyView03.cs)
- [Activities03/GameServer.SummerJuice03.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/Activities03/GameServer.SummerJuice03.cs)
- [Activities03/GameServer.WeekAttendance.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/Activities03/GameServer.WeekAttendance.cs)
- [Activities03/GameServer.WorldTreeDisplay.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/Activities03/GameServer.WorldTreeDisplay.cs)
- [ActivityControl.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/ActivityControl.cs)
- [AdventureElite.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/AdventureElite.cs)
- [AppConfig.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/AppConfig.cs)
- [AradCampaign.Progress.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/AradCampaign.Progress.cs)
- [AuctionHouse.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/AuctionHouse.cs)
- [AuthHttpHost.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/AuthHttpHost.cs)
- [AuthPending.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/AuthPending.cs)
- [AvatarChangeCN.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/AvatarChangeCN.cs)
- [BattlePassLedger.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/BattlePassLedger.cs)
- [BloodAltar.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/BloodAltar.cs)
- [CharStore.AccountCargo.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/CharStore.AccountCargo.cs)
- [CharStore.AccountFixedMaterials.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/CharStore.AccountFixedMaterials.cs)
- [CharStore.Arad.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/CharStore.Arad.cs)
- [CharStore.AvatarDye.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/CharStore.AvatarDye.cs)
- [CharStore.BlackCrowRemodel.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/CharStore.BlackCrowRemodel.cs)
- [CharStore.BladeSong.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/CharStore.BladeSong.cs)
- [CharStore.CollectBox.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/CharStore.CollectBox.cs)
- [CharStore.Cutscenes.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/CharStore.Cutscenes.cs)
- [CharStore.DailyFatigue.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/CharStore.DailyFatigue.cs)
- [CharStore.DanjinSale.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/CharStore.DanjinSale.cs)
- [CharStore.DevilService.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/CharStore.DevilService.cs)
- [CharStore.ElfResolveOrb.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/CharStore.ElfResolveOrb.cs)
- [CharStore.FallenProducts.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/CharStore.FallenProducts.cs)
- [CharStore.Gifts.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/CharStore.Gifts.cs)
- [CharStore.GoldContracts.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/CharStore.GoldContracts.cs)
- [CharStore.Growth.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/CharStore.Growth.cs)
- [CharStore.KingContractBox.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/CharStore.KingContractBox.cs)
- [CharStore.LightUpgrade.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/CharStore.LightUpgrade.cs)
- [CharStore.RemoteRegistration.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/CharStore.RemoteRegistration.cs)
- [CharStore.RoleFriends.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/CharStore.RoleFriends.cs)
- [CharStore.RuneWorkshop.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/CharStore.RuneWorkshop.cs)
- [CharStore.Wisdom.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/CharStore.Wisdom.cs)
- [CharStore.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/CharStore.cs)
- [CharacterRename.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/CharacterRename.cs)
- [EpicChoiceCN.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/EpicChoiceCN.cs)
- [EpicPieceCN.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/EpicPieceCN.cs)
- [EpicProductionCN.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/EpicProductionCN.cs)
- [EventSkillUseCN.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/EventSkillUseCN.cs)
- [ExpertShop.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/ExpertShop.cs)
- [FreshRoot.csproj](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/FreshRoot.csproj)
- [GameServer.Abaddon.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.Abaddon.cs)
- [GameServer.ActivityReceipts.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.ActivityReceipts.cs)
- [GameServer.Adjustments.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.Adjustments.cs)
- [GameServer.Adventure.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.Adventure.cs)
- [GameServer.AdventureChallenges.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.AdventureChallenges.cs)
- [GameServer.AdventureRevival.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.AdventureRevival.cs)
- [GameServer.Aeterna.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.Aeterna.cs)
- [GameServer.AeternaBattle.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.AeternaBattle.cs)
- [GameServer.AeternaBook.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.AeternaBook.cs)
- [GameServer.AeternaDaily.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.AeternaDaily.cs)
- [GameServer.AeternaDisguise.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.AeternaDisguise.cs)
- [GameServer.AeternaEssence.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.AeternaEssence.cs)
- [GameServer.AeternaHorn.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.AeternaHorn.cs)
- [GameServer.AeternaSupplies.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.AeternaSupplies.cs)
- [GameServer.AeternaWorkshop.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.AeternaWorkshop.cs)
- [GameServer.Airship.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.Airship.cs)
- [GameServer.AlicePerfume.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.AlicePerfume.cs)
- [GameServer.AltarEntries.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.AltarEntries.cs)
- [GameServer.Amalgamation.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.Amalgamation.cs)
- [GameServer.Anton.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.Anton.cs)
- [GameServer.Arad.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.Arad.cs)
- [GameServer.AradMail.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.AradMail.cs)
- [GameServer.AssaultAuction.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.AssaultAuction.cs)
- [GameServer.AssaultGift.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.AssaultGift.cs)
- [GameServer.AttendanceStone.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.AttendanceStone.cs)
- [GameServer.AuraTravel.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.AuraTravel.cs)
- [GameServer.AutomaticCards.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.AutomaticCards.cs)
- [GameServer.AvatarCraft.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.AvatarCraft.cs)
- [GameServer.AwakeningDialogue.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.AwakeningDialogue.cs)
- [GameServer.AwakeningTrial.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.AwakeningTrial.cs)
- [GameServer.BattlePass.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.BattlePass.cs)
- [GameServer.BlackCrow.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.BlackCrow.cs)
- [GameServer.BladeSong.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.BladeSong.cs)
- [GameServer.Branch.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.Branch.cs)
- [GameServer.BrightEmblem.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.BrightEmblem.cs)
- [GameServer.CareerChange.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.CareerChange.cs)
- [GameServer.CareerPreview.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.CareerPreview.cs)
- [GameServer.CargoCountResync.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.CargoCountResync.cs)
- [GameServer.Carving.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.Carving.cs)
- [GameServer.CashCart.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.CashCart.cs)
- [GameServer.ChannelPresence.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.ChannelPresence.cs)
- [GameServer.CharacterOrder.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.CharacterOrder.cs)
- [GameServer.Chat.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.Chat.cs)
- [GameServer.CollectBox.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.CollectBox.cs)
- [GameServer.CollectionMall.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.CollectionMall.cs)
- [GameServer.CompletionTickets.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.CompletionTickets.cs)
- [GameServer.CosmoFiendWar.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.CosmoFiendWar.cs)
- [GameServer.CrowJewel.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.CrowJewel.cs)
- [GameServer.CrowRescue.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.CrowRescue.cs)
- [GameServer.DanjinExchange.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.DanjinExchange.cs)
- [GameServer.DanjinJourney.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.DanjinJourney.cs)
- [GameServer.DarkDimension.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.DarkDimension.cs)
- [GameServer.DarkWorld.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.DarkWorld.cs)
- [GameServer.Dazzlement.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.Dazzlement.cs)
- [GameServer.DazzlementBox.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.DazzlementBox.cs)
- [GameServer.DestinyAwards.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.DestinyAwards.cs)
- [GameServer.DestinyBackground.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.DestinyBackground.cs)
- [GameServer.DestinyCards.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.DestinyCards.cs)
- [GameServer.DestinyProfile.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.DestinyProfile.cs)
- [GameServer.DestinyRelics.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.DestinyRelics.cs)
- [GameServer.DestinyRun.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.DestinyRun.cs)
- [GameServer.DevilBuffs.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.DevilBuffs.cs)
- [GameServer.DungeonRewards.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.DungeonRewards.cs)
- [GameServer.Ekern.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.Ekern.cs)
- [GameServer.ElfForest.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.ElfForest.cs)
- [GameServer.ElfTree.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.ElfTree.cs)
- [GameServer.EmblemRecipes.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.EmblemRecipes.cs)
- [GameServer.EnlightenmentScene.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.EnlightenmentScene.cs)
- [GameServer.EnlightenmentScroll.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.EnlightenmentScroll.cs)
- [GameServer.EntryState.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.EntryState.cs)
- [GameServer.EquipmentCraft.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.EquipmentCraft.cs)
- [GameServer.Exile.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.Exile.cs)
- [GameServer.ExileRetryMail.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.ExileRetryMail.cs)
- [GameServer.ExpertJobs.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.ExpertJobs.cs)
- [GameServer.ExtendedRooms.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.ExtendedRooms.cs)
- [GameServer.FactionQuestion.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.FactionQuestion.cs)
- [GameServer.FestivalPrivilege.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.FestivalPrivilege.cs)
- [GameServer.FestivalRoutes.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.FestivalRoutes.cs)
- [GameServer.FestivalTime.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.FestivalTime.cs)
- [GameServer.FestivalWeek.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.FestivalWeek.cs)
- [GameServer.ForestSpice.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.ForestSpice.cs)
- [GameServer.Forging.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.Forging.cs)
- [GameServer.FreeDuel.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.FreeDuel.cs)
- [GameServer.Gathering.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.Gathering.cs)
- [GameServer.Gifts.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.Gifts.cs)
- [GameServer.GiteeLoginGift.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.GiteeLoginGift.cs)
- [GameServer.GmPanel.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.GmPanel.cs)
- [GameServer.GraveTower.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.GraveTower.cs)
- [GameServer.GraveTowerQuest.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.GraveTowerQuest.cs)
- [GameServer.GriefTower.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.GriefTower.cs)
- [GameServer.GrowthDungeons.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.GrowthDungeons.cs)
- [GameServer.GrowthTickets.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.GrowthTickets.cs)
- [GameServer.Guild.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.Guild.cs)
- [GameServer.GuildApplications.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.GuildApplications.cs)
- [GameServer.GuildExtension.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.GuildExtension.cs)
- [GameServer.GuildInvitations.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.GuildInvitations.cs)
- [GameServer.InformNotices.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.InformNotices.cs)
- [GameServer.Inheritance.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.Inheritance.cs)
- [GameServer.InstantEmotes.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.InstantEmotes.cs)
- [GameServer.InventorySort.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.InventorySort.cs)
- [GameServer.JarWindow.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.JarWindow.cs)
- [GameServer.JewelKhazan.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.JewelKhazan.cs)
- [GameServer.JewelWatcher.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.JewelWatcher.cs)
- [GameServer.JoannPotions.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.JoannPotions.cs)
- [GameServer.JourneyWindow.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.JourneyWindow.cs)
- [GameServer.KnightEncounter.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.KnightEncounter.cs)
- [GameServer.LevelAcceleration.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.LevelAcceleration.cs)
- [GameServer.LevelAccelerationEntry.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.LevelAccelerationEntry.cs)
- [GameServer.Loading.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.Loading.cs)
- [GameServer.LostLand.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.LostLand.cs)
- [GameServer.LostLandChest.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.LostLandChest.cs)
- [GameServer.LucilleFavor.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.LucilleFavor.cs)
- [GameServer.Mailbox.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.Mailbox.cs)
- [GameServer.MedalDaphne.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.MedalDaphne.cs)
- [GameServer.MermaidQuest.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.MermaidQuest.cs)
- [GameServer.Miang.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.Miang.cs)
- [GameServer.MiangReturns.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.MiangReturns.cs)
- [GameServer.ModCoins.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.ModCoins.cs)
- [GameServer.Mood.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.Mood.cs)
- [GameServer.MythConversion.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.MythConversion.cs)
- [GameServer.NativeAvatarForms.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.NativeAvatarForms.cs)
- [GameServer.NativeOptions.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.NativeOptions.cs)
- [GameServer.NativeOrbForms.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.NativeOrbForms.cs)
- [GameServer.NativeStamina.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.NativeStamina.cs)
- [GameServer.NeoCareer.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.NeoCareer.cs)
- [GameServer.NeoDimension.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.NeoDimension.cs)
- [GameServer.NeoDrops.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.NeoDrops.cs)
- [GameServer.NpcFavor.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.NpcFavor.cs)
- [GameServer.NpcQuests.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.NpcQuests.cs)
- [GameServer.OculusFlow.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.OculusFlow.cs)
- [GameServer.OculusLobby.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.OculusLobby.cs)
- [GameServer.OrdinaryParty.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.OrdinaryParty.cs)
- [GameServer.OrdinaryPrey.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.OrdinaryPrey.cs)
- [GameServer.OzmaChange.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.OzmaChange.cs)
- [GameServer.OzmaCompound.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.OzmaCompound.cs)
- [GameServer.OzmaRaid.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.OzmaRaid.cs)
- [GameServer.OzmaSanity.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.OzmaSanity.cs)
- [GameServer.PartyInvites.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.PartyInvites.cs)
- [GameServer.PastQuests.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.PastQuests.cs)
- [GameServer.PcRoomWeapon.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.PcRoomWeapon.cs)
- [GameServer.PersonalCargo.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.PersonalCargo.cs)
- [GameServer.PetItems.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.PetItems.cs)
- [GameServer.PetSkin.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.PetSkin.cs)
- [GameServer.PlayerMenu.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.PlayerMenu.cs)
- [GameServer.PlayerTrade.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.PlayerTrade.cs)
- [GameServer.PowerMaterials.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.PowerMaterials.cs)
- [GameServer.PreyFlight.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.PreyFlight.cs)
- [GameServer.PreyRaid.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.PreyRaid.cs)
- [GameServer.PrivilegeCards.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.PrivilegeCards.cs)
- [GameServer.PrivilegeRentals.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.PrivilegeRentals.cs)
- [GameServer.QuestObjects.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.QuestObjects.cs)
- [GameServer.QuestRewards.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.QuestRewards.cs)
- [GameServer.RaidInvites.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.RaidInvites.cs)
- [GameServer.RaidMissionLink.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.RaidMissionLink.cs)
- [GameServer.Relay.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.Relay.cs)
- [GameServer.RevivalRefill.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.RevivalRefill.cs)
- [GameServer.RubyTransition.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.RubyTransition.cs)
- [GameServer.Sanctuary.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.Sanctuary.cs)
- [GameServer.Santorini.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.Santorini.cs)
- [GameServer.Sewing.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.Sewing.cs)
- [GameServer.Shortcuts.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.Shortcuts.cs)
- [GameServer.SiroccoChallenge.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.SiroccoChallenge.cs)
- [GameServer.SiroccoRaid.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.SiroccoRaid.cs)
- [GameServer.SirocoQuestChain.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.SirocoQuestChain.cs)
- [GameServer.SirocoStory.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.SirocoStory.cs)
- [GameServer.SkillCommands.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.SkillCommands.cs)
- [GameServer.SkillSwitch.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.SkillSwitch.cs)
- [GameServer.SkillTraining.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.SkillTraining.cs)
- [GameServer.SkinStorage.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.SkinStorage.cs)
- [GameServer.SkyCastle.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.SkyCastle.cs)
- [GameServer.Social.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.Social.cs)
- [GameServer.SoloLogin.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.SoloLogin.cs)
- [GameServer.SoloOzma.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.SoloOzma.cs)
- [GameServer.SoloPlanets.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.SoloPlanets.cs)
- [GameServer.SoloRaidSupport.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.SoloRaidSupport.cs)
- [GameServer.SoloSirocco.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.SoloSirocco.cs)
- [GameServer.SoulRush.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.SoulRush.cs)
- [GameServer.SoulTournament.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.SoulTournament.cs)
- [GameServer.SpecialConnections.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.SpecialConnections.cs)
- [GameServer.SpecialDungeons.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.SpecialDungeons.cs)
- [GameServer.StormCleanup.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.StormCleanup.cs)
- [GameServer.StoryBooks.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.StoryBooks.cs)
- [GameServer.StoryCards.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.StoryCards.cs)
- [GameServer.StoryElevator3352.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.StoryElevator3352.cs)
- [GameServer.StoryEntry.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.StoryEntry.cs)
- [GameServer.StoryRequirements.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.StoryRequirements.cs)
- [GameServer.StoryScene.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.StoryScene.cs)
- [GameServer.TalismanBoxes.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.TalismanBoxes.cs)
- [GameServer.TeamBuffs.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.TeamBuffs.cs)
- [GameServer.Terranium.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.Terranium.cs)
- [GameServer.ThroneRooms.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.ThroneRooms.cs)
- [GameServer.TownEffects.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.TownEffects.cs)
- [GameServer.TownParty.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.TownParty.cs)
- [GameServer.TownResume.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.TownResume.cs)
- [GameServer.Transport.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.Transport.cs)
- [GameServer.Tutorials.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.Tutorials.cs)
- [GameServer.UniqueBeasts.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.UniqueBeasts.cs)
- [GameServer.WatcherGauge.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.WatcherGauge.cs)
- [GameServer.WatcherPursuit.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.WatcherPursuit.cs)
- [GameServer.WeddingTrial.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.WeddingTrial.cs)
- [GameServer.WeeklyWindow.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.WeeklyWindow.cs)
- [GameServer.Wisdom.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.Wisdom.cs)
- [GameServer.Wuling.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.Wuling.cs)
- [GameServer.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GameServer.cs)
- [GiftCatalog.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GiftCatalog.cs)
- [GmApplication.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GmApplication.cs)
- [GmGiftManagementWire.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GmGiftManagementWire.cs)
- [GmPipeHost.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GmPipeHost.cs)
- [GuideQuestRewards.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/GuideQuestRewards.cs)
- [LevelStory.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/LevelStory.cs)
- [LostLandCN.Assembly.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/LostLandCN.Assembly.cs)
- [LukeNormal.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/LukeNormal.cs)
- [PartyHub.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/PartyHub.cs)
- [PartyUdp.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/PartyUdp.cs)
- [PetBeads.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/PetBeads.cs)
- [PetProgress.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/PetProgress.cs)
- [PremiumContracts.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/PremiumContracts.cs)
- [Program.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/Program.cs)
- [PurifiedSoul.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/PurifiedSoul.cs)
- [QuestCatalog.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/QuestCatalog.cs)
- [QuestObjectives.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/QuestObjectives.cs)
- [RaidSelection.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/RaidSelection.cs)
- [RemoteGateway.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/RemoteGateway.cs)
- [RemoteGmWebHost.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/RemoteGmWebHost.cs)
- [Revelation.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/Revelation.cs)
- [Sanctuary.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/Sanctuary.cs)
- [SiroccoTrials.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/SiroccoTrials.cs)
- [SkillCatalog.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/SkillCatalog.cs)
- [SoloPerks.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/SoloPerks.cs)
- [TitleBook.TownStay.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/TitleBook.TownStay.cs)
- [TitleBook.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/TitleBook.cs)
- [TownResume.Pvf.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/TownResume.Pvf.cs)
- [WorldTreeStory.cs](https://github.com/panliming666/dof100/blob/68d38fbd5e2a26e6cbef6a500325a27299ddac1f/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/WorldTreeStory.cs)

### 12.6 文档覆盖统计与边界

主分发原文件共 6940 行，SHA-256 `34b296e0c5106fa2fc6faeee890672b78daecb53a6f3b9447e3657f76c89fb78`；静态索引包含 226 组、308 个case/default标签及 18 个预分发条件。索引按主switch层级区分，嵌套switch没有误计为主入口。FreshRoot共 837 个C#文件；本文引用其中 292 个直接业务/目录依据。

| 需求层级 | 条数 |
|---|---:|
| X | 14 |
| R | 226 |
| F | 251 |
| A | 155 |
| D | 120 |
| G | 49 |
| O | 38 |
| 合计（含父子包含关系） | 853 |

本文给出的是剩余交付需求基线，并未宣称所有列项都是零实现，也未把内部辅助方法数当成缺失功能数。主路由和GM动作有完整枚举；目录、玩法阶段及内部分支按上述细分要求验收。尚无完整证据的条目保留在剩余范围，后续只能凭具体实现和证据逐条关闭。
