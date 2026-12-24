# C# MySQL 与独立 Rust 存储兼容边界

## 已核对的基线

C# 源码审阅：`panliming666/dnf100-cn-mysql` dev [c60393f](https://github.com/panliming666/dnf100-cn-mysql/commit/c60393f52f06608bb9000e37d9c4d2b1e8f386e1)，`100CN/02-开发源码/精灵的诗歌/src/FreshRoot/MySqlNativeStorage.cs`（blob dfa3845c5791ec2f7e3d72d6a0699c1b624cde39）。仅源码审查，未读实际数据库：

| C# 表 | 已观察到的契约 | Rust V1 差异 |
| --- | --- | --- |
| cn100_schema | 单例版本 1，初始化时检查 | 独立格式版本与配置规则代数，不共享版本号 |
| cn100_world | 单例 signed BIGINT revision 与 globals JSON；保存前 FOR UPDATE 检查预期全局版本 | 每角色 unsigned u64 revision，未建立全局存档 |
| cn100_accounts | VARCHAR(128) 账号标识，序号及原生 JSON | 合成非零 u64 账号标识，无原生账号 JSON 或凭证 |
| cn100_characters | INT 角色 ID 1..65535、账号外键、账号/栏位唯一、名称及序号、原生 JSON | 合成非零 u64 角色 ID、owner、独立结构快照；没有原版槽位与状态字段 |
| cn100_documents | 文档键、独立 revision、JSON；读取后进行比较更新 | 本阶段没有文档存储 |

C# 启动在 RepeatableRead 事务中读取同一世界快照，核对索引与 JSON 内身份；保存时对世界单例锁定并比较 revision，差量增删改账号/角色、刷新全局数据及 revision 在同一事务提交，提交后更新进程 baseline。文档事务与世界快照事务独立。真实数据迁移必须保留这种边界，不可把世界 revision 当作每角色 revision，不可原地更新、覆盖或与现有 C# 服务同时写入 cn100_* 表。

## Rust 独立 MySQL 模式 V1 候选（尚未执行）

专用全新数据库，独立账号，禁止在 C# 当前数据库上运行。以下只是未来适配器初始化的模式设计，未运行 DDL、SQL 或 MySQL 集成测试：

```sql
CREATE TABLE dof100_rust_schema (
  singleton TINYINT UNSIGNED NOT NULL PRIMARY KEY,
  schema_version SMALLINT UNSIGNED NOT NULL,
  rules_generation BIGINT UNSIGNED NOT NULL,
  CHECK (singleton=1),
  CHECK (rules_generation>0)
) ENGINE=InnoDB;

CREATE TABLE dof100_rust_characters (
  character_id BIGINT UNSIGNED NOT NULL PRIMARY KEY,
  owner_id BIGINT UNSIGNED NOT NULL,
  revision BIGINT UNSIGNED NOT NULL,
  snapshot LONGBLOB NOT NULL,
  INDEX dof100_rust_owner (owner_id, character_id),
  CHECK (character_id>0 AND owner_id>0),
  CHECK (OCTET_LENGTH(snapshot) BETWEEN 1 AND 16777216)
) ENGINE=InnoDB;
```

初始化应只允许明确确认的空库；DDL 可能隐式提交，不能假设跨 DDL 原子回滚。实际初始化程序应逐一检查列、索引、类型、存储引擎和版本，完成并核对后才写 schema 单例，部分初始化时拒绝启动并人工审核，不用 INSERT IGNORE 伪装成功。未来 V2 需独立迁移：停写、备份、显式版本转换并复核全量恢复、记录升级结果；未知版本或规则代数不一致立即拒绝。V1 暂无账号认证模型，owner 只限定已验证身份，未来账号表外键必须伴随授权模型设计。

单角色读取使用 owner + id 限定，验证索引字段与 SnapshotCodec 解码出的 owner、id、revision 完全一致。保存先校验并生成新版本快照（checked_add）；事务以参数化语句 `UPDATE ... SET revision=?, snapshot=? WHERE character_id=? AND owner_id=? AND revision=?` 比较更新，影响行数必须恰为一才提交；零行区分不存在和版本冲突时不得泄漏其他账号信息。两角色金币事务按固定 ID 顺序锁定两行，检查全部身份及 revision，计算两个快照，两行更新及提交须在同一事务；任何失败均不提交部分资产。COMMIT 结果不明必须显式返回并重新核查，禁止盲目重试。实际适配器前需确定连接池、错误分类、超时、隔离级别、事务结果不明的应用策略及独立业务文档边界。

## 迁移验收前置

- 原始 C# 数据须由用户明确授权的只读备份提供，先用合成复制件验证导出器，不读当前玩家数据库。
- 映射字符串账号 ID 与角色 ID 必须可审计；角色栏位、序号、原生 JSON、世界状态、独立文档及未知字段不能静默丢失。
- 当前 Rust 仅有合成基础属性、数量模型和任务日志，无法覆盖真实角色状态。没有完整映射与逐字段一致性测试，禁止发布互导或直迁工具。
- 后续 MySQL 集成测试必须在明确允许局部 socket/进程的隔离环境，使用合成数据验证 schema 初始化、读取、CAS、双角色原子事务、故障回滚、重启、提交结果不明及数据恢复。历史云端 MySQL Unix socket EPERM 阻塞未解除，本次不绕过。
