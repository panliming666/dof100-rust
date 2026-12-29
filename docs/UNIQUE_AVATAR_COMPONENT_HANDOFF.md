> 当前状态：C1787生产路由、原子保存、真实TCP、正池旧锁恢复以及最终字典读取边界均已接入并本地验证，最新dev整合与确切范围见[最终整合审查](UNIQUE_AVATAR_INTEGRATION_REVIEW.md)。以下章节按开发时间保留历史状态；早期“待执行”不代表当前候选仍未实现。F-144旧68 C99证据与本块fd72 C1787分开记账，不新增叶计数或声称整卡完成。
# C1787 神器装扮三模式：目录与原组件

Rust 起点 `0ce345905ab950b26084f4206e94fe62891b7095`，独立树 `resume-unique-avatar-20261229`。本块为 PRD F-144 外观合成的新增 c1 子行为组件，不代表 C1787 生产请求、消费、SQL或TCP已经交付。

## 第二块：真实变更计划与待执行的 fd72 Store 对照

`unique_avatar::plan(globals,row,body,roll,now,&mut LootRandom)` 完成三模式的脱离存储变更计划。保持原读取顺序、原六字段时装记录、完整染色四字段、原非零染色颜色范围、旧能力值、锁、位置、期限、玄晶消费、失败奖励、分栏与容量、账号周期规范化及能量。不在纯计划中提前采用或写入。

实际 `cargo check`、严格 Clippy 通过，`--test unique_avatar` 普通5项通过。新 `actual_fd72_unique_avatar_detached_plan_matches_store` 和 `tools/local-parity/unique-avatar-plan.ps1` 为待执行候选：原 fd72 `UpgradeAvatar`，16职业三模式96有效输入，25边界（含真实SQL触发器与原串CAS），预期121例/98保存/32随机失败奖励。只保存一笔角色+世界，失败不得改变任一权威。runner 默认Plan；Execute只建本轮独立 Source schema/user，核UUID及清理，不声称 Native SQL 或生产TCP通过。

Source 成功写时间前后必须同一可信UTC秒，遇跨秒严格失败、重新运行独立夹具；不替换原系统时间。随机失败的纯计划对照从原结果证明其位于独立枚举的原奖励支持集合，再比较全部角色/账号/世界字段，既不重放完整输出也不声称原密码学随机序列相等。生产随机源、实际保存适配、宿主响应与真实TCP仍是后续交付项。

必须注意：`CommitTeamAndCharacter` 实际调用 `CommitCharacterState`，因此成功保存要执行原 switch prune、Cera与固定材料保存准备和精确 Selected 原串CAS；它不是裸 `SaveRosterRow`。源返回逻辑角色与SQL物理记录仍应按原真实返回点区分。

上述 Source/纯计划在冻结 `1eb82752a62f1277390a4bdd9d1e8e0927894a42` 已真实全部通过：Source121/98提交/32随机失败奖励、Native121全部角色/账号/世界字段、普通5及严格Clippy。runner退出0，独立资源清理true，共享FreshRoot锁释放。先修复夹具SQL实际列名 `character_id`、真实UTC秒边界，再将通过标记独立成行；所有原业务断言保留。

## 第三块：生产保存与懒发布候选

新增 `unique_avatar::{execute,execute_with_random,publish}`，`store/selection.rs::save_native_unique_avatar_stage`，`game_unique_avatar.rs` 及 game.rs 单独1787段。先读取原角色资格与消费草案，再读当前账号能量；生产入口内置可信系统随机源，客户端不传随机数。原CurrentPlayer/Town/特殊本/团本条件前不抽取；合法上下文中的坏body和保底模式都仍抽原第一次10000范围随机数。

保存检查旧逻辑角色的精确物理CAS与旧fixed revision，成功执行原switch prune和无Cera增量的缺钱包准备，角色与账号在同一world CAS。采用只更新当前角色的physical Selected、当前名册项及其隐藏令牌；失败/重复不刷新siblings或令牌。发布在采用后懒执行ACK1787、N1929、N13-main、N13-avatar、单条N488。普通频道外的特殊本/团本仍沿宿主既有未准入边界，没有新增授权。

该新增生产候选已cargo check/严格Clippy；扩展runner的Native真库121及发送中断490为待测，Source输出扩展只读完整SQL快照供其比对。此处尚无真实生产TCP通过声明。旧metadata、原121计划断言和旧Aura测试均保持。

