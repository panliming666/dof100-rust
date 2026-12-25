# 其余十四职业原版TP静态分类及数值向量

固定授权 C# `panliming666/dof100` `71493a591de50bbee3a6897eb9521ab3b64082ce` 的 `FreshRoot/all-job-skills.json` blob `88fc139f4d90a08f2ab40cfacc92f8d06305a315` 实际读取；同版 `CharStore.Branch.cs` 1ee7c34 `SkillBranches.Get` 以 Tp 非空判定 UsesTp，`SkillCatalog.cs` 7c0fa249 `Cost` 使用 `min(rank-1,last)`。仅原始静态技能id与真实TP cost向量，和角色实际学没学无关。

本独立表覆盖原job0..8/11..15共14职业3550条（2639非TP、911 TP）。静态数值紧凑表示 `skill_id << 4 | tag`，按ID排序；tag依次映射 `[]/[0]/[1]/[2]/[3]/[4]/[5]/[2,1]/[3,2]/[4,2]/[2,2]`，实际最大技能id511。零价但非空原向量仍TP，保留多项同值向量[2,2]和变化向量，不能简化成非TP或单一常量。未知职业/技能、零rank拒绝。已独立验证job9/10不纳入该表。

测试从实际JSON独立派生各职业行数/TP行数与FNV-1a64（sorted skill id LE u16、向量长度u8、原数值字节；非密码学认证）对照，遍历14职业每个u16技能ID，另验全部29条非普通1/2单价例外、多阶段索引、非法rank与未知分支。纯源数据测试，未执行实际角色、学习、奖励、资格、点数或角色写入；不接网络、登录或存储、不声称客户端联调。
