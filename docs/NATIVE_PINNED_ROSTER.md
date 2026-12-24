# 原版固定名称 profile 下的封闭合成角色名单计划

本阶段仅纯观察和身份分配候选，不提交，不占位，不创建账号/角色，不接 C5/C684、网络、实际存档、角色仓储或数据库。

## 权威范围

`NativePinnedRosterView::new_trusted` 单独接收完整合成 realm、全部账号及全部成员，经 `NativePinnedRosterCompleteness::CompleteClosedPinnedSyntheticRealm` 显式证明及 NNC1 固定 profile 校验后成立。名称每项均为 `NativeEncodedRoleName`，来自已通过实际 CI 的 .NET10.0.16 Linux x64 ICU78.2 canonical GB18030 词典；真实全量 C# run51658062007/job159680220510，Rust run1adb067 实际验证。不是任意 Unicode casing、Windows/NLS、系统 GB18030 或数据库 collation。原 raw 名称保留、全局 duplicate 按 profile 的稳定 equality key。相同 key 的 raw spelling 不意味着同一个 request。

旧 `NativeRealmRosterView` 与 `NativeAsciiRoleName` 文件/API/行为完全不改，只有独立的 pinned 类型。不能把 ASCII 观察冒充 pinned 完整观察或把 profile 变成另一 realm namespace，也不支持实际 legacy realm 自动迁移。纯 view 不是可写权威；将来单个可写世界应由唯一主仓储在创建时确定一个 profile/mode，不能并行采用 ASCII 与 pinned 两套写规则。

## 原始规则

同原有 ASCII 合同，复用真实 `NativeBirthCareer` 表、50 角色上限以及原 u16 ID 上限；只在同完整 realm/账号/明确 profile 和两期望版本成立时规划。旧 config32→50，其他 clamp0..50；完整名单保留低于旧配置创建上限之外但合法的已有角色。首空 slot、全球名称冲突、全局 ID highwater `max(next,highest+1,1)`，最高65535后一律拒；生成的名单 index 按实际 slot 排序定位 ID，不把 slot 当 index。世界/账号版本均 checked+1，候选不预订或实际更新。观察名可用只返回 bool，不泄露别人的角色数据。候选 `revalidate` 要求完全相同的 raw 请求、profile/owner/version 和实际重新分配结果，否则拒绝。

## 验证

使用真实 C# marker run51653018211/job159663477981 的 canonical CJK、非 BMP、全角/Latin/Greek/Deseret case 及非等价边界。专项检查跨账号重复、不同 raw 同等价键拒 revalidate、global unique IDs/slots、空名单和满名单/配置缩小、过期/错账号/realm/profile、ID耗尽、版本溢出、未知完整性和纯候选无占位；相同 ASCII subset 对旧实现进行两账号/多配置/ID状态/名称差分。无真实客户端、登录、持久化、迁移或全平台行为声称。后续需独立批准并验证 pinned birth candidate、单一原子提交和真实 realm 完整性来源。
