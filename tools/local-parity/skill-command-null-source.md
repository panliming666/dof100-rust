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
当前为源候选，业务通过以实际执行结果记录。
