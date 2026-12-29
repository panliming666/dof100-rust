# C19 已提交前缀与独立 Arad 保存失败

基于已实际全通过的 Aurora `6263619c470bc06b2f5fac3263f1668d11a90237` 独立补证，不包含 N1929 或业务实现改动。

保持原 Source384/16职业352请求、160次 core 与20次 Hero 保存的所有断言原样，新增一个实际职业9的独立户：合法原 C4/C7预热，装扮包已有401590160，Source原C19穿上后，触发器仅拒绝 `AdventureAccounts.aurora_post_failure.AradState` 的 world 变更。core 的独立角色/world保存先成功，ACK19发布处直接读取真实SQL记录；接着原Arad同步抛错，不能倒退先前提交。

源新增强断言：core revision恰+1；最终完整物理状态等于ACK时core状态；原HeroChanged为true；原前缀恰5包，未发1880/1879；捕获实际异常类别；C7/C4重登后重复旧实例请求拒绝且零写。附加 `Network.PostFailure` 不覆盖任何原352用例。完整响应仅在私有夹具中留存。

Native新exact从同一Source初始输入真实C4、同一真实world触发器、发送C19并读到连接关闭，验证五包完整前缀和所有core SQL原样保留、Arad回滚。随后停止旧服务，以相同SQL启动新实例重登C4，严格比较Source重登物理状态并验证旧请求无二次移动/扣取/保存。这个新增故障例明确覆盖持久恢复与重启重登，不声称覆盖同进程在线表清理时序。

默认 Plan：`pwsh -NoProfile -File tools/local-parity/aurora-post-failure.ps1`。显式 `-Execute -MysqlBin <本机8.4bin> -AdminDefaultsFile <本机显式defaults>` 才执行。固定c1、共享FreshRoot锁、独立 `target-aurora-post-failure`、唯一双库/用户及UUID清理边界沿原runner。先执行旧Native352，再执行新增failure exact；只在 schema 已被本轮第一个exact初始化时 `open`，其他init错误仍失败，每次导入显式清空并重建该隔离库全部authority。

新增目标：`--test aurora_post_failure actual_csharp_aurora_post_hero_failure_keeps_core_prefix -- --ignored --exact --nocapture --test-threads=1`，沿 `CSHARP_AURORA_SOURCE_JSON` / `RUST_AURORA_DATABASE` / `RUST_AURORA_SQL_USER` / `RUST_AUTH_TEST_PASSWORD`。

截至初次提交尚待Source/SQL/TCP实际运行；只记录编译与静态校验，不作为故障已验证结论。
