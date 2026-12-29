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

Source12及后续直接选角见证已经实际通过。直接C4先用旧Roster定位，再经原
EnsureStarterEquipment(account,id)读取当前物理角色，所以N2中的名称为物理新Name；
此后续显示边界独立保留，不用旧缓存的名称推测最终显示。

生产候选仅调整SkillEditResult.publish和game的C28|331分支：保存成功只更新当前ID的
Roster与RequestedRoster authority，保留其他角色原缓存；最新owner_snapshot仍采用保存结果。
不更改命令资格、owner/raw/隐藏材料fence、物理未选角色或C1421/C778路径。

Rust目标skill_edit_roster的两个exact：

- actual_csharp_skill_edit_cached_roster_sql_and_ack_failure：Source12完整物理、Roster逐行、
  Selected、N19、ACK及发送故障；未选peer保持原StateJson原文及所有header。
- actual_native_skill_edit_cached_roster_tcp：Auth/C4后只更新未选peer合法Name，10次技能命令
  完整ACK/N19、保存和守恒；随后直接C4核对真实源的名称字段和物理新Name边界。

后续C4只验本项明确名称字段与正常ACK，不将此窄断言称为整段C4全部包对齐，
也不声称TCP能够直接读取隐藏的Roster缓存。隐藏缓存由实际Source与SQL publisher强比。

完整runner skill-edit-roster.ps1默认Plan，可明确指定私有SourceFixture及精确SHA256复用
已通过源12；否则保留Source实际执行。资源隔离及清理范围与CAS runner一致。

2026-12-29 实际通过：Source12/5次提交/4次拒绝/2次ACK故障，含10次随后直接C4的新Name
显示边界；生产候选421e50d0格式与严格Clippy通过，SQL exact12/5/4/2及TCP exact10/3/4
均通过。runner退出0、清理成功。源夹具SHA256：
`ded621d4ff3ec499aa3b0a7d63eb7dc7356f05d868234977ef2bd680ff107aad`。

整合依赖CAS的生产变更5bbfae83（最终完整CAS分支另有72bd/01f运行记录）。本分支5bb之后
为独立Roster增量；最终game差异严格只有C28|331一处九行，不包含C1421或其他producer变更。
