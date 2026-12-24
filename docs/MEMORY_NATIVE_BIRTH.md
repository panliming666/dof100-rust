# 原版新角色真实合成 Memory 事务

独立于旧 CharacterRepository、V1–5 与一般资产写入，MemoryNativeBirthRepository 只接受显式配置的封闭 ASCII 合成 realm 和已经存在的账户；不支持导入真实角色或真实账号、身份认证、网络、C5、File/MySQL、数据库 schema。当前可执行的是真实进程内原子创建，不是完整游戏客户端建角。

原版 C# `57de1c829bbfd0afaaf9f5be7b69d5b619ecd869` CharStore.cs `a18d884c9a224753b3c6bc0590763603508033bf` CreateCharacter / StageAccountCera：同一世界锁内验证槽、名字、编号，继承已有账户点券，创建产生的账户余额增量为0。这里把已知的合成账户 Cera 作为唯一账户记录（非负i32 + Rust独立钱包版本），缺失不是0；创建只观察真实钱包金额/版本/owner/realm，不增加、不扣除，也不复制可变 Cera 到角色中。非真实账号凭据。

单一 RwLock 持有完整 realm、账户及角色；observe_account 返回当前owner scope名册/版本与钱包观察，plan_birth 是纯候选且不占名。commit_birth 写锁下重建现有完整 roster、重验原 sealed candidate 的request/identity/版本/ID/slot/index/职业/档案/装备实例，以及实际锁内账户钱包。先在 staged state 一次构建角色、名册投影、高水位、world+account版本，验证结果，最后一次替换完整状态；不燃烧失败编号，不返回未成功receipt。角色revision0、既有6个local instance保持原计划id、唯一新角色live raw quests空（birth profile中原始空字段仅历史计划事实，不作为后续权威），无旧档补齐。回执中钱包金额/版本为同一锁内只读已验证观察，钱包仍归账户。已知0与unknown明确区分。没有 public committed record 构造器或替换旧角色接口。

专项九项含真实两次创建分别0/正余额/i32最大、全77+2职业实际Memory提交、未知钱包、错误账户/realm/余额/版本 proof、重复名称/陈旧候选、两线程实际并发同名竞态、owner scope load/真实roster、非法genesis/满表/编号耗尽、同版错误分配和过时账户版本。所有拒绝均保持真实state不变，成功才获得回执；后续File/MySQL持久化及真正C5另需实现与证明。真实联合CI尚待验证。
