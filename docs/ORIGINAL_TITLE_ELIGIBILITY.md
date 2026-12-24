# 原版称号服务端资格的限定实现

## 固定 C# 证据

生产基线 `e8012992f29640953435181da201072ab6ba47b6`，FreshRoot：
- `equipment-meta.json.gz` blob `232d3b002d535c121039b42a251a81a2069b78b1`、`wear-sale.json.gz` blob `92734eb0c0187bc4fc62ca05dbca5252f5edd2ae` 经授权资源解析，400330062 的元数据为 rarity2、minimum level1、durability0、内穿戴槽17、卖价1。没有据此推断其他属性。
- CharStore.cs blob `a18d884c9a224753b3c6bc0590763603508033bf` 719/745/1604：内槽17对应 actor13；`WornSlotForEquipment` 先查勋章再查 PVF 模板。对应 `medal-daphne.json` blob `f05a2150b5c08ad833c47d259a7f7a784ac17829` 不含400330062。
- WeaponRules.cs blob `df66fdf0c35b878910547248bb26178b16e9901b` 19–51：只有内位18/19/20检查解锁，武器11与副手另有职业/技能，普通称号17不触发；仅等级低于最低值才需 premium22，角色合法等级1+满足此固定称号。
- CharStore.SkillSeal.cs blob `df1c84f9707291aea83eb0bd67a2a56179f93fd9` 81–127：SecondMyth 仅incoming rarity7，rarity5与已佩戴护石冲突；rarity2称号不触发。AmalgamationCN.cs blob `c6eb895ea550aca6437e58ae443837865b583115` 25–27：穿戴绑定仅rarity4/6且另有仓库条件，rarity2不触发。
- 原版保存还搬移四类装备记录（unsealed/durability/equipment_craft/change_ability）及 SkillSwitchCN.Move 的双位置引用（SkillSwitchCN.cs blob `80f912a8fe7c22c77872a9c69d24bd5481254663` 47–65）。未知真实记录不能被 Rust 现有位置模型静默忽略，不能把真实装备耐久0等同于所有属性为空。

## 新服务入口

`NativeWearService::exchange_original_trusted` → `CharacterNativeWearRepository::exchange_original_title` → `Character::exchange_original_title`。

固定只允许已知400330062；在实际读出的同一角色保存版本检查合法角色等级、确切模板/内位/actor13、同版本完整背包位置及穿戴实例。确保真实 NativeBagState/NativeWearState 已存在且一致，旧 V1–V3 缺失状态仍拒绝；旧 V4 不是实际装备属性存在性证明。

可信完整来源须显式提供 `TrustedTitleRecordProjection`：账号、角色、revision、实际背包位置及完整身份、实际穿戴实例；受影响装备记录、换装引用各自均须 ConfirmedAbsent。缺失、Unknown、PresentUnsupported、旧版本、不符身份都拒绝。不允许由未核实客户端字段构造本投影，它不是认证凭证。当前没有真实游戏装备记录/换装引用导入器，仅支持明确已证无记录的合成受控位置；不默认真实装备属性为零。

服务端以实际存储等级和固定元数据生成内部资格批准后复用已有原子交换合同，锁、槽、容量、实例唯一与资产守恒仍检查，成功经一次角色 CAS 写入。自动脱下使用原逻辑首个非锁空装备栏位置，并要求可信投影匹配实际决议槽。旧 `exchange_trusted` 手动可信批准接口保留原测试行为。未改存档 V4、未引入默认迁移、未接真实 C19 网络，未完成通用装备/属性/换装功能。

## 验收

`1904935296e26e103a9e85d12153285f60fb09ce` 在 Dot 云端 Rust 1.100.1 实际通过全量138/138（新增5组资格测试）、fmt、Clippy -D warnings、Release 和六项既有CLI自检。覆盖元数据、持久等级1与100、错误模板、旧未知穿戴状态、缺失/未知/存在记录、跨账号/角色/版本/双实例不符拒绝、同模板独立实例交换、自动脱下与两侧槽锁、资产守恒。

真实客户端、真实属性记录迁移、完整装备资格及 MySQL 仍未验收，无便利MOD。
