# 通用合成任务事务的 MySQL 持久基础设施

现有 Rust `QuestService` / `CharacterQuestRepository` 属于通用合成任务步骤，不代表任何原版任务、奖励、NPC、主线剧情或协议。原版任务父子步骤、狩猎、剧情待证扩展不能套用本模型；实际事件必须由可信业务层核验，当前无真实客户端、网络或任务授权。

MySQL adapter 显式持有 open 传入的规则/目录引用（已有 SnapshotCodec 使用的同一数据），在 I/O 前要求目录与规则结构精确相同，拒绝同任务ID/步骤却改变奖励等配置。单角色 SELECT FOR UPDATE 之后验证 owner/revision、复用既有领域代码，验证实际完整快照，CAS UPDATE 影响恰1行，一次 COMMIT 才返回；未提交错误回滚，未知提交不重试。规则变化迁移与跨真实世界授权不属于此切片。不改变核心、快照版本、数据库 schema/权限/SQL fixture、依赖、Memory/File原行为。当角色有已知原生槽时，聚合-only 任务物品变化仍按核心规则拒绝，不伪造原生装备或物品。

## 额外第六套完全独立 v1 合成 fixture

本测试目录仅自建 9000001–9000006 数值，不是任何原版业务数据。用完全独立新 server/datadir/socket/marker/password、原 `adapters/mysql/tests/fixture.sql`，不会复用前五套已有不同规则的数据库。ID900 为现有 UPDATE 拒绝钩子，其他角色11000–11004，无变更 fixture SQL。正常运行：

```sh
cargo +1.88.0 test --manifest-path adapters/mysql/Cargo.toml --locked --offline mysql84_v1_quest_service_contract -- --ignored --nocapture --test-threads=1
```

预期 MYSQL84_V1_QUEST_SERVICE_CONTRACT_PASS。包含父任务顺序、前置、角色/事件/版本绑定、无份额重复奖励、同任务配置篡改（包括规则）、真实双连接争用、材料不足/容量/金币溢出、原生槽拒漂移、实际 SQL 拒写回滚任务/事件/金币/材料奖励，独立普通 Memory 自检。

实际正常停服并重启同一新隔离 datadir/socket 后：

```sh
cargo +1.88.0 test --manifest-path adapters/mysql/Cargo.toml --locked --offline mysql84_v1_quest_service_restart_persistence -- --ignored --nocapture --test-threads=1
```

预期 MYSQL84_V1_QUEST_SERVICE_RESTART_PASS。只有实际停启与两标记才能称真库验收；当前草稿尚未编译、未运行 MySQL。
