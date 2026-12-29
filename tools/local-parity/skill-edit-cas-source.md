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

源候选 `4f27bf00` 已在准备环境实际执行，Source12全部通过，runner退出0且自建资源清理完成。
随后生产候选将 C28/C331 对齐已证 C778 的 ID/Account/精确StateJson保存比较；
固定材料authority、raw状态冲突、所有原命令资格仍保留。
不包含相邻的全 roster 缓存采用问题，也不依赖 signed-key 旧档候选。

后续 Rust 目标 `skill_edit_cas` 已提供两个 ignored exact：

- `actual_csharp_skill_edit_metadata_cas_sql_and_ack_failure`：逐项比较Source12的完整物理状态、
  Selected、N19、ACK和发送失败前保存结果。
- `actual_native_skill_edit_metadata_cas_tcp`：真实认证/C4后以独立合法保存仅变Name，
  raw冲突另加原Gold字段1；重放10个可发送案例，逐帧ACK、N19、保存次数、名称回写、
  原始状态冲突和其他字段守恒。C637是命令完成屏障，不用空闲计时。

输入 `CSHARP_SKILL_EDIT_CAS_JSON`，数据库环境分别为
`RUST_SKILL_EDIT_CAS_DATABASE`/`RUST_SKILL_EDIT_CAS_TCP_DATABASE`，隔离前缀分别为
`dnf100_skill_edit_cas_rust_`/`dnf100_skill_edit_cas_tcp_`，用户 `cn100_audit`，
口令通过 `RUST_AUTH_TEST_PASSWORD` 传入。Source-only runner仍只运行源，不创建这两个库。

两个测试已由Rust1.88离线严格Clippy检查。完整 `skill-edit-cas.ps1` 默认Plan，显式Execute
运行Source12和两个Rust exact、使用独立三个随机schema，仍保留全部既有安全清理约定。
原始源见证和业务回归结果分别记录，不将编译通过记为业务通过。

2026-12-29 本地实际结果：生产候选 `72bd2ddc` 格式/严格Clippy通过；使用上述已通过
Source12的私有夹具（SHA256 `bb85df9cf2612b6319ff9a162a9d695855267fcf820d4c4cc764790c3faadf6d`），
完整runner通过两个原exact：SQL12/5次提交/4次拒绝/2次ACK故障，TCP10/3次提交/4次拒绝。
runner退出0，资源按成功创建清单清理完成。未声称整个技能操作卡或整个C4完成。

显式复用旧源时同时指定 `-SourceFixture <private-path> -SourceFixtureSha256 <64-hex>`；
runner验证完整文件SHA256、大小、源pin和12/5/4/2合同，SQL/TCP的断言照常执行。
此模式跳过FreshRoot重复构建，默认模式仍执行原完整Source。夹具不进入公开产物。
