# C28/C331 原始状态 CAS 的独立源见证

参考固定 `c1a8d2be81b08db83ca07f8595bc9188253f1f09`。默认运行
`./tools/local-parity/skill-edit-cas-source.ps1` 只输出计划；显式 `-Execute`
才使用已准备的 Windows .NET10、隔离 MySQL33360 与公开离线包。
`-MysqlBin` 和 `-AdminDefaultsFile` 与既有 host runner 相同。
复用 `inventory.ps1` 的叶函数、host/FreshRoot 锁、私有日志与成功创建资源清理。
本脚本只创建一个随机后缀 source schema，不执行 Rust 或 Socket 专项。

每项都通过原 CreateAccount/CreateCharacter/C4 建立在线角色；保存的技能来自
原 GetSkills，不改技能等级、职业、资格或入口。随后使用原 StageRoster/SaveFile
仅更新角色 Name，明确断言其他所有字段及 StateJson 原文相等。
这是存储元数据与现有 Selected 缓存分离的证据，不宣称客户端改名操作保持 StateJson。

分别实际调用 C28 与 C331，覆盖变化、相同内容、空操作、SQL拒绝、真实原 SetGold
造成的 StateJson 冲突，以及已保存后 ACK 发送失败，共12项。记录完整物理快照、
旧 Selected、采用结果、N19、ACK 和世界 revision。原 socket 的日刷新与完成券前置
均按顺序调用。预期5次提交、4次拒绝及2次发送失败，若真实源与此不符，保留失败。

Source 精确标记：

`CSHARP_SKILL_EDIT_CAS_PASS cases=12 writes=5 rejected=4 send-failures=2 original-c4=true name-only=true raw-conflict=true`

当前是待执行源候选；生产 Rust 尚未放宽 C28/C331 的完整角色头比较。
通过实际源后再独立提交生产修复及 Rust SQL/真实 Socket 验收。
不包含相邻的全 roster 缓存采用问题，也不依赖 signed-key 旧档候选。
