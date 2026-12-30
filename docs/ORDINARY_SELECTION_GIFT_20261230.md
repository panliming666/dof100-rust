# F117 普通父级选择礼包的实际窄范围

参考 C# `fd72e69992bcdf9cf46257469944832420df8a28`；Rust 开发基线 `8872bab82f3e831acfe49d062bd20ab01c8ff128`。保留其它选择礼包的独立资格与所有者，本项不代表 F117 全家族完成。

## 实际业务

- 父盒 `10304847`、`10304848`：类别 0 / 颜色 0，选择 `10304375` 或 `10304376`。
- 父盒 `10155152`：类别 0 / 颜色 0 得 `10155197`；类别 1 / 颜色 0 得 `10155198`。
- 原 `GiftCatalog.ReadSelection` 明确将上述资源中标记 equipment 的子盒改判 stackable。原目录的最低等级为 1、无最高等级；不增加职业或城镇限制。
- C160 原 14 字节请求：槽 u16、开启数量 u32、类别 u8、颜色 u8、选择物品 u32、属性数 0、结束 0。一次 1–100 个，仅消耗起始同类父盒；逐个完整规划、最后一次提交。C510 的 3 字节请求拒绝选择型父盒。
- 原普通物品先合并首个合法未锁同类堆，再寻找已扩容消耗品栏空位，最后快捷栏；真实堆叠上限 `int.MaxValue`。消费最后父盒释放的槽位可容纳子盒。
- 提交复用原等价 PreviewGift / WriteReceivedItems 路径，清理被新实例占用槽的旧实例属性；原 raw CAS 与固定材料隐藏版本同时校验。保存成功先采用当前角色与当前 ID 名册，再 ACK，随后按槽排序发送变化 N14；旁角色缓存保持旧值。

## 实测证据

1. Source 元数据六选项、36 个职业/等级组合：原 Build → PreviewGift → WriteReceivedItems。仅组件。
2. 原 Source 45 个规划/收货输入：30 成功；完整计划、最终 StateJson 与 Opened 回执逐字节比较通过。包含批量、满包整单、释放父槽、快捷栏、锁、旧子盒堆、溢出避让、原槽残留属性以及非法类别、颜色、物品、数量、属性、长度、结束字节和 C510。
3. 原真实 HTTP → 585 → C8 → C4 后 34 条开启/重复/拒绝/保存故障/发送故障命令。Source 与 Native SQL 的完整物理账户、全部角色 raw StateJson、世界 revision/globals、全部文档、Selected、当前 ID 名册/隐藏版本、完整回包全部一致：34 条、53 帧。
4. Native 真实 TCP 连续执行其中 31 条正常运输命令：六选项与批量、耗尽复报、锁、错误参数、C510、满包整单、真实 SQL 故障与合法重试；50 帧。登录与名册、选角、每次归档/重选及命令后均核完整物理状态；C637 原只读 ACK 作完成屏障。另三条强制发送故障由 SQL/延迟发布测试验证，不冒充实际网络断流。
5. 三个发送中断位置均证明保存与当前 ID 缓存先采用，分别留下 0/1/2 帧前缀；原 Source 使用真实重登录恢复失效传输，不重置 TransportFailed 伪造旧会话。

本项尚未单独证明：外部写入造成旧 raw/同值隐藏版本后的本家族 TCP、旁角色外部变动后缓存见证、非上述父盒、嵌套子盒再次选择、宠物/成长/活动/随机礼包。共享提交器既有其它家族证据不计入本项新增证明。

## 冻结输入与重放

- 原 Source 主输入 SHA256：`06432c1c9dd4e6358c4f87717989d9a0f75ad5183576644ac926f2e6face9358`。
- 配套 `.plan.json` SHA256：`c8f638c58674cbee671456ab181aec9a536abba488551261e76406499847fb9b`。
- 私有日志、完整 Source 输入、合成配置仅保留本机私有目录，不提交或上传。
- `tools/local-parity/gold-contract.ps1 -Suite selection-gift-fd72 -Plan` 默认只列计划。
- 执行可加 `-Execute -AdminDefaultsFile <仅五键管理配置> -CargoTargetDir <独立target>`；固定 fd72 离线源，独立 localhost:33360 库与用户，核 UUID 后只清理本轮创建资源。
- 已核原 DLL 可通过 `-CSharpReferenceAssembly <固定原DLL>` 加速；其 SHA256 固定为 `05146a9e9e767a53fef809ceb43fafd24a27571b5d8a7da7b7d789a6decf98df`。重放用 `-ReuseSourceConfiguration <私有synthetic-replay.json>`，仍核主输入、配套规划输入及所有原断言，不重复生成 Source。
- 定向 CI：`.github/workflows/rust-native-selection-gift-fd72.yml`，精确触发分支 `feat/prd-selection-gift-candidate-20261230`；固定原源码 fresh build，运行三条 exact。

共享改动只把 `dark_remodel` 的原 PreviewGift 块、提交/当前 ID 采用结果抽成 helper；35 盒原 API、资格、失败与发布次序保留。Root 整合时应复用既有固定 Source 输入回归受影响 F121 Native 专项，毋须重建原 Source70。
