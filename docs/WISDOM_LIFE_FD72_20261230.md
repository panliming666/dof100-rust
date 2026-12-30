# 智慧引导死亡、自己复活与第二次付费入场

基线 Source `fd72e69992bcdf9cf46257469944832420df8a28`，调用固定原 DLL（SHA256 `fd27c3c166af4068ee899009ab6e31ba0c367eacc70bfc1cdc70fa79e881e806`）。所有夹具通过原 `CreateCharacter/CommitCharacterState` 保存角色，经真实 C4、1715、城镇门、付费 C16、C37 建立实例；未直接写 PlayerDead 或伪造入场资格。

## 原入口与时序

- `GameServer.cs` C40：仅 Dungeon、未开始结算、已选角、6 字节正文，采用 PlayerDead、清空 PotionReadyAt，再经 `PublishPlayerLifeAsync` 发 N32。重复有效报告仍发 N32；DungeonSelect 或短正文静默。无持久写入。
- `GameServer.AdventureRevival.cs` C41 与 `CharStore.Revival.cs`：当前本人、2 字节目标、同实例且目标已死；无币或错误目标回 ACK41 `[0,0,0]`。单人 Wisdom 没有额外复活次数额度。
- 成功路径按 GetInventory 实际旧格聚合 item1，WithInventory 规范到格1并执行 CommitCharacterState。保存完成后先采用角色、PaidRevivalEntry=本次 DungeonEnteredAt、清死亡，再 ACK41、N32、格1 N14、旧币格 N14 删除。原始 StateJson CAS 与保留的固定池凭据单独核对；仅刷新当前角色 roster authority，未选兄弟角色保持旧缓存。
- Commit 失败或原串过期：ACK41 拒绝，币和死亡状态保留，可重试；真实世界/角色触发器故障会回滚双方，重试只扣一次。
- N32 使用原 SendToSessionAsync 的捕获边界。C40 N32 失败只设置传输失败；C41 ACK 失败时资产和复活已提交；C41 N32 失败被捕获后仍继续尝试 N14，后续 IOException 才退出。服务保留对应完整前缀，宿主关闭坏连接。
- C42 直接回城，死亡归零，不补碎片或执行隐式 C46；再次过门 C16 必须再次消费18石。新 DungeonEnteredAt 与旧运行分开，原 PaidRevivalEntry 仍保存上一运行的值，未因入场擅自清空。

## 交付文件与范围

`wisdom_pillar/life.rs` 复用已证实的 `tutorial_life` GetInventory/币 writer；只增加持有真实 Wisdom Run 的窄准入。旧普通/教程分支保持不变。`dispatch::execute_factory_life` 衔接原有 mail/205/Adventure 公共后置及真实刷新条件。`game_wisdom::life_command` 位于普通 C40/C41 之前，不创建第二份 run 或死亡权威。

正常 Source3 家族包括无币、规范币、两个旧币格；Native SQL27 命令、2次成功保存、原每帧物理/逻辑角色与世界强比。真实 TCP3 家族有登录、6次原生付费入场、27条 life 请求及回城；life包种类、顺序、正文、完整物理行与 revision 变化均按原 Source 验证。

Source SQL故障3/Native15 命令覆盖角色写失败、世界写失败、JSON值相同但原串缩进不同的真实 stale CAS，以及解除故障后的重试。Source发送故障5/Native19 命令覆盖 C40 N32 与 C41 ACK、N32、规范币N14、旧格删除N14，每帧 SQL/Selected/Runtime 和最终提交前缀均比较。

此次未证明多人救援、死亡时仍能提交其它战斗请求、重启后恢复旧未完成副本、全部冷却药品业务、或所有活动/特殊副本复活资格；Wisdom 入场的现有单人资格不变。断线后的新会话仍按正常登录建立新实例，不宣称旧实例续传。正固定池的物理/逻辑基础来自已交付 618afbe，此 slice 尚无正池加复活币组合独立夹具。

## 复跑

独立默认 Plan runner：`tools/local-parity/wisdom-source.ps1`。沿已有33360 UUID、ACL、共享 FreshRoot 锁与随机隔离双库/用户清理契约，复用固定 DLL；日志与 Source JSON 全在 private-wisdom-runs。

```
wisdom-source.ps1 -Execute -LifeFlow -Native <原独立本地参数>
wisdom-source.ps1 -Execute -LifeFlow -Native -Tcp <同参数>
wisdom-source.ps1 -Execute -LifeFlow -LifeFaults -Native <同参数>
wisdom-source.ps1 -Execute -LifeFlow -LifePublication -Native <同参数>
```

精确目标 `wisdom_life_sql::actual_fd72_wisdom_life_original_sql`、`wisdom_life_tcp::actual_fd72_wisdom_life_paid_reentry_tcp`（均 ignored）。固定 Source、Rust1.88、受影响 fmt/strictClippy、全 tests 编译与上述四项由 `.github/workflows/rust-native-wisdom-life-fd72.yml` 和 `ci-life.sh` 执行；分支 `feat/prd-wisdom-life-candidate-20261230`，`bash -n` 已检查。旧32/普通玩法回归并非此次全量重跑。

## 冻结实证

业务 head `fdb38cce9b7ce99923581fa7f80b61a7e8d3279c` 已完整重跑上述四项并全部通过，`cargo check --tests`、库及两专项 strictClippy、受影响 rustfmt、bash语法、git whitespace 均通过。独立 `target-wisdom-life` 当前空闲，所有本轮双库与用户已清理，Source锁已释放。

私有源文件在 `D:/dnf/rust-parity-audit/local-env/private-wisdom-runs/` 下，各项 `source.json` 路径后缀和 SHA256：

| 模式 | 目录 | SHA256 |
|---|---|---|
| 正常 Source3 / Native SQL27 | `20261230010900661-223575c6` | `6b05c9e9fd47232f70af06a54636b7fef31222f11fb3fca52d343315369aa89e` |
| 正常 Source3 / TCP3 | `20261230010921844-4b702433` | `52aa2b66e61c90d41f25f7f24da76a0a2d2d2ca581d229470d38287bd17c83ba` |
| 原SQL/rawCAS3 / Native15 | `20261230010935026-a4e30177` | `842e11f5e8f674cb6c8d9beaedb8d6015a4a3d0ef57af495e5795ef973106194` |
| 原发送故障5 / Native19 | `20261230010942385-7b6f3c72` | `09f9aaa8c5938758551ddeca9502382ba8f374e9965e79919b4398dc8ef81e5b` |

每目录 `summary.json` 均 passed、ResourcesCleaned=true，完整日志保持私有；不把发送故障的服务/SQL对照表述成实际TCP故障注入。
