# C331 非正旧指令键的空值

基于实际远端dev615ef4ea（包含signed-key旧档修复），固定C# c1a8d2be。
只研究skill_commands中非正int32键对应null，不改等级、技能、职业、权益或CurrentPlayer。
原CreateAccount/CreateCharacter后通过原CommitCharacterState附加此旧元数据字段，再执行
原C4，使用原角色已具备的正技能提交C331。地下城经原C120/C37，未选经原C7。

c1反序列化Dictionary<int,byte[]>可保留null引用；N19只访问实际显示的技能ID。
非正旧键不匹配这些正技能，因此正常进入和后续整表替换可达。已知正技能的null会在
BuildSkillInfo的foreach触发异常，继续保留Rust对正键null的严格guard，不扩大此范围。

源14项：负键清空/替换/重复、int32最小值、零、负null与当前正技能并存、
SQL拒绝后原请求重试、真实地下城、原C7后拒绝，以及保存成功后的ACK故障。
预期8次提交、2次拒绝、1次发送失败，保留所有原Source状态/N19/保存顺序断言。

source-only runner默认Plan，显式Execute复用同一隔离环境、公开离线包、host/FreshRoot锁，
仅清理本次成功创建的资源。原signed-key20门禁和断言完全保留，此增量不替换它们。

预期：CSHARP_SKILL_COMMAND_NULL_PASS cases=14 writes=8 rejected=2 send-failures=1 original-c4=true nonpositive-null=true。
Source103f9dc9已实际执行通过14/8/2/1，资源清理完成。生产候选的saved_commands按原
Dictionary<int,byte[]>接收null引用：已提交的changed项从不为空数组，所以null旧值按
空数组保留键即可严格保持“previous与changed不相等”的原比较，不制造额外no-op。
N19读取只忽略非正键null；正键null仍报InvalidRecord，非法base64仍完整解析后报错。

Rust14 SQL与13 TCP（8个owner，6次退出重选）保持完整物理、Selected、N19、ACK、
重复、回滚、守恒和保存后ACK故障合同；原signed-key20及其全部断言保留。
三个getter单元测试含原两个和新非正null/正null拒绝对照。
完整skill-command-null.ps1默认Plan；显式Execute可用已通过私有SourceFixture及SHA256
跳过重复源编译，仍验证源pin、14/8/2/1合同并执行原Rust全部验收。

2026-12-29 本地真实通过：生产候选21f7a653格式/严格Clippy、getter3（含原signed2）、
SQL14/8次提交/2次拒绝/1次ACK故障、TCP8owner/13请求/6次退出重选全部通过，
runner退出0且资源清理成功。源夹具SHA256
`c07423c60e722c4571cec8ddc831e193a58d0ff42692871bb09fa39d93d1243f`。
未修改game/lib，也未混入独立CAS/Roster候选；没有扩称整个技能卡或正键null已支持。
