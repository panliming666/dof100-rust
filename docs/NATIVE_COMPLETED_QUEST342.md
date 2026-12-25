# 原版完成任务 N342 未压缩表候选

原 C# `QuestCatalog.cs` 74291da6512baf9be7bfac9447f6a397a1b5280f L63–85、240–245：先由原服务端获得 EffectiveCompleted（包括旧场景与露西尔闭合），再构建 30004 字节表：前四字节 LE 30000，索引 4+任务ID 对应完成旗标，原忽略 0 和 >=30000。不是从等级、前置或接受表推导任务完成。

`CharStore.FactionChoices.cs` f98ce0b0b25be8ebd32361849ecabe6e015db804 L64–66：3868/3869 实际合法持久选择 answer+1，原普通旗标及 legacy 无答案为1；闭域候选要求明确观察到 legacy 或合法答案，未知/损坏不冒充 legacy。复用原 Rust 既有 faction branch 校验。不能因为某个派系题有选择就将分支记完成。

仅覆盖已核普通3145、4873、3867、3870–3874及题3868/3869。观测为**完整有效完成表**，同 realm/owner/role/revision/selection-generation；这只是只读上下文，不是认证或租约。该限制不表示一名实际85级角色会只有这些任务；独立旗标测试不是构造或运行高等级角色。任何未覆盖的表内 ID 或丢失/矛盾同一快照证据都拒绝整表，避免错误零值；重复证据拒绝而不是推测损坏数据。有效表外的索引按原规则不写。

本函数只生成原始表（非真实 N342 body）。原 `Wire.cs` 6e610a271266187d03a488b20fa6a59389164621 L241–248 ZLibStream 压缩，`GameServer.Transport.cs` 6f76fca1d7ee395a4604908c4a4fda8e9404f19e L59–63 原完成342紧接active561、compressed=true sequence=0。此次不加压缩依赖或改锁文件，不实现网络帧/发送、角色写入、权限、实际任务发奖或完整隐藏任务计算。

测试 `cargo test -p dof100-server --test native_completed_quest342 --locked`：固定30004B头与各旗标位置、source-known faction全部合法答案和真正 legacy、表外忽略、未知表内拒绝、缺失/冲突/过期证据。
