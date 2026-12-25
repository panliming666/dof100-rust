# 原版初始技能完整静态三元源目录

固定 C# `panliming666/dof100` commit `621399e087213251121df1183d2446e8efef1b08` 实际读取 `FreshRoot/initial-job-skills.json` blob `ed772037e0d71df76f68483c576096b0c4b3df98`。同版原 `CharStore.Branch.cs` 的 InitialGrants/BasicGrants 源使用三元记录；此薄片只返回原组键及有序三元数值，不计算有效技能、等级后解锁、取消或授予，不关联角色。

完整16职业80原组636条，其中560条第三值1（含唯一raw rank0），76条第三值5/10/15；原 job11 branch5的 `[1,0,1]` 仍照录。job5/6 branch5为真实空组，区别于未知组；job4 branch5有10条源数据但另一原职业成长表无对应分支，此处只照录原来源，不认定角色有效。原顺序保持。现有已验证Lv1计算和局部free skill metadata不作改动。

三项纯回归，16×全部u8 branch key、独立逐职业原JSON FNV-1a64（有序组/长度/三元LE值，非安全认证）、真实晚期值/零rank及空/缺失/原孤立组。当前100CN源目录，与历史86/90/95开放、真实技能学习、角色授权、状态、点数/奖励无关；无登录、网络、数据库或客户端功能。
