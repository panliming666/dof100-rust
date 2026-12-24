# 原版阵营问答 3868/3869：可信答案规划（待验证）

固定 C# `panliming666/dof100` 当前 `57de1c829bbfd0afaaf9f5be7b69d5b619ecd869`，`CharStore.FactionChoices.cs` f98ce0b0、`GameServer.FactionQuestion.cs` e291848、隔离真实 MySQL 回归 `tests/NativeFactionQuestionMySqlRegression/Program.cs` b7dd37bf。此前 C#719066 实际75项通过，Gitee pinned e2646dcc/e0e3e07c/64518655 与当前实现相符。仅取已证原始数值、请求形状和业务规则，不复制原脚本文本或客户端资源。

- Q3868 非 job11：0→3870，1→3871，2→3873；Q3869 job11：0→3872，1→3874。首次正常接取答题须 Lv85、原前置3867完成、当前自己角色在Town22/3、合法问答已接未完、无其它互斥问答或已存阵营。六字节原 C33 body严格校验echo33、qid、零保留位与有效答案。只解析，不接网络。
- 首次提出需要原子保存答案和ready的计划；同原答案有效重复不写、不再奖，改答拒绝。已完成且真实原存答案相同的重放仅保留原职业合法校验；不添加缺失历史。N342单任务已完成flag投影为answer+1，legacy无答案保留1，未完成0。阵营可见性优先已完成分支→已有显式选择→已接原分支→已完成问答的真实原答案；legacy无选择的 Unrestricted 只是可见性投影，不授权进阶。无实际C34、C31、N561/N342完整帧或奖励发放。
- 可信应用服务只加载实际当前角色版本、对比账号/角色/版本，从真实角色取等级；Rust尚无可持久原版job、场景位置与任务答案状态，它们必须由之后可信的原版任务服务提供且绑定同版本，不能来自客户端自报或合成QuestJournal。接口不调用save。实际答案及ready原子存储、C34完成/奖励、放弃清除职责留给后续真实原任务状态持久化方案。

## 独立专项（尚待真实执行）

```sh
cargo test -p dof100-server --test native_faction_question --locked
```

八个具名测试（覆盖全部五组原答案、真实请求形状、错职业/等级/地点/前置/已有阵营、ready与改答拒绝、legacy优先级及真实Memory角色加载版本检查），初稿尚未fmt/编译或执行测试；等待统一CI。未进行真实客户端或数据库答题。
