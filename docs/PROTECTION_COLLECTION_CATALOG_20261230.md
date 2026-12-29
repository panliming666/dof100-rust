# fd72 任务物品与徽章保护目录

本批仅补四保护编辑的有限类别provider，不包含任务掉落/领取/提交、徽章获得/镶嵌或交易业务。固定源fd72e69992bcdf9cf46257469944832420df8a28；Source原资格、raw、隐藏固定池令牌、容量及锁规则保持，未知物品仍Unmapped，不增加613叶计数。

## 原目录与实际缺口

通过原程序集实际读取四个完整目录：QuestCollectionDrops.Items77（原DropItems75加原IsQuestItem中Shonan4726/4727）、MailAvatarEmblemIds1364、AdditionalGiftEmblems23、MedalDaphne.Emblems2117。去重2214，其中77个CategoryRange177..232、2137个289..344。保留重叠目录身份，不按数值区间放行。

固定原DLL SHA256 `05146a9e9e767a53fef809ceb43fafd24a27571b5d8a7da7b7d789a6decf98df`，.NET10原CategoryRange/BagRange/AllowedBagPosition/PlanProtection逐ID调用，4扩容档和全部边界。原Source元数据2214完整通过；在补生产前实际运行Native known_category得到covered0/missing2214/mismatched0，私有gap日志保留，临时审计test已移除。没有将Source默认类别变成Native全局默认。

- 元数据 `local-env/private/protection-collection-catalog/source.json` SHA256 `0f87c3bebb8ffecb76f3002dcc1fbcbe203f280bb71e9ba202c8a2cd9dcdb76d`，producer b624418049。
- 新有限资源 `protection-collection-catalog.json` 为原ID/Start/End排序三元组，加载校验目录计数、总数、唯一性、源pin/hash与仅177/289两类别。
- Native exact `actual_fd72_protection_collection_catalog_all_source_boundaries` 实际PASS2214/Allowed133302/Plan266604；装备锁全部按Source拒绝。未知i64MAX仍无映射。

## 实际存档、SQL与TCP代表

Source原CreateAccount/CreateCharacter/CommitCharacterState建立已持有任务物品4363/4364/4365及徽章2050/2500020；真实HTTP/585/C8/C4/C637之后检查原物品仍在原格。不制造任务完成、等级、资格或特权。保护目标177/289/290三格，关闭容量209任务格与错栏65任务格为拒绝负例。

17次完整请求：705首次3保存/重复3noop、267非装备3拒绝、706首次3保存/重复3noop、容量与错栏2拒绝，总6保存5拒绝6noop。Source17、Native SQL17、真实TCP17完整源帧及全部物理/raw/缓存比较均通过。原前序15/10及其它目录断言不变。

- Source `private-host-runs/20261229210933293-d709f5c3/source.json` SHA256 `06537c061af324e0f5f1da2ac0a8a4205b1e188ebf3de2f0bc254e30e5650384`，producer26e8bcc5ec。
- 同目录login-proof.json SHA256 `783b0a48d8f1b390a2b1635adf90d9c3c17b280f673e6725e9c84f64ff15c2e4`，只私有读取。
- Native summary `private-host-runs/20261229211138524-63cb5382/summary.json` producer26e1c997e3，passed/ResourcesCleaned=true。
- `actual_fd72_protection_collection_cases_sql`、`actual_fd72_protection_collection_cases_tcp` 均PASS17。

## 回归入口

`protection-collection-source.ps1`、`protection-collection-native.ps1` 默认Plan，显式Execute；原隔离MySQL/Source DLL hash/离线包/私有日志与Source、proof精确hash校验保持。元数据纯目标环境 `CSHARP_PROTECTION_COLLECTION_CATALOG_JSON`。

精准CI仅 `integration/prd-protection-collection-catalog-20261230`，固定fd72/.NET10.0.100/Rust1.88、受影响lib+三test strict、全部边界和SQL17/TCP17；两个bash块已bash-n通过。只上传固定marker/hash摘要，原始源、proof及SQL日志不归档。