# 技能编辑仅采用所选名册行的原始源见证

基于独立CAS生产候选5bbfae83，新增源项目与默认Plan runner，不改变冻结CAS候选。
固定c1源码，原CreateAccount/CreateCharacter创建当前角色及同户另一个角色；原C4建立
真实CurrentPlayer和两行Roster。原StageRoster/SaveFile仅改变未选角色Name，明确断言
选中角色、另一角色其他字段、技能及所有业务资格保持原值。

真实C28/C331各六类：保存变化、同内容、空操作、SQL拒绝、原SetGold制造raw冲突、
已保存后ACK故障；保留12/5writes/4reject/2sendfault。额外导出RosterBefore/Roster，
原源断言仅选中ID可替换，未选角色缓存维持旧行；物理快照中未选角色保留新Name。
这是Name-only存储元数据与在线旧缓存证据，不宣称客户端改名命令仅写Name。

新Source-only runner `skill-edit-roster-source.ps1` 默认仅Plan，显式Execute使用同一隔离
环境和公开离线包；获取host/FreshRoot互斥锁后才创建本轮独立source schema。
原始日志和快照仅保留私有目录，公开只输出固定结果标记。

预期标记：

`CSHARP_SKILL_EDIT_ROSTER_PASS cases=12 writes=5 rejected=4 send-failures=2 original-c4=true cached-peer=true raw-conflict=true`

此提交仅为待实际执行源候选，尚未修复Rust整份Roster采用行为。
