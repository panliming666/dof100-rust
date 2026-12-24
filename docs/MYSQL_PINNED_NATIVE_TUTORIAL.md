# schema7 固定名称原版角色普通教程 SQL 事务

在已实际通过 MySQL8.4 schema7 原版出生与装备移动的同一受限 NPL1 authority中增加普通教程完成。不是新数据库 schema 或迁移；原生真实账号/客户端/真实部署/XP/C475/任务/奖励/返回网络包均不涉。原生角色出生属性与原始实例不变，教程第一次完成仅实际 live tutorial_finished=true、role revision+1、world revision+1；asset scope/rev、gold/XP、raw任务、wallet/roster/nextID均不变。

实际已证普通路线 domain native_tutorial.rs（之前blob a521a4d...）：可信当前真实host负责loaded图与实际actor defeat observation；NativeTutorialRun严格原始首房、坐标、boss房、known actors、合法完整结算及原 run/scope revision。新增只读 verify_settled_candidate 核对自身 private origin/Phase::Settled/实际pending/current scope/dungeon/boss map，不可制造或替换结算，不生成回执。NPL1纯 plan_tutorial_completion 只从完整验证的当前payload、同identity/role revision/original job route、origin revision0及实际run+sealed pending合法生成唯一未提交after，保留完整历史/原始物品/asset revision，canonical decode复核；实际锁内 revalidate 重新复算整个before/after exact。

SQL start 在真实 realm→owner→role 锁内读取完整已验证row、账户/realm版本，绑定private session、repo lifetime+独立token、角色/版本/可信run，observe_loaded/observe_settlement仅用于可信host事实，不可代填pending/任意bool。commit前核验repo/profile/owner/run/真实candidate，锁内核对 current 完整before bytes、账户/世界版本，重算合法纯候选，UPDATE role_revision/live_payload CAS及world rev CAS各1，锁内读回全部角色/资产/history/名册/钱包/nextID不变后实际COMMIT才返回私有SQL receipt，receipt与session token/实际角色/settled scope一致；无synthetic/Memory成功凭证或未知commit自动重试。已支持教程true的canonical NPL1可读取/继续合法装备移动，不允许任意旧档/import。SQL schema与权限不变，旧 realm7001 的已验证真实出生/移动测试不改。

专项新增同一独立fixture的隔离 synthetic realm7003（world100/next100），独立测试账号1/2/5，原schema7 before-realm-update trigger仍用于真实role UPDATE后失败回滚。

- 在真实fresh schema7 socket、同一env DOF100_MYSQL_TEST_SOCKET_DIR/PASSWORD/MARKER，运行 adapter cargo test --locked --test pinned_native_live_tutorial mysql_pinned_native_tutorial_contract -- --ignored --exact --nocapture。真实CJK/nonBMP普通教程，错误owner/profile/repo/run/rev/map/actor、未settled拒、合法一次完成且同候选不可重播、实际receipt token绑定、教程后真实装备移动（role rev2/asset rev1）、真实trigger rollback、两独立真正连接同角色完整结算只有一次真实提交、后继出生ID、钱包/版本不变。marker MYSQL84_V7_PINNED_NATIVE_TUTORIAL_CONTRACT_PASS。
- 实际关闭重启相同 mysqld数据目录（不得重新初始化fixture），再 cargo test --locked --test pinned_native_live_tutorial mysql_pinned_native_tutorial_restart -- --ignored --exact --nocapture。核验角色教程状态、asset/role rev、包内移动、未成功角色仍原样、原始初始XP/钱包/roster/nextID及owner隔离。marker MYSQL84_V7_PINNED_NATIVE_TUTORIAL_RESTART_PASS。

另有纯core专项以实际Memory出生→真实run候选→Memory真实教程after与NPL1逐字节对照，错run候选及过时重验证拒绝；没有创建实际SQL receipt。待联合CI，以实际运行结果为准。
