# 原SkillCommands字节数组读取边界

基于非正null已验证候选fc68a5f9，最新dev已核为615ef4ea。固定C# c1，首先只读取原
CharStore.SkillCommands，不运行MySQL，不以纯读取结果代替后续C4/C331整段验收。

显式传入已通过Source14的私有夹具与精确SHA256，从其原C4选中角色取得上下文，
仅替换skill_commands这一元数据字段。实际已学正技能、等级、职业和所有资格原样保留。
26个固定输入检查base64空白、非零padding bits、缺少/额外padding和非法字母；
成功/异常及原解码结果由原方法输出，不预先假设.NET接受范围。
输出仅包含静态输入、类型结果和输入文件hash，不输出角色/账号/登录材料。

默认skill-command-bytes-source.ps1只输出Plan。显式Execute使用.NET10和源项目随附公开
离线包；复用库存runner叶helpers及FreshRoot锁、隔离Artifacts/private日志，不读取私人
NuGet配置，不接触MySQL用户或库。后续生产候选须另外补真实保存、幂等与响应证据。

实际源26/accepted9通过，metadata SHA256
`06a4d10813435ee0776b636bdce94f9ec3eacbe26d0b3ba5a7a7148f03342091`。
只有四ASCII空白需补兼容；非零padding bits、VT/FF、NBSP、Unicode separator、
缺少/多余padding、URL alphabet均继续严格拒绝。纯Rust exact
actual_csharp_command_byte_array_reader_boundaries已26/9逐输入/解码字节通过。

生产当前仅共用decode_command_bytes，四ASCII空白过滤后仍用原STANDARD严格解码。
读取不回写，saved_commands继续按解码字节比较，保持当前正技能映射相同即零写。
另独立csharp-skill-command-whitespace-oracle提供14个真实C4/C331源输入：负旧键清空、
当前映射只改base64字面且不变、内部混合空白、空白-only、拒绝重试、Dungeon、C7及ACK故障。
预期7次提交/2拒绝/1发送失败，原null14和signed20保持原范围和断言。
