# Schema12：阶段与真实角色教程经验的同一权威（隔离测试）

独立固定 MySQL8.4 Unix socket、数据库/用户 `dof100_rust_pinned_stage_test`、
schema12/mode8/现有 pinned-name profile。不是旧数据迁移、真实服务或部署。
旧 schema9–11 继续保留原100CN状态和 NPL3，不向新仓储暴露旧写入接口。

新 realm 的显式 `content_stage` 和 `stage_revision` 是唯一当前阶段来源。
宿主可信配置必须等于实际持久阶段；默认100不能误打开86。实际锁内完整扫描
所有角色和原 NER1/NEA1、账户/钱包/共享文档；每个有效 NPT1 当前 XP 必须
符合原版阶段计算规则。只有独立可信 fixture operator 方法可通过实际旧
stage/world/revisions CAS 单调升级；同阶段无写、降级拒绝。成功后旧配置
句柄不可再用，新配置重开，未知提交不自动重试。角色/资产历史无 stage 副本。

新角色仅闭域职业9 canonical0（原 alias1），真实 raw C5 由共用解析/投影，
实际候选、ID/名称/槽位/钱包和 NPB1+NPT1+NER1 同一锁事务写入。尚未支持
其他职业或高等级实际角色；这不是86/90/95内容齐备声明。新建 realm 先实际
共享文档 bootstrap，旧 NPL3 固定1000 不导入 NPT1。

测试 host 的独立受信任合成 load/death 观察，不是 C37/C39 解析、网络登录、
真实伤害验证、怪物掉落或耐久/其他账号奖励。实际 start、七加载、十六首次
死亡各同一角色 NPT1+XP/ledger/terminal 和 realm world CAS，读取校验后
COMMIT；当前版本同房重复 actor 没有写、经验或候选，旧版本/错 scope 拒绝。
第13次936/Lv1→1014/Lv2/SP30；完整1248，role revision24，C475 只读0。
实际部分 run 可读但重启不恢复受信任会话，不能再次入场/重复领经验。
未知提交结果毒化本地 session；既有历史收据不替代当前角色读取。

实际测试环境变量与既有隔离 fixtures 相同：
`DOF100_MYSQL_TEST_SOCKET_DIR`、`DOF100_MYSQL_TEST_PASSWORD`、
`DOF100_MYSQL_TEST_MARKER`。独立初始化 `tests/fixture_pinned_job9_stage_v12.sql`，
只在新隔离 DB 执行 `--test pinned_native_job9_stage mysql_pinned_job9_stage_contract -- --ignored --exact`，
成功后停止/重新启动同一 mysqld 数据目录，再执行
`--test pinned_native_job9_stage mysql_pinned_job9_stage_restart -- --ignored --exact`。
目标标记 MYSQL84_V12_PINNED_JOB9_STAGE_CONTRACT_PASS /
MYSQL84_V12_PINNED_JOB9_STAGE_RESTART_PASS。专项需真实运行，未测试时不得称完成。
