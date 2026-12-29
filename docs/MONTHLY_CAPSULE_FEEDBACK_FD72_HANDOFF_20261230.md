# 黄金成长胶囊失败反馈

本项只实现新版差异第7项中的490710140拒绝反馈。源固定fd72e69992bcdf9cf46257469944832420df8a28，Rust基线已整合dev7cd58db49935484537b57043ff58e02a00211413。旧68/c1专项及其pin保持原样；本项不计作完整黄金成长胶囊升95服务交付。

## 原始规则与生产入口

- `GameServer.cs:1562..1656`：实际C44先适配10字节短格式，再读旧Selected的有效库存。短格式锁定、短格式物品编号0、错列表、空槽、编号不匹配、重复槽、短包等在较早层只发失败ACK。月份过期道具已被GetInventory隐藏，同样只ACK。
- `CharStore.MonthlyCashItems.cs:87..103`：实际月道具服务验证等级、原背包格资格、PrepareBagRemoval、月份和升95所需经验。拒绝不保存、不扣物。
- 同文件`:117..135`：必须有before且仍是CurrentPlayer才追加提示。文字优先级是`Level>85`、非38/1、最后锁/期限通用原因。失败ACK44在先，随后长、短两条N488，不能把提示放在早期格式拒绝之前。
- 新`monthly_capsule_feedback::rejected`仅处理明确证明必然拒绝的输入，返回原完整失败包。可成功的等级提升返回None，沿原后续路由处理；Source另有真实成功对照，避免把合法成功伪造成失败。490710150/153、月道具完整成功提交、过期后清理业务及特殊副本入口不纳入本交付。
- `game.rs`在C44四契约识别之后调用，输入为`command_selected_view`，保持旧逻辑Selected。原当前本人、Phase、Town/Area和时钟直接传递。此路径不读fresh row代替Selected，不保存、不刷新任何角色缓存、不改变原其它C44处理；发送逐帧使用原writer，发送错误沿既有传输路径终止。

## 已执行证据

1. 原Source21 + Native21完整包字节对照：13条有双提示、7条只ACK、1条真正升95成功且Native不拦截。覆盖等级/地点文字优先级、非Town、三种锁的键存在规则、短格式前置锁、编号0两格式区别、错列表/编号/空槽/短包、旧月份隐藏、快捷栏和超有效背包容量。每个拒绝核全世界、账户、物理角色和文档无变化。
2. 实际HTTP登录→585→8→C637屏障→C4/7→C44完整Source17命令，与真实NativeTCP17逐帧/全持久状态对照：10次使用拒绝、6次双提示、529完整帧。包含正共享材料池、等级86长/短请求、重复、通配编号、坏包、锁定主副角、C7重选后重复及过期隐藏。全部失败输入均无SQL变化、无Selected或同户缓存变化；未知字段保留。完整C4/7帧和重选没有裁剪。
3. Rust1.88独立target的两测试strict Clippy通过。两轮隔离MySQL/schema/user全部正常清理；Source锁已释放。

## 重放接口

- `monthly_capsule_feedback` exact `actual_fd72_monthly_capsule_failure_feedback_matches_source`，环境`CSHARP_CAPSULE_FEEDBACK_SOURCE_JSON`。标记`NATIVE_MONTHLY_CAPSULE_FEEDBACK_PASS cases=21 handled=20 feedback=13 successControls=1`。
- `monthly_capsule_feedback_tcp` exact `actual_fd72_monthly_capsule_rejections_full_login_and_reselect_tcp`，环境`CSHARP_CAPSULE_FEEDBACK_NETWORK_JSON`、`RUST_CAPSULE_FEEDBACK_{ACCOUNT,SQL_USER,LOGIN_PASSWORD,MAC,TEST_DATABASE}`和`RUST_AUTH_TEST_PASSWORD`。标记`NATIVE_MONTHLY_CAPSULE_FEEDBACK_TCP_PASS commands=17 uses=10 feedback=6 frames=529`。
- 专用CI `.github/workflows/rust-native-monthly-capsule-feedback-fd72.yml`，精确触发分支`feat/prd-monthly-capsule-feedback-candidate-20261230`。新鲜Source21/17与两项exact分开数据库，不复用旧pin。
- 本地共享runner`tools/local-parity/gold-contract.ps1`在独立runner分支新增`monthly-capsule-feedback-fd72`和`monthly-capsule-network-fd72`；仍默认Plan、离线固定NuGet、独立实例UUID验证及私有日志。可通过`-ReuseSourceConfiguration`仅重放Native，无需重复编译Source。runner提交b7c524749→a9e62b282建立在原4afb6a7060d59b522c0af496aa0c2dcdf3a115f5上。

私有组件fixture：`local-env/private-monthly-capsule-feedback-fd72-runs/20261229190043786-f1df16ff/monthly-capsule-feedback-fd72/source.json`，SHA256 `88514339117a6779b418c1510e0ef17d59fbe8f8629fa407463f566e7f9a5272`。

私有网络fixture：`local-env/private-monthly-capsule-network-fd72-runs/20261229190514938-e7ed2676/monthly-capsule-network-fd72/source.json`，SHA256 `4dbbb12b167addcafa9b2d8825efaca6e7834b1692e17378668af363477814ab`。

两份fixture旁均有已验证`synthetic-replay.json`，各run根有passed的`summary.json`。fixture、随机测试凭据与原始状态不提交Git。

## 未覆盖

现有新模块不是月道具成功服务：库存可用、等级1..85、38/1且所有资格满足的原成功控制明确返回None。stale Selected导致原提交失败、故障注入提交失败及月界恰跨越引发的失败，尚未在本只读失败计划认定为必然拒绝；保留给原完整服务阶段。特有Grief/Grave/Miang活动的更早C44守卫不由本专项宣称覆盖。断线发送前缀没有新增独立原Source故障夹具，零写和顺序已在实际成功传输及重复/重选链证明。
