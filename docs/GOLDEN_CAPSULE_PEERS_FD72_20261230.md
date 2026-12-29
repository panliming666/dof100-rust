# fd72 同账号跨连接冒险团等级发布

参考源固定 `fd72e69992bcdf9cf46257469944832420df8a28`，本批在 #425 单会话胶囊链之上，合入基线 `3cb609f10a1423e4e87b0beede87373fe0cf627b` 后继续验证。历史 68/c1 专项保持各自原 pin。

## 玩家效果与采用顺序

一个角色使用黄金胶囊提高账号冒险团等级时，另一个当前在线同账号角色按原顺序收到挑战列表（有变化时）、冒险团资料1331、技能1878和自己的属性N2。接收者在城镇或已真实加载的普通3副本时，分别使用原城镇/副本属性模板。重复使用失败不会重发升级广播；C7已退出选角的连接不接收这些通知。

`PeerEndpoint` 保留与现有 `OwnerBinding` 代际绑定的只读角色/位置/公会/团名显示投影。它只生成响应，不能保存角色或提供 CAS 凭据。更换绑定或退休时清除投影；不会为广播重新读取 SQL 角色并替换接收者的旧 Selected。成功 RememberAdventure 在后续发送之前采用 progress、原 LoginDay 与团名，挑战和熟练度缓存原样保留。接收者自己的下一条命令采用团名/完整属性的会话侧提醒。

发布资料需要提高等级时，原 `share_materials` 的“等级变化直接跳过”限制被实际 Source 支持的1878/属性响应取代。仅进度改变而资料层级不变时，保留原1337路径，不用1331冒充进度包。资料、进度和显示投影均不写 SQL。

## 实际证据

原 C# 使用真正的 `GameServer.HandleAsync(TcpClient, CancellationToken)`，两条 loopback TCP；执行原HTTP登录函数、585/8/C4及637只读屏障，不手工设置已登录、选中或副本状态。Native 同样建立两个真实 TCP，并逐接收连接核对完整帧、原串物理角色、所有账号/世界和文档。

- 城镇接收者：9条业务命令、527帧；欢迎与585/8响应另外逐帧核对。
- 副本接收者：12条业务命令、580帧；由原C36合法门、C16、C37进入真实普通3房间后接收升级。
- 原Store对接收角色做合法外部装备变动后，其SQL装备已空，旧Selected仍有六件；广播属性必须与旧Selected逐字节相同。证明没有用当前SQL角色覆盖旧会话。
- 重复C44、C7退休、再选角色都保留完整响应和持久化断言。
- 新增严格原串检查发现C16疲劳写入的 Value 相等、字符串转义不同。`ordinary3_entry` 最终保存改用共用 `source_state_json::state`，保持原门资格、保存次数与全部原串断言；独立修正提交 `e67fd4c267`。

## 定向复验

工作流：`.github/workflows/rust-native-golden-capsule-peers-fd72.yml`，精确分支 `feat/prd-golden-capsule-peers-candidate-20261230`，GitHub使用固定源码 fresh build。

本地共用 `tools/local-parity/gold-contract.ps1`，独立 suites `golden-capsule-peers-fd72` / `golden-capsule-dungeon-peers-fd72`。两者 exact 均为：

```text
target: golden_growth_capsule_peers_tcp
actual_fd72_golden_capsule_two_connections_share_skills_and_cached_actor
```

不可变 Source 原始证据（摘要只记哈希，不发布私有输入）：

| 范围 | source.json SHA256 | synthetic-replay.json SHA256 |
| --- | --- | --- |
| Town9 | `781c1f7eb14a72f8b2b51361f4d9e9138242adb7d0ce1aa63503cfbd1ab5e13d` | `c2d80f53ac24c54f4a727075d18b8bdd43b92763c8904591cefa221efdf1d34a` |
| Dungeon12 | `eb05029e30aa8f607068f55555549ff7b2a786b9c87e021581c27910c953d18d` | `73252b14cc4af91a6320543e15d7a906801f2207146a626c0251b92ecad2bac5` |

本地 Source 使用已核 fd72 DLL `05146a9e9e767a53fef809ceb43fafd24a27571b5d8a7da7b7d789a6decf98df`，运行时再次校验，不占固定源码构建锁。Source已得证据复验使用合成配置，不重复构建。

## 范围

本批证明两条当前同账号连接的城镇/普通3接收、旧角色视图、重复与退休。多目标轮询顺序、发送失败前缀、改团名与达到冒险团上限后的1337专用分支仍需各自源边界证据；本批不把这些尚未运行的组合记为通过。#425 的原28组角色/账号保存和发送故障、260帧及单消费并发1是独立保留证据。
