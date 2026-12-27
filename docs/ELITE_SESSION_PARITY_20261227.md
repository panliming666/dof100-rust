# 精锐编队保存、加载和刷新对照

固定原版：`panliming666/dof100` 的 `dev`，提交 `68d38fbd5e2a26e6cbef6a500325a27299ddac1f`。
此批为独立计划与真实 C# oracle 候选；编译、回归及主线准入由 GitHub Actions 的实际结果决定。本地仅格式化和 Git 静态校验。

## 原版入口及写入归属

| 路径 | 原版边界 | 计划入口 | 状态影响 |
|---|---|---|---|
| C1718 payload | `AdventureElite.cs` 的 `EliteParty.Read`，精确 0x213 字节 | `elite_deployment::read_elite_party` | 纯读取 |
| 编队保存 | `SaveEliteParty`，MySQL，owner 的 Id/account 仍存在于当前角色表 | `elite_deployment::plan_elite_edit` | 只写 owner 对应 AdventureAccount；拒绝不持久化日重置 |
| C1718 handler | `CurrentPlayer` 且所选角色属于会话账号；只有 Town 尝试保存 | `elite_loading::plan_elite_save_command` | 保存后同组 LoadedEliteParty 失效；总回权威 N1762；成功时产生共享通知 |
| C1810 handler | 首先清 LoadedEliteParty；精确两字节 group；CurrentPlayer、owner、频道组匹配 | `elite_loading::plan_elite_load` | 无数据库写入；完整编码成功后赋 EliteOwner 和有效 APC 槽位 |
| 选角/进城重发 | `SendElitePartiesAsync` 只校验 Selected/account，不检查 CurrentPlayer 或 Town | `elite_loading::plan_elite_refresh` | 设置 EliteOwner=self，清 LoadedEliteParty，发送 N1762；无数据库写入 |

保存只验证当前角色表存在 owner 的 Id/account，不要求 `session.Selected.StateJson` 与当前角色行相等。候选名单、等级和职业占用来自当前 roster。C1810 排除队长本人以及与队长同职业的角色时，队长职业取会话 Selected，而成员取当前 roster。事务适配保留这两个来源。

## 包顺序及会话状态

- C1718 未通过 CurrentPlayer/owner 守卫：无包，保留原 EliteOwner 与 LoadedEliteParty。
- C1718 编辑拒绝：仍发送权威 N1762，保留原 LoadedEliteParty。
- C1718 保存成功：先 N1762；若 group=2 且频道类型为 68 或 78，立即调用相同 C1810 流程；随后向同账号城镇成员共享 N1762。
- 共享接收者必须是其他会话，账号相同，CurrentPlayer 成立，AdventureOwner 等于当前 Selected.Id，且 Phase=Town。副本中的同账号成员不接收该通知。
- C1810 没有 Town 相位守卫。失败发送 ACK 类 1810，body=`[0,1,0]`；成功为 ACK1810 `[1]` → N1382 → N1887（原请求 body）。无有效 actors 时也发送成功三包，但 LoadedEliteParty 保持空。
- C1810 频道组：74→1；71 且真实 DarkShip→1；68/73/78→2；其他→0。DarkShip 的完整准入仍由调用方按原版配置及任务判断。

## N1382 详情

详情保留 APC 原零基槽位，使用当前角色的编码姓名、等级、职业、成长、92 字节基础属性、装备栏位开启态、Mode1 装备可变长行和显示技能。不会从完整 N2 截取混入宠物、护石、符文或染色尾段。

装备使用原 GetEquipment 的宽容数字读取、成长到期过滤、勋章显隐和稳定槽位排序。外观期限按原版 Int64 回绕计算；工艺、封印、耐久和附魔使用已有真实源元数据及编码器。勋章槽 32 始终排除普通封印。耐久键支持原版 int.TryParse 别名，遇非法数值保留此前读取结果并停止。

技能使用真实 GetSkills 的最后重复项、空列表初始技能回退，以及 DisplaySkills 的基础攻击 174 和 27 合约第一觉醒显示等级。N1382 仅保留正等级且 id<512 的技能，按 id 排序；槽位超 254 写 255，显示等级裁至 1..255。姓名编码长度为 0 或超过 30、装备数或有效技能数超过 255 时按原版拒绝详情。

本轮没有开放额外频道或自动修理服务，生产准入继续由主线的实际能力守卫决定。网络断连和发送异常由会话传输层处理。

## Actions 专项入口

源对象 `Game.EliteDeployment`：`NativeEliteDeploymentOracle.Read(...)`；源对象 `Game.EliteLoading`：异步 `NativeEliteLoadingOracle.Read(...)`。结果输入均为 `CSHARP_AUTH_SOURCE_JSON`。

| Rust target | ignored exact test | PASS 标记 | 源覆盖 |
|---|---|---|---|
| `elite_deployment` | `actual_csharp_elite_deployment_bindings_days_and_trace_observation` | `NATIVE_ELITE_DEPLOYMENT_CSHARP_PASS` | 39 个绑定/通知例、8192 资格组合、真实 N1762 |
| `elite_deployment` | `actual_csharp_elite_preset_reader_and_store_save` | `NATIVE_ELITE_EDIT_CSHARP_PASS` | 32 个 payload 边界、39 个真实保存例 |
| `elite_loading` | `actual_csharp_elite_actor_loading_equipment_skills_and_guards` | `NATIVE_ELITE_LOADING_CSHARP_PASS` | 48 个实际 C1810 handler 例及完整详情字节 |
| `elite_loading` | `actual_csharp_elite_save_command_refresh_and_peer_broadcasts` | `NATIVE_ELITE_SAVE_COMMAND_CSHARP_PASS` | 48 个实际 C1718 handler 例及真实 Town/Dungeon 同账号 peer |
| `elite_loading` | `actual_csharp_elite_refresh_reset_and_selection_guards` | `NATIVE_ELITE_REFRESH_CSHARP_PASS` | 48 个实际刷新例，含无当前在线身份时仍发送 |