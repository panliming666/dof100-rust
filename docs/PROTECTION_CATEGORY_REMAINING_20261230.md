# CategoryRange 有限目录审计收尾

本轮到固定目录边界收尾，后续转P0 F121改造礼盒。分类provider不等同资产业务完成，不新增613叶。

## 已实际证明的目录

- 三目录1327：EnchantCards1239/FatiguePotions33/PremiumContracts55；完整Allowed87582/Plan175164与SQL17/TCP17。
- GiftCatalog.Definitions23559：完整Allowed1554894/Plan3109788及SQL17/TCP17，冻结826a16c2d。
- Kinds六类2163：完整Allowed142502/Plan285004及SQL17/TCP17，冻结de6ae288d。
- Kinds十一装扮131790：完整Allowed8698060/Plan17396120及SQL17/TCP17，冻结b460a98f3；另原五目录192274类别逐ID复核missing0/mismatched0，仅类别。
- 任务/徽章2214：原先实际Native missing2214；完整Allowed133302/Plan266604及SQL17/TCP17，冻结e97ac905c。
- 既有普通装备33435包含于上述五目录类别复核，不在本批另宣称全部取得/穿戴/锁编辑宿主通过。

## 其余明确集合：仅静态定位，尚未新增逐ID审计

| 原Source集合/规则 | 已定位依据 | 剩余范围 |
|---|---|---|
| ExpertJobs.Materials40/CraftBeads17 | DragonBeads静态集合，CharStore.cs1843 | 可能与旧plain材料或礼盒目录重叠；未取得Native缺口数，不宣称缺失57。 |
| GuidanceItems.Materials | GuidanceItems.Pvf.cs明确HashSet；CharStore.cs1848 | 需实际枚举并调用完整CategoryRange保留前置覆盖，再对照Native，尚未测量。 |
| MailMaterialIds/MailExpertJobMaterialIds | CharStore.cs1770/1772、1848/1857 | 旧plain_material_catalog固定68源可能覆盖大量；旧pin不等于fd72逐ID证明，尚待交叉核对。 |
| QuestRewards.ItemCatMap及4473 | QuestRewards.cs45..58的后置CategoryRange | 需实际枚举有限键并调用完整CharStore.CategoryRange，尚未测量。 |
| ModCatalog.Coin/HiddenCollectionCoin、CollectBoxCN、其它专用前置集合 | CharStore.cs1794..1840 | 不按当前位置或相邻数值猜类别；业务资格及新增元数据按对应功能独立处理。 |
| DungeonRewards.IsDropMaterial、LevelShops.ProductionMaterial | CharStore.cs1849 | DropMaterial含多组独立/故事材料与碎片及例外，不能仅导出一个数组便声称完整；未新增实测。 |
| 固定材料、Guild等专用前置例外 | CharStore.cs1794..1870 | 保留已有provider原范围；未核新项待确认。固定材料格>360和币格1不在四保护请求3..360内。 |
| Source最后默认65..120 | CharStore.cs1876 | Native有限目录以外仍Unmapped，不作全局放行，也不伪装Source Fail20。 |
| LegacyGoldCube AllowedBagPosition | CharStore.Bag.cs43 | 需原持有位置与扩容的特殊判定，不能用普通开格公式替代；本批未扩此目录。 |

目录覆盖只适用于上述固定数据集。其它集合如果后续被选定，应先取得实际源分类及Native缺口，再选有限生产边界与真实持有物品路径；本阶段不继续拆分类候选。