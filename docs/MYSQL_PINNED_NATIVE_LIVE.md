# 独立 MySQL 8.4 固定名称角色 NPL1 当前态 schema7

fresh独立固定DB/账号 dof100_rust_pinned_live_test、realm7001、schema marker7、name_mode=3、固定已核 NNC1 profile ID+SHA、随机marker/规则代次。另隔离 malformed profile realm7002无角色，用于拒绝。**不共享 schema5/6库/realm/名册/角色或迁移旧状态。** 仅本次授权独立合成 MySQL8.4 Unix socket，严格same password/marker、actual user/database、skip_networking1/local_infile0、规范绝对socket目录/权限、InnoDB四表，禁止远端DB/动态SQL/自动初始化/真实用户/C5/客户端部署。runtime只支持普通出生与六件原始装备的空位移动；教程 true / 其他可变模式即使是valid NPL1也在此独立SQL authority拒绝，未来真实教程事务另审。

三张主表：realm的world rev/nextID/config/mode/profile；account唯一已有合成钱包事实（known0≠NULL、i32金额、独立wallet rev）与roster rev；role唯一pinned raw GB18030/ordinal key、ID/owner/slot（unique全realm名字、ID、owner槽）及 **immutable NPB1 birth_payload + live NPL1 live_payload** 同一行、当前role rev。每读独立decode两完整payload及外部身份，要求内嵌历史完全一致、当前真实模式支持。权限禁止UPDATE出生/身份/钱包，只允许 role revision+live_payload、account rosterrev、realm worldrev+nextID。

出生沿用实际schema6证明的事务边界：realm→existing owner锁→完整真实roster→sealed candidate revalidate→准备NPB1/NPL1两payload→角色INSERT/account roster CAS/realm world+next CAS每步affected1→锁内核对全部角色/wallet/名册→COMMIT后实际receipt。移动：先真实锁内读取current NPL1并形成uncommitted proposal，保存完整before bytes、现scope/角色&资产rev、观察account/realm版本。commit重新锁realm→existing owner→完整roster→目标role FOR UPDATE，验证账户/realm完整观察与当前version/bytes、纯NPL1 candidate重新求after；UPDATE仅role_revision/live_payload CAS当前revision+before bytes affected1；realm worldrev CAS+1且nextID不变 affected1；锁内readback实际after bytes/identity/birth/position/versions/wallet/roster/nextID，COMMIT后返回实际SQL receipt，未知结果不重试，失败rollback。Move不修改birth_payload、钱包、account rosterrev、名册或nextID。

真实测试运行：root在独立fresh MySQL8.4 socket安装 adapters/mysql/tests/fixture_pinned_native_live_v7.sql，替换随机 __MARKER_HEX__/__PASSWORD_HEX__，环境 DOF100_MYSQL_TEST_SOCKET_DIR / DOF100_MYSQL_TEST_MARKER / DOF100_MYSQL_TEST_PASSWORD。测试账号无DDL、真实账号写权限。

- cargo test --locked --test pinned_native_live mysql_pinned_native_live_contract -- --ignored --exact --nocapture：真实CJK/nonBMP/第三账号出生，移入空背包→穿回初始但role/asset rev2，错误owner/profile/stale位置/asset版本/occupied拒；owner5 fixture的BEFORE UPDATE realm trigger在role UPDATE之后拒，实际角色/版本双rollback、钱包/名册/ID不变；独立双连接同版本不同合法移动仅一真commit，之后合法出生ID顺序，marker MYSQL84_V7_PINNED_NATIVE_LIVE_CONTRACT_PASS。
- 实际停止/重启同一 mysqld数据目录，不重复fixture；cargo test --locked --test pinned_native_live mysql_pinned_native_live_restart -- --ignored --exact --nocapture：真实读取旧历史+活跃位置及role/asset版本、rollback角色仍revision0、钱包/名册/编号、owner隔离，marker MYSQL84_V7_PINNED_NATIVE_LIVE_RESTART_PASS。

此分支源码和真实DB测试待实际CI验证，不冒称持久化已经测试或能进入客户端。旧schema/codec、真实用户与教程无修改。
