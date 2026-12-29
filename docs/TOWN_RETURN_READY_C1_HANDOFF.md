# c1 返回城镇就绪与 N1929

固定 Source `c1a8d2be81b08db83ca07f8595bc9188253f1f09`，候选基线 `45b5aa035995c66621aaa0a594bb7f0041554c95`。覆盖 PRD 返回城镇/首次与重复进城就绪的窄子行为；不实现 C1787 神器装扮升级或新增其资格。

## 原业务与生产边界

`GameServer.cs:846..890 CompleteInitialTownAppearanceAsync` 区分首次登录与副本返回两条路径。首次登录路径已经独立交付，本提交保持其方法及调用顺序。返回路径允许 pending+Town+Selected 的 C143/C1715，或 NeedTownAvatarResend 且 C35长度7/C623长度13；源不额外要求 CurrentPlayer。开始时消耗 TownLoginReadySince，成功发送完整序列后才清两个返回标志。

c1 将返回序列改为：

1. `SendPetsAsync`：N105、宠物 N13、穿戴 N13、武器 N14（含空武器）；
2. N2 场景与 N2 详细角色；
3. 装扮 N13；
4. N1929，来自 Selected.AccountId 的 `AdventureData(...).UniqueGauge`，原始 signed int32 小端；
5. 全38目标的 N1361；非零技能先清再重放。

读取 N1929 时没有升级操作中的0..4夹取。初始登录路径没有 N1929，客户端 C1929 请求本身仍静默。无账号记录或旧记录缺字段读取0；不创建账号数据或写 SQL。整数输入越界、错误 JSON 类型不假装是合法 typed Source 档案。

`town_return_ready` 提供原条件 begin、只读 gauge 和 lazy publish；gauge getter 仅在装扮 N13 完成后调用，switch getter 在 N1929 完成后调用。发布失败保持已发前缀；返回标志尚未清，登录 marker 已清。game 返回路径改为调用同一 publisher，保留 Selected，不用 fresh SQL physical 行覆盖原会话逻辑视图。角色外观、变身及休息 profile 复用已有 first-ready actor getter。

普通 D3 的 C1715 先进入卡牌共同外壳。为避免其旧68 appearance 提前吞掉 pending，新公开 `execute_without_appearance` 仅供生产 C1715 使用，在原 core/rest/mail205/Adventure 全部完成后交 game 同一 c1 hook。既有 `execute/execute_observed` 的68组件行为及旧exact保持原样，不复制卡牌外壳或持久权威。其余卡牌操作不改变。

同屏其他玩家的完整返回重放仍沿既有 presence 系统，新增专项只声明私有 Seria 单人场景；不将本项称为多人广播整卡通过。

## 专项

新 Source 工程用真实 C4→C120→C37→C42 建立返回资格。武器先通过真实 C19 移入包中，随后房间没有穿戴耐久随机目标；没有替换 Random、按输出生成输入或跳过业务资格。Arad 只通过合法预热 C4/C7 成为确定的已有输入。legacy gauge 是原 typed AdventureAccount 经 SaveFile 保存的合成存档输入，用来核对原读取与显示，未用于构造升级资格。

33例涵盖 signed int32边界/0/4/37、143/1715/35/623、错误长度/阶段/未选/未pending、C1929静默、一次后重复、首次登录、已选skill38清/重放、另一 session.Account 仍读取 Selected owner、10个真实 WriteAsync 失败点。每例 Source SQL整份账号、角色、world revision/globals、文档前后字符串相等；Native逐包完整正文及原marker/flags/异常边界对照。Actor/loadout 是实际源输入元数据，响应不作输入。

额外 Native TCP2：从对应 warm 输入真实登录与 C4→C120→C37→C42→C1715；资格及 core ACK 保留，准备链后的完整物理状态与 Source 物理状态比较。首返 core+ready 所有有序响应严格比较、N1929恰一次、重复无1929、客户端1929静默及零SQL写。C4和准备链不宣称逐包覆盖全部无关窗口；本项强比目标为实际返回ready及物理输入/输出。

跨语言 SQL 对照只解析外层 snapshot/globals/payload JSON 的编码，保留其全部字段和值；角色 StateJson 仍作为字符串逐字相等，不解析放行真实 raw-CAS 差异。实际首轮TCP已证明字符行外层 `\u0022` 与 `\"` 编码不同，但完整头字段和原 StateJson 字符串完全相同。Native 自身 ready 前后所有 SQL 原始字符串仍严格相等，保证零写；不改变任何网络字节或Source断言。

普通纯测试2：owner隔离/原signed值/读取零变化，以及全部10个发布点的lazy调用、marker、无后续getter执行。

## 默认 Plan 和执行

```powershell
pwsh -NoProfile -File tools/local-parity/town-return-ready.ps1
pwsh -NoProfile -File tools/local-parity/town-return-ready.ps1 -Execute `
  -MysqlBin D:/dnf/rust-parity-audit/local-env/mysql/mysql-8.4.13.1-winx64/bin `
  -AdminDefaultsFile <本机显式管理员defaults>
```

独立 target `local-env/target-avatar-gauge`；仅本轮 UUID核对的33360实例、`dnf100_returnready_{source,rust}_<23位后缀>` 与唯一 `cn100_returnready_<12hex>`，Source共享锁、离线4包的global MSBuild配置及私有ACL日志均复用已审查 runner。

exact目标：

```text
--test town_return_ready actual_csharp_c1_return_ready_order_gauge_and_publication -- --ignored --exact --nocapture
--test town_return_ready tcp::actual_native_c1_return_ready_tcp -- --ignored --exact --nocapture --test-threads=1
```

环境 `CSHARP_TOWN_RETURN_READY_JSON`、`RUST_COMMIT`、`RUST_TOWN_RETURN_READY_DATABASE`、`RUST_TOWN_RETURN_READY_SQL_USER`、`RUST_AUTH_TEST_PASSWORD`。旧first-login harness只是编译复用严格wire/sequence/checksum/SQL助手，其旧ignored测试不会被这两个exact意外执行。

截至初次提交只完成编译、严格检查和两个纯测试；Source33与TCP2仍待实际执行。后续结果需按具体head追加，候选不视作已合dev或全功能通过。
