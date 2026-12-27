# Cera 保存路径隔离
基于技能候选 7de1203a72bbaaca0de865686ff4501e8164eed2 与邮箱钱包候选 0cdd646a894d61b3d5ee4baa0e9b6d210d9c990e 的合并。

`CeraSaveMode` 明确保留三种已验证入口的差异：
- Preserve：已有普通世界/选角保存，不增加钱包修复；纯金币邮件也保持该分支。
- ReconcileMissingWallets：无 Cera 变化的技能 CommitCharacterState，初始化全部缺失账本、对全世界已有角色镜像进行源 Getter 对照、保存需要变更的行。
- MirrorCreditedOwner：邮箱显式正 Cera 收益验签已存在的账号账本，原角色收据、账本和本账号镜像一事务；其他账号不因本次钱包候选增加未经验证的归一化。

共同部分仍使用原始世界 revision、globals、账户和角色 CAS，存储边界不合并邮箱文档。保留两分支现有的原生 TCP/MySQL/C# 对照门禁和全部断言，只增加该独立分支的触发器。该整合不代表完整邮箱附件、全历史异常钱包或全 native-host 总门禁通过。
