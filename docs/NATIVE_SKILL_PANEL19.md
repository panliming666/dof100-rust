# 原版普通技能面板 N19 准备体

不是 C19 背包操作、C29 技能训练、C331 自定义指令提交，也不改变角色、SP/TP 或任何存档。只接受可信 host 已观察当前角色、完整实际 `DisplaySkills`（按 slot 严格升序，含真实固定技能）、当前 SP/TP、已明确观察无自定义指令的独立普通投影，不按出生表/部分训练数据补齐，不发布任何帧。

C# oracle commit4fe29ced：
- `Packets.cs` blob95d9ca89daff35a5d07bf647985a7ee5d35be17d L10988–11061：protobuf canonical uint32 varint；外层 U32 LE payload 长度，field1=19、field2 length-delimited 样式 **重复两次完全相同**（原 native 两个 style 指针）；样式 field1=SP、field2=TP、repeated field3 每行 slot/id/rank，原版可选 repeated field4 指令。首期只支持已明确观察无指令，未知或非空不偷偷丢弃。
- `GameServer.SkillCommands.cs` blobdbc0ef949ad6a54656c6f6cd60f743feea4f4162 的 SkillPacketFor 从当前角色 AvailableSp / SkillList / AvailableTp / SkillCommands 构建；`GameServer.cs` L444–457 SkillList 按实际 DisplaySkills 的 slot 排序。默认未选角色模板及命令赋值不在范围。
- 实际合成 MySQL [51716557836](https://github.com/panliming666/dof100/actions/runs/51716557836) job159872911173 两份 Entry trace gzip CRC/ISIZE 验证后提取 index101 N19：job9 394B SHA256 07bea9bf59fcbbbf68213d474517d30635fba3da1a76dba0d968e64efcc78002，22行；job10 196B SHA256 c9cf70a792d3b4d1b324f75e8afbda6ba90e3131da7345b3c886cbb0e1cb6f20，10行。双样式完全一致、SP/TP=0、rank1、槽与ID唯一、无 field4；Rust 逐字节比较两个原始日志体。额外纯合成 varint 边界并非真实高等级角色验证。
- Rust 当前 closed native skill179 领域数据已用 slot U8（255不允许）/ID U16/rank U8；首期 N19 严格此范围、非空完整列表、ID/slot唯一、SP/TP 不超过 C# 非负 int 范围。高等级特殊槽/展示行、真实自定义指令、完整技能状态权威与真实客户端仍待验证。