冻结 `d18659346a2c4d71062649f7a7329c2085c25edc` 加 test-only 有界锁排队 `06f14bdfe` 已本地全过：Source121、NativePlan121、NativeSQL121/98保存、490个发布故障；旧角色原StateJson、世界原插入顺序、revision、所有文档断言保留。runner退出0，清理true，Source锁释放。

## 第四块：真实保底模式网络链候选

独立树 `resume-unique-avatar-network-20261229`，起点d186，合入等价锁排队e8ae。`NativeUniqueAvatarNetworkOracle` 取原fd72完整 `DispatchTestSerializedAsync`：四职业0/9/10/15，实际预热C4/C7后的受控Arad输入，C1787保底成功/重复、同角C4、C19穿戴产物/重复、C7/C4重选、坏C1787、重选后重复、C1929静默，40步骤。职业15通过真实Commit加入3033×23，SQL剥离与逻辑池仍按原源权威。

新增真实TCP候选 exact `actual_fd72_unique_avatar_guaranteed_tcp_chain`。28个非C4/C7命令批次全帧比较，C4保留原全部持久状态及完整时装N13比较、C7真实ACK和全部持久状态；本专项不代替现有完整C4/C7包级套件。三模式/随机失败仍由上块121例原Store+完整Native真库、原2048奖励抽样及全部权重边界证明，不据保底TCP声称两种概率模式逐次密码学随机相等。

额外源目录512种产品组合与原选项全部通过现有Native模型穿戴unit（无新增放行）；严格Clippy通过。新增NetworkSource和TCP待真实执行，保留原121/490全部断言，当前尚无该40步骤成功声明。

冻结03a440f3117cff59ef8742c0ee0cf09342c62b3e已实际全runner退出0：Source121+FullDispatch40、NativePlan121/SQL121/98保存/490发送中断、pure5+lib3、真实TCP4family40及28非C4/C7批次全帧。正3033池main13曾因误传逻辑角色二次投影导致EOF，03a改用物理角色后全部原断言通过。私有summary位于local-env/private-unique-runs/20261229152600863-9a012358，清理true；原Source文件SHA256为2743a3f8ae25c4cc8fba77616076dc56059483aec5346621ebf88103d57cb675。

## 第五块：fd72保护恢复及源发送故障候选

`SendItemMain13Async` 的实际fd72依赖还包括main13后、avatar13前的保护恢复。复用唯一 `bag_protection_replay::replay`（来自e3a324fa，等价本树70b799ffa），只注册只读组件；未注册267/268/705/706编辑入口。保留原family/key插入顺序、别名、值忽略、lazy错误和发送前缀。

新增 `NativeUniqueAvatarPublicationOracle` 七个真实完整Dispatch案例：五个原发送边界IO，main getter异常保留ACK+能量前缀，一个旧锁含空值/别名/顺序及尾NUL键的完整恢复。旧记录通过原Commit及ApplyTicketRow在实际C4后引入，未新增活动或账号资格。独立pure ushort.TryParse输入也输出供共享reader核对；不猜尾NUL语义。新增 `actual_fd72_unique_avatar_source_publication_faults` 待实际执行，旧121/40/490断言保持。此段是候选说明，不代表七例已通过。

## 来源与 fd72 继承

最初固定 Source 为 `c1a8d2be81b08db83ca07f8595bc9188253f1f09`。开发期间源 dev 推进至 `fd72e69992bcdf9cf46257469944832420df8a28`，新树为 `csharp-fd72-20261229`。已实际核对 git diff：UniqueAvatar.cs、UniqueAvatarRules.cs、AvatarOptionRules.cs、AvatarCraftCatalog及其生成表、AvatarServices及其生成表、CharStore.Bag.cs、CharStore.Adventure.cs 均无变化。CharStore.CategoryRange 的新增 MythLight 特例不涉及玄晶或这41种失败奖励；实际入口后续以 fd72 运行并另记证据。

下列目录和原随机奖励抽样明确来自 c1，而不是声称 fd72 已实测。新 CloneVisual/AvatarShowcase/SelectBurst.RepairMythLight 留在独立队列，本块不实现或放开它们。

