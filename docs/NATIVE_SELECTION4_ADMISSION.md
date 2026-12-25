# 原版普通 C4 等待确认（只读初步准入）

固定 C# GameServer.cs fff019e613877f2e8685aba2bfe3f4895bd3b800 L3073–3239 原版 C4 至少2字节原 N2 display index，owner 验证；同文件 RegisterOnline L63–77 强制 owner+独占；GameServer.Mailbox.cs 7715ab19 L17–27 在任何选角写入/成功回复前必须读取真实共享 mail/event/dungeon 文档。C4 之后原生 SelectBurst L744–787 与 TownBurst 依赖真实账号/角色活动、通知、日疲劳、邮箱、副本、任务等状态。当前尚无完整共享文档/在线角色唯一注册/完整发布链，不能用合成空文档或缺失状态冒充成功。

已完成的闭合 synthetic Memory 只读边界：既有独立可信 CharacterList 选择须属于同一 repo 与 owner、当前完整账号观察（realm/profile/world/roster/wallet）及可信普通 channel22。实际完整 N2 名单及所有角色当前 full records 在单锁取得；C4 原包索引只解释 display index，尾部不作授权。重新在同一锁内核对实际 account/full live roster/all role records 后才返回私有 pending admission 证明（并绑定同 list token）。无选角/在线/Town/角色持久写入或 C4 ACK，不生成任何初始通知；后续必须实现并真正通过共享权威、在线 gate、实际状态 reconciliation 和完整初始批次后才可能推广。该 read-only 结果绝不等于游戏登录或成功选择、真实用户/网络/SQL。
