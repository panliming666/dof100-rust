# 原版魔力提取器闭合前置验证（纯规则）

真实 C# 原版 run51758977824/job160009448026，17项实测通过，`tests/NativeExtractorPositionMySqlRegression/Program.cs`fd7d2d636426fba3899f236c26d5e154b8792552。合成隔离原档 Lv63、已存在副职业1/rank1/exp0、白肩400180181 主包9，真实原道具2600482在快捷格3；真实C36进入40/1，NPC11原C26 `0003000b000000010900`，实际ACK `0101090000030001E9009B0C000001000000`；product3227×1（实际落233），装备消耗、工具不耗、gold/耐久无变化、原副职业经验随机0–1。合法工具格锁、旧错误格10均原错误码20且实际durable world/角色/各document不变。真实source修复 `CharStore.Disassembly.cs`f3eaa475...加入原 AllowedBagPosition.

`CharStore.Bag.cs`b4ca7e52... 原工具分类65..120，下3..8快捷格或65..96+开格stage0..3×8；原装备9..64，本闭合只支持实际来源装备格9。 `ExpertJobs.cs`fffdba6d...与`ExpertJobs.Pvf.cs`cb32c271... 原 CanExtract: tool2600482 job1、minLevel1、rank1；该exact rarity0工具原product3227、rate0.011、raw经验0–1。原恢复数值公式自称local estimate，实际该白肩结果1仅这个已证模板，不推广其它装备/工具、不猜新配方。不用固定材料/音视频资产。

独立纯preflight需要可信同realm/owner/role/rev、100版、已证原配置、完整物理背包及锁/职业/独立实例、实际当前Town40/1+确认C36、exact NPC11/list0/tool reference/count1/slot9。保留真实合法工具而不是消耗它；无工具写入或费用/耐久/金币、无余额/发奖或写档，product描述并非已放入背包；不自建职业或角色，实际Lv63合成原档不证明Rust已有合法高阶角色。其它工具/装备、非法包位、锁、错误数量/未知字段/不完整、foreign/stale全部拒。真实身份/当前唯一角色lease、实际资产容量、原角色移除/职业经验与活动副作用、同一事务/真实ACK须后续独立已授权实际实现。

`cargo test -p dof100-domain --test native_magic_extractor`。
