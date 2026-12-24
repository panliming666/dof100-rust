# 原版普通单人入场疲劳 MySQL 服务事务

原版证据见 [疲劳基线](FATIGUE_BASELINE.md)（C# 工作仓库现为 panliming666/dof-100）。MySQL 既有 V4 快照本来支持疲劳余额、日锚、消费事件去重，现复用已有 CharacterFatigueRepository 默认方法与 OrdinaryEntryService，不改变核心、快照、生产 SQL、依赖或原版规则。普通单人一点评估仅可信目录中的合成 ID1，绝非真实副本资格，不含剧情/自动任务、多人、GM倍率、特殊玩法或客户端网络。成功才生成已有 N36 body；不发送，未知 COMMIT 不自动重试。

## 与现有第一套 v1 仓储 fixture 联合验收

此测试使用相同 InventoryRules(8, [])、空 QuestCatalog、规则代数1；新增角色10000–10999。fixture.sql 现有触发器增加 ID10900 拒绝 UPDATE，其余 ID/权限不变。仅在隔离、明确授权的现有 v1 合成仓储测试实例上运行，不复用 C19/C21 等不同规则目录的 fixture；不增加数据库阶段或实际玩家库。原单/双角色等验收不变，停服前增加：

```sh
cargo +1.88.0 test --manifest-path adapters/mysql/Cargo.toml --locked --offline mysql84_v1_fatigue_service_contract -- --ignored --nocapture --test-threads=1
```

预期 MYSQL84_V1_FATIGUE_SERVICE_CONTRACT_PASS：真实最后一点、UTC22:00 日期界、同日/未来不回拨、无日期旧余额仅标日、旧事件跨日拒绝、无余额/无原生状态/错误账号及副本、两个独立repo同版本争用仅一胜、触发器拒写无回执、角色原生槽/穿戴/余额/事件全量不发生错误修改。

实际正常停止并重启同一既有 v1 合成服务器后，与原重启测试一起另按名称执行：

```sh
cargo +1.88.0 test --manifest-path adapters/mysql/Cargo.toml --locked --offline mysql84_v1_fatigue_service_restart_persistence -- --ignored --nocapture --test-threads=1
```

预期 MYSQL84_V1_FATIGUE_SERVICE_RESTART_PASS。没有真停启与两输出不得称实际验收。此次草稿未编译，等待统一 CI；无真实客户端、原版入场资格或真实 COMMIT 断链模拟。
