# fd72 十一类装扮旧主背包保护目录

仅补 `bag_protection` 的有限ID类别provider。固定 C# fd72e69992bcdf9cf46257469944832420df8a28。原四编辑的角色本人、raw、隐藏令牌、锁、容量、交易与保存规则全部沿用；未知ID仍Unmapped。装扮发放、开盒、穿戴、收集及其它资产业务未包含在本交付范围内，不新增613叶计数。

## 有限目录

原 `GiftCatalog.Kinds` 中十一种完整类型：hat16944、hair14894、face13643、coat16275、pants15418、shoes15392、breast14679、waist13865、skin7708、aurora943、weapon2029，共131790个唯一ID。

`protection-avatar-kinds.json` 是原逐ID CategoryRange 的排序三元组，Source实际有10个9..64以及131780个65..120；不按装扮名称推类别。生产资源2434322字节，来源为此前完整原源分类观察的紧凑副本，本轮重新逐ID核对集合及类别，完全相同。

## 原源与Native全边界

`tools/csharp-protection-catalog-oracle --avatars` 保留每个ID的实际 CategoryRange、BagRange、AllowedBagPosition及705/267 PlanProtection调用，四档扩容的每个边界均独立执行；只是把Checks编码为[stage,slot,allowed,positionAccepted,equipmentAccepted]五整数列，布尔严格0/1。未推断或复用某ID的结果代替其它ID。

实际原源131790及Native8698060位置/17396120计划精确通过，含160个原装备锁接受边界。Native exact `actual_fd72_protection_avatar_catalog_all_source_boundaries`。私有Source：

- `local-env/private/protection-avatar-catalog/source.json`，128680622字节，SHA256 `338822b532fa830a2dfe67cdf537d0dbc6ad9ef48364d8c8881da0e375429bb2`。
- 原DLL SHA256 `05146a9e9e767a53fef809ceb43fafd24a27571b5d8a7da7b7d789a6decf98df`，.NET10原方法，producer ed12494ec。
- Native纯对照实际285.94秒通过，受影响lib及三test严格Clippy通过。

另外 `--categories` 对此前五个有限目录的192274唯一ID重新实际调用原 CategoryRange，输出仅类别；Native exact `actual_fd72_protection_five_catalog_categories_no_gaps` 全部一致，missing0/mismatched0，未知仍Unmapped。该项不是所有物品或资产流程通过。

- `local-env/private/protection-avatar-catalog/categories.json` SHA256 `1d875e9d950d19e4502ac1d372626565a9a5fa7dfd0893cf33520a145e2e83f1`。
- Native环境 `CSHARP_PROTECTION_FULL_CATEGORIES_JSON`，Source共五目录，所有行Checks为空以防混记位置验证。

## 实际存档、SQL与TCP代表

Source通过原CreateAccount/CreateCharacter/CommitCharacterState建立已持有39000/29202/42700旧主背包，真实HTTP/585/C8/C4/C637后检查原物品仍在原格，未制造缺失的会话资格、等级或特权。代表17次保护请求：首次705三保存、重复三noop、267非装备三拒绝、706三保存、重复三noop、关闭容量97格与错类别233格各拒绝。未声称每个装扮ID都验证过宿主取得/穿戴流程。

实际Source17及Native SQL17/真实TCP17完整源帧和物理/raw/缓存状态均通过，保存6/拒绝5/noop6。Native summary `private-host-runs/20261229210309116-c32b2590/summary.json` passed/ResourcesCleaned=true（producer0e21a23a0）。

- Source `private-host-runs/20261229205558011-44b80f54/source.json` SHA256 `798edaad6474c2921fb07479f529268b1ee76851e14d512423c37e611d43b3b5`，producer e17d5c126。
- 同目录 `login-proof.json` SHA256 `ad9e598c87e27102e8d09f304ecf427e0563bcc7ac4522a01c5e065a69b197aa`，仅私有读取。
- `actual_fd72_protection_avatar_cases_sql` 和 `actual_fd72_protection_avatar_cases_tcp`。
- 本地 runner `protection-avatar-source.ps1`、`protection-avatar-native.ps1` 默认Plan，显式Execute。复用原隔离MySQL/离线包/私有日志、精确Source/proof hash验证。禁止打印原始proof及日志。

## 精准CI

分支限定 `integration/prd-protection-avatar-catalog-20261230`，workflow `rust-native-protection-avatar-catalog.yml` 固定fd72/.NET10.0.100/Rust1.88；只跑受影响strict、131790全边界、五目录类别、SQL17/TCP17，临时隔离MySQL，原始源JSON/日志不归档。只保存固定marker/hash摘要。两个bash块已bash-n通过；原--batch/--gifts/--kinds与旧测试保持原计数和范围。