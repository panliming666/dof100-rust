# Memory-only 原版教程阶段可信入口

本切片使用原 `MemoryNativeBirthRepository::start_tutorial`（ff836425）真实合成仓读入口，未修改原方法或旧持久化路径。新 `MemoryTutorialStageGateway` 持服务器所有的不可变 `ProgressionPolicy` + `StageManifest`，由未来可信 host 配置（不能从网络请求读取阶段）。`MemoryTutorialStart` 仍只含原 realm/角色/revision/run/DGN。

先走原完整读锁、账户/角色 owner、原保存 revision、未完成及 job→DGN 检查；原错误保留。只有获得真正 repo-issued 本地 session 才根据 `session.route().job/dungeon` 查询当前源已知 stage key。低阶段未显式配置或要求更高阶段不返回会话；原启动无存储写，拒绝前后角色、世界及账户状态不变。获准才返回原 session，不预先完成教程。默认100从原入口获得相同结果；原先 start_tutorial 保持100兼容，应当只在默认100 host使用，不作为低段runtime旁路。

测试实际 synthetic Memory native birth 生成 job9 Lv1新角色（非手工高级存档），验证三低段空配置拒绝、显式运营规则、原错误优先及默认100等价，前后世界/账户/角色相同。不宣称这些运营配置是历史版本史料。

范围仅合成 Memory ASCII realm；未绑定真正启动配置和持久 realm stage authority、未触及 pinned / NPL3 / MySQL / 客户端或真实路由。没有注入真实战斗/完成证明、也未修改旧教程状态保存。

```sh
cargo fmt --all -- --check
cargo test -p dof100-storage --test memory_native_stage_tutorial --locked
cargo clippy -p dof100-storage --test memory_native_stage_tutorial --locked -- -D warnings
```

以上候选待实际 CI。
