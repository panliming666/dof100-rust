# 原版固定技能显示等级纯转换

原 `FixedSkillLevels.cs` 115a7fbc 与 `FixedSkillLevels.Pvf.cs` 95936480：16×6表固定第一觉醒技能ID，阶段1..3有效，0表示本职业分支无固定一觉技能；job9/10 raw branch1→0 来自 `CharStore.Branch.cs` 1ee7c34b NormalizeCareer。合法分支来源 `CharacterStats.Pvf.cs` d7c77aef 与 CharacterStats.cs 35076e88。原算法不是存储技能rank修改：learned<=0显示0，基本攻击174显示角色自然level（无合同加成），实际固定一觉已学技能且level>=50时为 1+(level+(activeContract?5:0)−50)/5，其他技能/较低等级保持原rank。原DisplaySkills仅替换已存在的对应row，保持slot。Rust函数只接受已提供的观察行，不生成任何缺失技能；unknown合同只有影响该显示公式时拒绝。非法自然等级拒绝（原C# Rank会clamp，闭合Rust输入不替存档修复），未支持career或超普通面板字段范围拒绝。这个观察不证明当前角色权限、学习状态或真实觉醒，也不输出N19消息或操作客户端。

测试 `cargo test -p dof100-domain --test native_fixed_skill_display --locked`：16职业完整固定ID、所有raw growth合法/拒绝、显示公式跨50/54/55/99/100及合同、未学0和普通技能保持、原slot不变。无实际学习/授予/角色/DB/网络或真实登录。
