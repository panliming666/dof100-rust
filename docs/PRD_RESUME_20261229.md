# 2026-12-29 最新 dev 恢复开发

最新交付已到业务dev09599c212319c8724991f377a23ffd651c2a40d9（#451九种觉醒券、#452智慧实际断线重登、#453关闭活动旧战令C4）。C#远端dev重核仍fd72。Root本地完整专项为合入依据，451/452最终Actions通过、453补充运行中；三Agent持续推进开启2520的C4/type30/三HUD、觉醒券职业/50与75阈值、智慧死态请求与复活后重试。613分类16/192/46/356/3保持，具体终态及未覆盖项见[最新交付](PRD_LOCAL_DELIVERIES_20261230.md)，下方早期队列只作历史。

用户已明确恢复完整 PRD 开发，并要求在可用名额内最大并行。当前运行名额为主控加三个子 agent；原独立工作副本全部保留，新增分支从最新 Rust dev 开始。

## 冻结基准及证据范围

- Rust 起点：`86ff9fe2bba098d31545a0f4da326bcaddd792c1`。
- 本轮 C# 新功能目标：`c1a8d2be81b08db83ca07f8595bc9188253f1f09`，来自用户维护仓库最新 dev。
- 旧源 `68d38fbd5e2a26e6cbef6a500325a27299ddac1f` 的历史验收仍仅证明旧源实际测试范围；保留其固定专项，不改写成新源通过。
- GitHub 核查：恢复时无打开的 Rust PR；当前 dev 没有对应 push Actions。既有快照中“暂停”是历史时点，本次恢复取代它。
- 613 叶的原分类保持：16 卡级、185 窄范围、51 组件/静态、358 未闭环、3 历史失败。当前没有新专项终态，不提高完成计数。

## 当前明确开发队列

| 队列 | 工作项 | 源依据 | 交付边界 |
| --- | --- | --- | --- |
| Active / session | C1417 剧情跳过、C498 跟踪任务、C1438 剧情显示设置 | `GameServer.NativeOptions.cs` 与预分发 | 原生当前角色入口、准确存储作用域、原 ACK/静默、不变零写；不调整原资格 |
| Active / inventory | C19 个人仓库 2→2 交换及空源反向拖动 | `GameServer.PersonalCargo.cs` / `SwapCargoSlots` | 验证两端实例/数量/锁定/容量；完整移动属性和期限，真实提交及回包 |
| Active / craft-skills | C778 技能快捷栏完整排列 | `GameServer.SkillSort.cs` | 只排列原有14槽技能，不增删、不改等级/SP；变更保存、不变零写；有效上下文 ACK 后同步 N19 |
| Active / root | 共有接线、候选审查与专项 CI | 新版三个处理入口及原有宿主 | 冻结被测试提交，逐项验证后合入，保留旧专项范围 |
| Ready / session | C1418 实际城镇传送回传 | `GameServer.TownResume.cs` | 首项冻结候选后继续独立开发 |
| Ready / inventory | 账号仓库购买返回计数字段变化 | `CharStore.AccountCargo.cs` | 先核对现有 Rust 确定实际差异，再独立提交 |
| Ready / craft-skills | C29 计划等级批量夹界与新版切装同步 | `GameServer.SkillTraining.cs` / `GameServer.SkillSwitch.cs` | 保留已有旧专项，补新源真实差异 |

主控负责共有 `game.rs` / `lib.rs` 接线、审查、候选推送、精确专项 Actions 和验证后合入。子 agent 负责独立模块、必要测试和源依据；测试期间继续下一独立内容，冻结被验证提交。

## 2026-12-29 本地验证授权与最新结果

最新业务 dev `86a3c9e1` 已包含 PR #365 新版增幅书，通过 head a365915b / Actions52504203824。C19 新 head b2169602 已本地 Source27/Rust27/SQL54/并发1/TCP6 frames9 全过，Actions52516943957 及设置52516943964均通过，PR #361 已合入 dev `045a212075f8aa5a4f20d896520906931e32062b`；C64 同一随机输入依赖和新增 siblings/c1schema 门禁正在本地验证。详细证据与使用方式见 [本地环境记录](LOCAL_PARITY_ENVIRONMENT_20261229.md) 及 [实时恢复快照](PRD_RESTART_STATUS.md)。下方更早候选和失败均保留其历史时点，未把早期通过升级为最终候选通过。

## 验证约束

### 本轮独立验收队列

角色设置与技能排序已从共同候选拆出，经独立提交 `5e619d924b7ed9623a96eebe849973a5b4a28c92` 的设置 [52499426242](https://github.com/panliming666/dof100-rust/actions/runs/52499426242) / job162417223128、排序 [52499426162](https://github.com/panliming666/dof100-rust/actions/runs/52499426162) / job162417222866 全部通过，已由 [PR #362](https://github.com/panliming666/dof100-rust/pull/362) 合入 dev `6b24e46712989bd788b9b5b356b2deaea5ef7982`。原短期分支已自动清理。该交付不含 C19 新模块或其接线。

C19 的 Source27、Rust27、SQL54、并发单胜者均已通过，但真实 TCP 在两端登录后状态一致之后的 C4 世界状态比较失败（仅 AdventureAccounts 分类不同，独立保存次数两端同为3），由独立选角差异任务继续处理；不把该失败改写成仓库完整通过。

第二批候选的 N1370 显示 [52497338637](https://github.com/panliming666/dof100-rust/actions/runs/52497338637)、C29 预设 [52497338353](https://github.com/panliming666/dof100-rust/actions/runs/52497338353)、C64 购买 [52497336876](https://github.com/panliming666/dof100-rust/actions/runs/52497336876)、C65 支付关闭 [52495957103](https://github.com/panliming666/dof100-rust/actions/runs/52495957103)、C102 孵化 [52498657431](https://github.com/panliming666/dof100-rust/actions/runs/52498657431) 和 C1418 退出 [52500215851](https://github.com/panliming666/dof100-rust/actions/runs/52500215851) 已有各自通过范围。C64 仅实际源服务/SQL，未声称真实 NativeTCP 全面通过。C1418 保留原17组并新增6组真实 public archive 保存/触发器覆盖，23组实际源/SQL/发布边界均通过，未声称 NativeTCP 全面覆盖。仍需在独立最终候选核对实际 head 后合入，旧候选成功不自动推断新整合成功。上述状态均不增加 613 叶完成数量。

用户 2026-12-29 最新授权已启用本地环境验证。格式、编译、Clippy、Rust/C#、MySQL/TCP 专项优先本地快速迭代，Actions 补充确认最终候选；此前 Actions-only 限制已被取代。新专项固定本轮两端 SHA；只运行受影响目标，不使用广泛 `integration/prd-*-candidate-*` 分支名误触发大量旧专项。保持源前置、原断言及账号/角色作用域，完整 PRD 实现后才进行最终全量验收。

新增代码尚未通过专项时，本文只记录开发状态，不宣称功能完成；每次合入后更新 PR、SHA、run/job、有效范围和下一项。
