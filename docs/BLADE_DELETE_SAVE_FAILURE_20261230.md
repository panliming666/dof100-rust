# 名单转换保存失败的必要补充

依赖51b3f4e861abddfc4c6891a16cd9b87e87dcc12b首批C6竖切，生产服务不另改。原固定fd72 Source只新增两角色、5条C6的最小实际Socket分支，不重建原16组/33命令Source。

第一次名单转换的第一名角色（记录等级100、物理等级99）由真实 cn100_characters BEFORE UPDATE 触发器拒绝，MEMORY审计表证明该写入确实尝试且仅命中1次；原角色写入/世界事务全部回滚。原循环继续，第二名满级角色独立转换成功并保存。Native使用相同隔离MySQL触发器，完整物理原串和版本对照通过。

第一名失败角色此时名单凭据仍是最新值，没有人为制造过期CAS。第一次C6必须被Store物理等级保护拒绝；随后其原名单转换成功，第二次相同身份C6才删除。第二名角色正常删除，重报拒绝，外账号身份拒绝。共2次转换保存、2次删除、35帧，逐步world/globals/revision、全账号、角色raw/metadata和文档强比。Source217原API仍完整对照，保持host=false标签。

生产者69c85ea96a。证据目录 D:/dnf/rust-parity-audit/local-env/private-blade-delete-save-fd72-runs/20261229224721407-cd031238；summary passed/ResourcesCleaned=true。固定Source和复用配置位于其 blade-delete-save-fd72 子目录；配置保持私有。

source.json SHA256 7793d64718d6a47ce64d24cf1bb216ab95d005df441238ef6246750d101ac68f；synthetic-replay.json SHA256 6719b53f3069337d48fc08682ee8d4d61a950294e00e36404ac2b4b843dad724。

runner suite blade-delete-save-fd72；exact与首批同名，夹具明确 ConversionFailure=true，旧Source缺此字段仍严格走原16组。CI rust-native-blade-delete-save-fd72.yml，精确分支 feat/prd-blade-delete-save-candidate-20261230。

此项不外推删除本身SQL异常的ACK/断线规则，也不外推活动开放时的账号注册保护；这些要沿原入口另证。
