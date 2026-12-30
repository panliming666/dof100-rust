# F117 85 级嵌套装备自选的实际窄范围

Rust 基线 `f8fefbb4a1aa804b93e66ae04a96913b988a48e7`，原 C# `fd72e69992bcdf9cf46257469944832420df8a28`。复用已交付普通礼包的 PreviewGift、WriteReceivedItems、原串/隐藏版本提交及延迟发布；未修改父级已冻结输入、智慧写入器、觉醒或装备槽完成券。

## 两子盒、五装备

- 10304375：100312095、100300212、100321954 三选一。
- 10304376：100343175、100352106 二选一。
- 原类别/颜色为 0/0、选择数 1、最低 85 级、无最高等级头；原 API 在职业 0/3/11 均实际接受，不自行添加职业资格。产物均为 rarity4、数量 1、Model3，Ability/Upgrade/Forge 默认 0。
- 原 AutoOpenSeal=false，RepairCatalog 最大耐久 0、VoucherDays=0；没有神话、期限、宠物或活动额外资产所有者。
- C160 原 14 字节选择请求，数量 1–100；C510 拒绝。每件装备各占一个实际未锁槽 9–40，随原扩容增加；相同旧装备不合并，新件不复制旧件强化。后续实例放不下时完整规划丢弃，不消费父盒。
- 10155197/10155198 的原 selection_count=3。本次对它们的单选 14B 调用仅证明请求不足，未将其报告为源端不可开启或已完成，三选大目录保持独立。

## 实际验证

1. 原元数据实读四子盒目录；选定两盒的五项在职业 0/3/11、等级 85 共 15 次原 Build/Preview/WriteReceived 成功。明确检查 AutoOpenSeal 与期限，无额外随机属性分支。
2. Source 与 Native 76 个完整规划/收货对照，65 成功。覆盖五产物×职业/等级/批量，独立实例、旧件属性保留、新槽残留属性清理、原等级下限、锁、满装备栏、第二件失败整单、32/33 基础容量、错误产物/类别/颜色/属性/结束字节和 C510；完整计划、raw StateJson、原 Opened 正文逐字节核对。
3. 原合法等级与经验经 WithExpAndLevel + TotalExpForLevel + CommitCharacterState 持久建立，再真实原 HTTP/585/C8/C4。34 个实际开启/复报/失败/重试/发送故障命令；Native SQL 34/65 帧，全账户、所有物理角色 raw、世界 revision/globals、全部文档、Selected、名册及隐藏 token 全部通过。
4. Native 真实 TCP 连续 31 命令，之后关闭原连接/主机、重新打开 SQL Store、重新认证/名册/选角。包含这次真正冷读重登的完整回包，共 190 帧；旧件 Upgrade3 与新件独立无旧属性、正材料池、全持久状态均保持。
5. 同时保留装备栏全满、第一件可入而第二件无空位、角色 SQL 与世界 SQL 的真实回滚/合法重试、三个 0/1/2 帧发送前缀。发送前缀属于 SQL/延迟发布证明，不称真实 TCP 人为断流。
6. C637 原只读 ACK 作完成屏障；未依靠短暂静默截包。受影响格式、严格 Clippy 通过，本轮资源清理 true。

本项全宿主为职业 0、85/84 级实际入口；其它职业与 100 级在纯 Source/Native API 层验证，不冒充整套登录证明。未单独扩展本家族的外部 stale raw/同值 hidden/兄弟外变、多在线或全部礼包 family。

## 非规范暖缓存边界保留

最初直接拼接旧件的前置产生 `[65,70,363,9]`。原 CommitCharacterState 暖内存保留该相对顺序，而物理 SQL 剥离固定行后 Native fresh projection 为 `[65,70,9,363]`；before-cache 的完整原串断言真实失败，尚未执行礼盒资产逻辑。此合法但非规范外部写入的源输入仍保留，SHA256 `107df332ef6d80a3d7fe6c56a02fa67e6935c67d9f288281f208c1c44fb7d573`，不计 Native 覆盖。

正常收货前置现沿原 WriteReceivedItems 构造库存；旧件 9 来自紧邻前一次真实 C160，其旧属性由原收货规则保留。规范顺序由原业务产生，未排序比较、未删除任何 34/76 用例、未放宽 CAS。跨非规范外部写入的全局暖缓存仿真保持待证，不顺带重写固定材料权威。

## 固定重放

- 主 Source SHA256 `bb97927c4a6bdc17c6eb888d3442235254679d66e6387e34efbbdccf3bc48a96`。
- 配套 `.plan.json` SHA256 `270241c3135bb215b46fc218231e631da1dfca978155613fcf4d8ac8c50f2832`。
- `tools/local-parity/gold-contract.ps1 -Suite nested-selection-gift-fd72 -Plan`；执行加 `-Execute -AdminDefaultsFile <管理defaults> -CargoTargetDir <独立target> -ReuseSourceConfiguration <私有synthetic-replay.json>`。保持固定源、离线包、实例 UUID 和仅本轮资源清理。
- 首次可用既有已核 fd72 ReferenceAssembly，SHA `05146a9e9e767a53fef809ceb43fafd24a27571b5d8a7da7b7d789a6decf98df`；CI 固定原源码 fresh build。
- CI `.github/workflows/rust-native-nested-selection-gift-fd72.yml`，精确分支 `feat/prd-nested-selection-gift-candidate-20261230`；两段 bash 已语法检查。完整输入、原日志与合成配置只存私有目录。
