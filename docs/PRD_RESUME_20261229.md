# 2026-12-29 最新 dev 恢复开发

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

## 验证约束

本机仅静态检查和 Git。所有格式、编译、Clippy、Rust/C#、MySQL/TCP 测试均经 GitHub Actions。新专项固定本轮两端 SHA；只运行受影响目标，不使用广泛 `integration/prd-*-candidate-*` 分支名误触发大量旧专项。保持源前置、原断言及账号/角色作用域，完整 PRD 实现后才进行最终全量验收。

新增代码尚未通过专项时，本文只记录开发状态，不宣称功能完成；每次合入后更新 PR、SHA、run/job、有效范围和下一项。
