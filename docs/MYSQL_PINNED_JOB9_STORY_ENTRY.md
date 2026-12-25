# 原版3145普通剧情首次付费入场（隔离 schema14）

固定数据库 `dof100_rust_pinned_story_entry_test`、专用用户 `dof100_rust_story_entry_test`（MySQL 用户名≤32字符）、realm14001、name mode10、ContentStage100。单一现有角色事务权威，不迁移schema9–13，不开放旧数据或未知阶段。源 C# GameServer.cs C16、StoryEntry.Pvf.cs dgn3 gate38/2 StartCost1 和实际 oracle 51739917156/job159948199035（158 PASS）证明：错误区域不付费，正常dgn3 difficulty0、3145 active命中maze1首房76121，角色疲劳156→155。没有独立原版whole-row/world revision观测；此实现的一次 world CAS、role revision和entry revision是内部事务约束而不是宣称原版SQL布局。

`NPQ2` 在同一 role live_payload 保持已验证NPQ1原始任务状态和唯一当前XP/技能/资产值（未有任何其它变化），仅追加该首个已付费run标识与来源路径。首房尚未加载。另一个同物理行的 `NER2` entry_payload 是唯一疲劳余额，绑定同一身份、出生日期、同日run与entry revision1，拒绝错配或旧格式跨域。账号 Cera/共享材料不复制到角色疲劳账本。独立可信隔离 host 的当前 gate/selection/scope，不来自客户端认证；无真实登录、选择角色、C16 ACK、战斗、掉落、实际Town切换或partial restart续跑。后续支持前禁止第二次入场或跨日收费；不宣称原版一般重复包行为。

实际 fixture `adapters/mysql/tests/fixture_pinned_job9_story_entry_v14.sql` 仅新空库/专用socket/独立账号。测试 target `pinned_native_job9_story_entry`，忽略测试 `mysql_pinned_job9_story_entry_contract` 和 `mysql_pinned_job9_story_entry_restart`。固定测试证据必须各出现 `running 1 test`、`1 passed`，以及 `MYSQL84_V14_PINNED_JOB9_STORY_ENTRY_CONTRACT_PASS` / `MYSQL84_V14_PINNED_JOB9_STORY_ENTRY_RESTART_PASS`。实际 restart 必须重启同一 disposable MySQL 实例而非重建库。当前提交尚待 CI 真实验证。
