# 原版九号职业未训练成长只读投影

## 固定证据与范围

C# [原始测试源](https://github.com/panliming666/dof100/blob/850dbb6b5d2646170d912e3615f094eaa9dcf798/tests/NativeHighLevelExpMySqlRegression/Program.cs) blob `e9c9f6869b7ace8f3892c551d2c40fc31f908692`，CI [51726287107 / job 159904592386](https://github.com/panliming666/dof100/actions/runs/51726287107/job/159904592386)，实际 **21 PASS**。三个全新合成角色经原版创建后，实际生产 `CharStore.AddExp` 写入独立 MySQL 8.4.13，并从全新 CharStore 和 SQL 原始 role snapshot 读回；原界面等级、原始 JSON 等级/经验、技能及点数一致。每次实际经验变化的 world revision +1；原100级不再增加时无新写入；其他角色、账号、全局及其余角色字段保持一致。测试量是合成输入，不是实际刷图获得的经验。

同一实际九号职业 raw grow=0（未觉醒）、原始22技能均 rank1，ID/槽位保持一致。原始 `initial-job-skills.json` blob `ed772037e0d71df76f68483c576096b0c4b3df98` 的 job9 branch0 全部22条门槛为 Lv1；`CharStore.Branch.cs` blob `1ee7c34bd017954ea3dd9687c9c6732c535151fe` 的 BasicGrants/Grant 以及实际 oracle 验证此闭域无 LV100 新免费技能、未消耗 SP/TP、无觉醒 floor、无专业状态。原始当前100CN 自然点数：

| 等级 | 累计经验门槛 | SP | TP |
|---|---:|---:|---:|
| 86 | 821159015 | 11010 | 37 |
| 90 | 1732686583 | 11970 | 41 |
| 95 | 3320457250 | 13320 | 46 |
| 100 | 5317313722 | 14670 | 51 |

默认100级的实际 C# 跨入100级时保留超出门槛的1点（5317313723），已100级后再+1不会增加或新写。86/90/95 等级在当前100规则中可以继续累积经验。Rust 可选86/90/95封顶差异是本项目新增阶段策略，不宣称 C# 历史版本规则。测试固定全部15个实际 OBS 进程状态以及22个真实技能行，再单独验证可选阶段截断/升级不补发。

## API 边界

`project_native_job9_untrained_growth` 是纯只读投影，核标准出生 profile、同版本真实当前 job/raw grow、严格 `OriginalLevelXp`、完整当前技能行、可用 SP/TP 观察及显式零消耗/零额外点数/无职业、契约与非空任务。Unknown (`None`) 拒绝，非闭域任务集拒绝，不推断哪些任务不会改变技能；重复/缺失/新加/错 rank/slot 均拒绝，不重新分配槽位。当前真实点数必须等于唯一原等级-derived allowance；这个闭域之外不可推断实际可用点数。只读结果不代表数据库角色、奖励授权、身份、实际已提交事件或可以导入高等级角色。

既有 NPL1/2/3、NPT1、SQL、Memory/应用层、通用角色和技能状态均不改。生产授予必须来自独立可信原始事件，并在同一角色及完整实际阶段/版本资料下原子提交；本模块不提供任意经验授予函数。后续需完整技能、职业、觉醒、任务及资产逻辑的独立验证，不能从此闭域扩展为通用成长/实机或生产权限。
