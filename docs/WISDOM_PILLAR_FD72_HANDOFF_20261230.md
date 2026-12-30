# fd72 智慧柱首组件交接（2026-12-30）

固定源 fd72e69992bcdf9cf46257469944832420df8a28；Rust 基线6fe43fe8。对应D-010/D-011/D-012中的四张原图柱与清房子步骤，尚非真实副本入口交付。

## 实际证据

- 原始FreshRoot.dll的四图元数据、原奖池/规则、12份原PrepareWisdom注入抽样、119份ClearedEnemyCount和48份完整GroundDeath正文实际导出。四图100000222/100000491/100000492/100000493，柱428/427/428/428，实际敌人数26/25/26/26，柱不在敌人集合。
- Source标记：`CSHARP_FD72_WISDOM_METADATA_PASS maps=4 plans=12 clears=119 ground=48 no-mysql=true`。
- Native exact：`actual_fd72_wisdom_maps_clear_counts_ground_and_publication_stages`，实际1/1通过；全119清房结果、48个携奖N38正文逐字节及每个GroundDrop比较，N1774发送后才初始化、N38发送前采用Granted/地面物品、发送后共同记账均单独断言。
- Native标记：`NATIVE_FD72_WISDOM_COMPONENT_PASS rooms=4 clears=119 ground=48 host=false`。
- Rust1.88 affected rustfmt、strict Clippy lib/test、git diff --check与Git Bash bash -n已实际通过。未执行MySQL/真实入场/完整Dispatch。
- guard其它阶段、本人、存活等矩阵依据固定源行静态建立；它们尚未运行原服务器完整C39夹具，勿当作真实派发对照通过。

## 生产边界

`wisdom_pillar::initialization`返回N1774和仅成功发送后采用的Run；`guard/grant`只处理柱，OtherActor必须交原普通逻辑。`grant`在一个携奖N38前采用GroundDrops和Granted，不加普通击杀数/经验/磨损，不额外发空死亡。共同C39仍须发零经验N37，再调用after_c39_packets。`clear_ready`仅智慧部分判断，不直接发结算或持久化碎片。

Run目前是未路由组件输入，并未增加第二套实际Session权威。实际宿主集成时需将字段放进唯一RoomRuntime/Session，并按源C16清理和C45时序采用。

## 继续开发

1. 原资格Level96/difficulty0或1/疲劳及票券或石头真实扣费；原C16冻结随机奖励计划、选原四图boss、首次N1774不置Initialized。
2. 原C37/45合法移房后N1774成功才Initialized，维持原N29次序。
3. C39真实普通怪至全清→柱单次携奖→共同N37→源清场，不制造额外击杀。
4. 显式C46按原entered ticks收据结算智慧碎片，同账号EpicPieces与角色收据同提交；直接C42只回城，不补奖。通用故事PendingClearOnExit不包含Wisdom，不外推其隐式46。重复/故障/重连保持源边界。
5. C43标准GroundDrop复用account负责的fd72 stale guard，不覆盖其OrdinaryCommandContext/card wrapper hunk。

## 精确专项

`.github/workflows/rust-native-wisdom-pillar-fd72.yml`仅精确本分支/候选分支。脚本`tools/csharp-wisdom-pillar-oracle/ci-component.sh`重建固定Source并导出真实元数据，再跑Native exact；全部fixture/日志私有，仅PASS/类别公开。全metadata数据强比仅排除不同平台构建DLL的AssemblySha256字段。

## 入场奖励计算增量（组件）

`wisdom_pillar::rewards::prepare`复用宿主可信LootRandom及原固定Rules/Pools，支持原宝戒/双倍药剂、GM Epic/Mythic比例，抽样调用的每个bound/顺序和最终奖励顺序均与原public PrepareWisdom比较。192份原Source样本涵盖两难度、两宝戒值、两药剂倍率、四组GM比例和六种注入抽样；36份条件二项式边界输入以原double位模式传递，避免JSON十进制读取改变接近1的roll。实际Source192/36与Native2 tests通过，原12计划亦通过。没有替换Random.Shared，没有将Source奖励输出用作生产输入，也不宣称两实现的独立随机位序列一致。生产入口仍待真实C16/SQL与网络证明；本增量只供该入口冻结原分布计划。

## 已验证的入口服务 milestone（host=false）

