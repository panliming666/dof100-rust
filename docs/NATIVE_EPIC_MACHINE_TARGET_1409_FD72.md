# R014 普通史诗制作机 C1409：仅选择目标

此前同一制作机 C1412 普通材料制作及原 N1346 读取已有独立实际宿主基础。本次仅补 C1409 源普通目标选择，不启用 C1411 充能、随机产物或最终装备交付，不增加整个 R014 闭环或 613 叶进度。

原固定 C# fd72e69992bcdf9cf46257469944832420df8a28：`EpicProductionCN.cs` blob c8d7ae0d64bb0c813a2cbd1cc76cced2f5a5abf9（原 Decode/Read/EpicMachine/Handle）、`EpicProductionCN.Pvf.cs` blob b3c8891a0342098030fe96a9328d3c5220c6bd93（原 16 职业 / 77 个允许选择映射，与现有 Rust CHOICES 逐行一致）。沿用当前合法普通城镇角色及实际账户、原角色≥55、请求4字节、按职业可选且原 Target==0、原机器状态合法；只保存原机器 Target，原已用次数/周边界读取按源保留，不改变 Charge、SinceBig、SpecialMade。源 WithInventory 在该操作仍执行，候选只接收原有规范背包投影不会改变其他字段的普通角色；损坏/过期/重复/需要额外背包清理的特殊情况保守拒绝。使用当前原始角色与旧账户共享材料视图、源 CAS 只保存当前物理角色，原账户表不改、无实际物品或资金生成/消费。原成功应答按源，源该操作无立即 N1346；恢复城镇时沿用已有源 N1346 读取结果。拒绝、回滚、重复请求保持原失败应答及零状态改变。

两个新增纯测试验证16职业77个合法映射、角色55级、现有合法袋/钱包/其他字段原样、同一目标重复、错误职业/等级/旧隐藏版本和损坏状态拒绝。新增隔离真实宿主 TCP+SQL 测试 `daily_rental_refresh::epic_liquid_tcp::native_epic_target_owned_selection`：使用已有普通注册／创建角色／C4登录流程及原经验等级55正常测试旧档、同账号兄弟角色及独立合成账号，一次合法目标保存，3非法请求、1实际写失败回滚、2重复/重选拒绝、独立账号不受影响、无实际资产回包或扣增、重新登录源 N1346 原完整视图回读。只允许动态独立本机回环测试库（`CN100_TARGET_RUST_DATABASE=epic_target_rs_<digits>`、`CN100_TARGET_DB_USER=epic_<16hex>`、运行时 64hex `CN100_TARGET_DB_PASSWORD`、`CN100_TARGET_DB_PORT`）；沿用普通本机测试认证和动态合成密码，不使用真实账户或外部目标。

当前 source choices 静态逐项验证、差异/格式检查通过，尚待主控实际编译及专项执行。
