# GiftCatalog.Definitions有限保护类别

固定 C# `fd72e69992bcdf9cf46257469944832420df8a28`。复用原192274目录观察的完整分类，流式提取明确GiftCatalog.Definitions的23559个ID，它们的原类别全部65..120。原489MB观察与摘要哈希保持私有，不提交。新增有限表只包含该目录的精确身份；未查询过或不在目录中的物品继续走既有provider/Unmapped，没有默认65回退，没有改礼盒消费或奖励逻辑。

生产增加约430KB只读资源；复用同一schema/pin/计数/唯一升序/范围校验加载器，保留已有三目录1327表的原内容，按有限两表查找。重叠优先级不改变已有三目录判断。没有改交易、容量、锁、所有者、隐藏权威、原串CAS或保存顺序。

独立`--gifts`实际原源导出23559完整目录、四阶段边界与两种PlanProtection；Native逐ID核对完整资源身份和范围、1554894个AllowedBagPosition边界、3109788次原位置锁/装备锁Plan，全部实际通过。旧三目录`--batch`模式、源文件、计数、测试与pin保持。全量目录观察与这份有限验证都不计算资产玩法完成率。

代表原源用GiftCatalog.Contains明确核对27、49、490711139、74、75，以原账户/角色创建与原存档提交建立已持有物品。真实HTTP+C8+C4后再次检查原物品存在，执行三个低高ID的保存、重复、装备锁拒绝、清除、重复清除，以及闭锁容量格和错误栏位拒绝，17步为保存6/拒绝5/无操作6。Native SQL17完整物理账户/角色/世界/文档、Source Selected原串、缓存权威与原响应，以及真实TCP17全部原帧及前后状态均实际通过。没有开启、发放或消费这些礼盒，也没有建立扩容或缺失资格。

实际入口：`tools/csharp-protection-catalog-oracle --gifts`、`tools/local-parity/protection-gift-source.ps1`、`protection-gift-native.ps1`（默认Plan，严格SourceFixture/hash、IncludeTcp、LoginProof/hash）。纯目标 `actual_fd72_protection_gift_catalog_all_source_boundaries` 读取CSHARP_PROTECTION_GIFT_CATALOG_JSON；实际目标 `actual_fd72_protection_gift_cases_sql`、`actual_fd72_protection_gift_cases_tcp`。精准CI只触发integration/prd-protection-gift-catalog-20261230，固定fd72/NET10.0.100/Rust1.88，Source23559小目录及代表17、仅受影响strict，原始夹具/回应/登录信息不上传，两个bash步骤已本地语法校验。

GiftCatalog.Kinds其余目录仍独立；本记录不表示全部礼盒资产、交易、使用、领取功能完成，不扩大613叶计数或宣布整张保护卡完成。
