# 三目录保护类别批量对齐

固定 C# `fd72e69992bcdf9cf46257469944832420df8a28`。先以原程序集运行五个明确目录的 CategoryRange、四阶段 BagRange/AllowedBagPosition：GiftCatalog.Kinds 167388、GiftCatalog.Definitions 23559、EnchantCards.Items 1239、PremiumContracts.Rules 55、FatiguePotions.Available 33，合并192274个唯一ID。Native初次流式审计为 covered75399/missing116875/mismatched0。这份约489MB原始观察保留私有，不提交、不在CI重跑，也不当作功能覆盖率。

本次有限发布范围只选三个目录：PremiumContracts.Rules完整55项、FatiguePotions.Available完整33项、EnchantCards.Items完整1239项，共1327个唯一ID；源类别只有65..120与233..288。修复前分别缺54、33、768，合855。其余Gift目录的广域缺口不在此次发布范围，未知ID继续Unmapped，没有通用默认类别。

生产使用24KB固定源资源表，按升序唯一ID二分查找；校验源pin、schema、三个目录计数、1327行、合法范围与唯一顺序。31从单项特例迁入同一目录表。旧装备/材料等provider继续作非目录项的后续查找，没有改交易、容量、锁、所有者、隐藏令牌或原串CAS。现有范围/扩容计算仅原样提取为category_position_open，用于直接核对真实Source Allowed，未增加开放格数或其它规则。

小批独立导出器 `--batch` 对每个ID保留真实分类、4阶段边界以及实际PlanProtection结果。Native逐ID核对资源身份与范围、87582个Allowed边界、175164次位置锁/装备锁Plan结果，全部实际通过；资源不允许缺项或额外身份。无操作、不可见旧档、闭锁格与错栏依旧由原getter/原plan决定。i64::MAX仍明确未分类。没有调用契约、疲劳药或卡片的消费、奖励、附魔功能。

代表实测使用原目录中的30、416、3600、3601，由原账户/角色创建及原存档提交建立已持有行；实际HTTP+C8+C4后再次检查它们原样存在，再执行17步保护请求：三类各自保存/重复/装备锁拒绝/清除/重复清除，以及未购买的闭锁容量格和错误栏位拒绝。Source17为保存6、拒绝5、无操作6；Native SQL17完整Selected原串、账户/角色/世界/文档、缓存权威及响应，以及真实TCP17全部原帧和前后物理状态均实际通过，资源清理成功。没有补造扩容、所有权、资格或道具使用历史。

入口：`tools/csharp-protection-catalog-oracle`默认全目录观察，CI只用`--batch`；`tools/local-parity/protection-catalog-source.ps1`导出代表原17步；`protection-catalog-native.ps1`严格复用原17源文件和login-proof的SHA256。纯精确目标 `actual_fd72_protection_catalog_all_source_boundaries`读取CSHARP_PROTECTION_CATALOG_BATCH_JSON；实际目标 `actual_fd72_protection_catalog_cases_sql`、`actual_fd72_protection_catalog_cases_tcp`。独立workflow仅integration/prd-protection-catalog-20261230，固定源及工具链，仅小批1327/代表17及受影响strict，不上传原始源、私有日志或身份资料。

目录覆盖只说明保护provider的这些有限已持有物品有原源依据，不说明1327种资产的获取、交易、使用或其它操作完成，不增加613叶或宣称整张背包卡完成。旧31历史边界与原15/正池10/31六步证据继续保留原范围。
