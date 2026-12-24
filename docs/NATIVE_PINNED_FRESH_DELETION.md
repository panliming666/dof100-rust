# 固定名称合成 Memory 新建未变化角色移除

此能力只在同一 `MemoryNativeBirthRepository` 已存在的 pinned mode 使用唯一 writer lock。该封闭合成 realm 从无角色开始，不接 guild/growth/adventure/options 等引用写入或存量导入，因而只支持明确无外部引用的全新角色测试。不是一般删号/退休奖励/实际玩家管理，不接真实账号、网络、C6 wire、SQL 或旧存档。

和经核验 C# DeleteCharacterByName 的 Ordinal（区别创建 OrdinalIgnoreCase）保持边界：完整固定 profile、realm、owner、character ID、原 decoded spelling 逐字符 exact equality 且原 canonical GB18030 bytes 完全一致。即使创建等价 key 相同（如全角 A/a），也不能删别名对应角色。select 要求完整当前账号/role、world/roster/role revisions，并且 role revision0、live 和 birth tutorial false、Lv1/XP0/gold0、空 native raw quests、实际 live starter 与原完整 starter计划完全相同。历史装备回原后若改过 revision 仍拒；不自动重置资产或状态。

commit 对本仓储发出的 sealed selection 验证当前 pinned profile/realm/owner/raw name、完整角色和账号观察，在唯一 lock 下 stage clone，checked world/account roster revision+1，正好移除同一 ID 同一角色一次，readback完整剩余名册/钱包/nextID一致后一次 publish。保留其他角色、Cera钱包金额及版本、其他账号资料/名单版本、全局 ID highwater；移除后允许重新使用确切名字/空槽，但绝不回用角色 ID，65535 exhausted sentinel 保持。

专项实际合成测试：CJK/非BMP移除重新原字节名/首空槽、全角同key不同raw拒、未知profile和非法字节、错owner/realm/repository/mode/version，真正初始装备移动及教程完成后的角色拒绝，其他角色/钱包/名册完整不变、并发只一次、双revision溢出拒、最后ID移除后仍耗尽。旧 ASCII 接口与 NRB1/NPB1 均无修改。