通过原函数/原数据取得512个产品组合、336个不同产品ID、3270个有效稀有输入、17523条高级材料范围（71726件且原GiftSlot检查不符为0）、256个第二季原白名单ID、42条腰带职业掩码、40个徽章、41种失败奖励的堆叠和分栏、各扩展阶段真实玄晶位置。输出未读取PVF、未实例化账号或数据库、未替换原随机源。

- 原导出文件 SHA256：`4b81773e08b55169571cec20ddadb164bd6825280cb19f6cb60fb833b0b53ad4`，producer `5e2fe0116d2e35e2c2300bc6082e51e0beff183e`。
- 生产只读目录移除随机观测样本及外层producer，附原始出处；派生字节 SHA256：`866408d60f9e96d4c030cce94234f71955f6ffdc4857fb47378d3c8bc60574fa`。保留其他全部字段并由 Native fresh文件exact比较。
- 原 Reward 实际调用2048次，仅证明观察值处于原合法奖池；不宣称与Rust隐藏RNG序列相同。精确权重来自未改动的原 Reward 分支，Native在全部10000个amount roll及40徽章上验证其边界。

## 本块组件及不能提前外推的规则

`unique_avatar::Request::parse` 保留13个不解释的前导字节，读取8个signed int；严格45B、所有4槽位先验-1..479、mode1材料必须-1、mode1/2两输入不得同槽。mode2在原范围校验之后将target替换为first，不能因它随后忽略target而放过坏target。材料数量分别为1/0/12。

`Catalog` 提供原产品/选项、季、稀有输入、高级输入分栏、玄晶位置与失败奖励。高级两材料不要求与目标或彼此同部位，原已有ability也不再次验证。季判断只是原白名单谓词，不能替代实际库存资格。玄晶本来在材料栏121..176，源PalaceSource同时接受旧快捷3..8与消耗栏65..(96+扩展)；组件只提供位置谓词，锁、唯一实例、库存数量、周期等仍须原入口逐项检查。

`transition` 保留gauge0..4与roll0..9999前置，普通两模式在gauge4使用10%、其余5%；失败的满能量重置0。mode2保证成功但保留原gauge，包括4，仍保留原roll范围检查。失败奖励mode0为玄晶碎片5/6/7/8/9/10，权重5000/2500/1500/200/300/500；mode1为原40徽章之一及数量3/4/5/6，权重4000/3000/2000/1000。mode0不读取无用的徽章索引，mode2不会进入失败奖池。

后续实际计划须按 UniqueAvatar.cs 原顺序检查：永久且Count1、可用稀有/高级实例、封锁/染色身份、全局非空avatar_emblems/avatar_sockets拒绝、目标季及职业产品与真实选项、玄晶清理、账号gauge、随机分支和失败奖励真实背包容量。CommitTeamAndCharacter 实际仍调用 CommitCharacterState，因此保留原switch prune、固定池投影与CAS以及账号/角色同次保存，不能误走裸SaveRosterRow。模式0/1成功保留并更新目标染色身份；模式2移除两稀有及其染色。旧未知字段按原各writer行为保留。

## 已执行范围

独立 `local-env/target-unique-avatar`、Rust1.88、离线锁定依赖、并行2、debug0；严格Clippy通过。请求/150000个gauge-roll组合纯测试2、目录/全部奖励边界纯测试2通过；实际导出文件 Native exact1通过，逐字段比较完整目录并核2048原观察值。

```text
cargo test --manifest-path apps/native-host/Cargo.toml --lib unique_avatar::tests --locked --offline -- --nocapture
cargo test --manifest-path apps/native-host/Cargo.toml --test unique_avatar --locked --offline -- --nocapture
cargo test --manifest-path apps/native-host/Cargo.toml --test unique_avatar --locked --offline actual_csharp_unique_avatar_catalog_and_reward_envelope -- --ignored --exact --nocapture
```

最后一个目标使用 `CSHARP_UNIQUE_AVATAR_METADATA_JSON` 指向上述原始导出文件。它核对原始SHA/producer，不以当前新模块head冒充旧metadata生产提交。

生产路由、真实 fd72 Store 转换、world/role触发器、失败奖励容量/锁/周期、包与时间及失败发布、三模式真实TCP尚未执行。正在同一独立任务继续实现，不把组件证据推进为整功能通过。
