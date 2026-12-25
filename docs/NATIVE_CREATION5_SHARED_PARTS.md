# C5/N2 两个真实仓储共享纯形状

原 C5 已证请求与 N2 响应字段沿用 native creation bridge/current roster 文档，固定 pinned GB18030，不复制协议解析或映射规则。app 共享纯 parse_native_creation5_request 和 project_native_creation5_parts，后者校验 candidate、实际钱包/角色/完整同版本名单的描述字段并构造两份 body；**公共描述及纯结果不证明实际授权或提交**。Memory 继续由原私有选择及 actual commit receipt 生成真实响应。独立 schema9 adapter 自己维持同一 SQL repo/realm/owner 选择、旧观察/CAS/version/wallet 和 actual committed receipt，再调用相同纯投影；没有通用外部实现的 trusted authority 或可构造的假已提交回执。未知提交、投影不一致不得转换为 Fail20 或重试。真实 schema9 事务验证由 adapter 独立测试，本 app 变动本身不声称 DB 或真实客户端已验。