新增 `entry.rs`：原四种普通智慧石/票券、周签到/花篮/Neo开关与原扣费优先级的计划；疲劳、9000自动任务、入场后43包渲染。新增 `session.rs`：检查与奖励冻结、C16独立world保存、保留旧Selected的精确CAS、只在保存成功后采用新角色、N14前缀后才选择boss/建立run、逐包发布。这里只验证默认运营、普通96级旧角色、两难度、36普通智慧石的实际服务输入；其余成本/资格组合尚待专门Source对照，不称全部入场功能完成。

- Source实际C4/1715/35/C36到78/0，再C16扣18石和8疲劳、C37/C45、原所有敌人、柱仅一个携奖N38/N37/N31、重复静默、难度0显式C46后退场及难度1直接C42，两条完整Source链已过。后者实际只有回城9包、world revision零增量、没有1140或碎片结算；Source2原测试只断言到Town，此处依据逐包/SQL复核收窄旧文字，不增加原测试事实。Native目前只对其中入场段逐原StateJson及86包做组件对照，不将源端后半链当作Native完成。
- Native SQL14实际通过：两难度各成功一次、N14/N9/ACK16/N1774/N29发布中断，以及真实world更新trigger拒绝，整个Source durable image/Selected与完整非随机包正文严格比较。生产可信RNG独立抽样，不比较不同实现的随机位序列；N1774两字节按原合法集合单独核，其余完整正文保留。
- 原版抛IOException流实际6份（失败索引0/1/2/39/40/41）与Native SQL6逐项对照：N14失败虽已扣费但仍Town/map0/无run；后续失败为DungeonSelect；PendingRoom只在N29参数求值时采用，RoomLoad只在N29成功后采用；所有失败的真实SQL、旧角色、Backpack/MaterialRunPaid/PetFatiguePaid/EnteredTicks与包前缀保留。初步实现中提前采用这两个值的问题已依原Source6修正。
- `RoomRuntime.wisdom`是唯一连接局部字段，`serde(skip)`，源持久存档和外部JSON不产生有效运行态。当前milestone无game接线、无Native TCP验收。
- `cargo check --tests`已在含同一新增字段的ad4组合树实际通过；库/受影响专项 strict Clippy、affected rustfmt和两份脚本bash -n通过。未跑全量功能。

### 精确复验

`tools/local-parity/wisdom-source.ps1`默认Plan；`-Execute -Native`运行Source2+Native86/SQL14；`-Execute -Publication -Native`运行Source6+Native SQL6。只接受本轮独立33360实例，经UUID检查后创建随机`dnf100_wisdom_(source|rust)_<23位时间>`及`cn100_wisdom_<12位随机>`，仅清理本轮资源。共享FreshRoot锁按有界等待取得，Source后立即释放；独立target为`local-env/target-wisdom-pillar`。

.NET参数必须给 `-CSharpReferenceAssembly` 指向已固定fd72原FreshRoot.dll；原DLL SHA `fd27c3c166af4068ee899009ab6e31ba0c367eacc70bfc1cdc70fa79e881e806`。无需synthetic proof/MAC秘密：该阶段只有原内存派发与Native SQL服务，没有Native认证/TCP。SQL手动复用输入时：`CSHARP_WISDOM_FLOW_JSON`、`RUST_WISDOM_DATABASE`（隔离rust前缀）、`RUST_WISDOM_SQL_USER`（上述随机前缀）、`RUST_AUTH_TEST_PASSWORD`。Source文件内的RustCommit是生成者事实，不据当前候选改写它。

精确测试：`wisdom_entry::actual_fd72_wisdom_paid_entry_state_and_complete_packets`、`wisdom_entry_sql::actual_fd72_wisdom_entry_sql_and_publication_prefixes`、`wisdom_entry_io::actual_fd72_wisdom_entry_original_send_failures_and_volatile_stages`，均ignored，仅显式带原Source环境执行。新 `.github/workflows/rust-native-wisdom-entry-fd72.yml` 固定源、Rust1.88、固定MySQL映像，Source2/6和Native86/14/6私有执行。分支为`feat/prd-wisdom-entry-candidate-20261230`；脚本`ci-entry.sh`已bash -n，尚待主控远端执行。

下一独立树继续真正game_wisdom C16/37/45/39/46/42及Native TCP，不将本服务milestone合并表述成可完整进图/通关。
