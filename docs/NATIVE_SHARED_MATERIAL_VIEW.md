# 原版12固定材料账户值到 N13/N14 的跨层准备

依赖已独立提交的 SharedMaterialBalances / SharedMaterialKind / SharedMaterialActorScope (2ecd305) 和 wire PreparedFixedMaterialBagRows (323053c)。apps/server已有domain/storage/wire依赖，无新增依赖或循环。跨层运行时/专项测试比较原12槽/模板全映射（不是另一个存储或余额），从唯一完整domain balances显式转换12已知计数，包含0。必须另有真实当前同realm/owner/role/account rev/role rev/selection generation观察及已验证无固定槽属性与别名；未知拒绝。域值及描述观察并不是提交或权限证明。

完整当前非池主背包原rows/属性/extra由上游提供且明确完整，固定模板/槽/历史镜像由现wire拒绝；不存在混加或迁移。N14差异只比较同一realm、账号、角色、选角代际且明确当前版本的两次完整实际观察，继承账号revision前进、角色revision不回拨、零计数清空MAX0。切换角色/realm或旧代际要重新读完整N13，不跨scope delta。

目前只实现纯准备，不连接、不读写存储、不触发 C21/授予采购或付款、不执行共享迁移、不发送通知，不声称已实现实际共享。合成domain观察测试不是真实账户结果；未来由真正单一账号事务/store和已验证会话供给上述观察。
