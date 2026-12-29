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
4. C42只按原entered ticks收据结算智慧碎片，同账号EpicPieces与角色收据同提交；重复/故障/重连保持源边界。
5. C43标准GroundDrop复用account负责的fd72 stale guard，不覆盖其OrdinaryCommandContext/card wrapper hunk。

## 精确专项

`.github/workflows/rust-native-wisdom-pillar-fd72.yml`仅精确本分支/候选分支。脚本`tools/csharp-wisdom-pillar-oracle/ci-component.sh`重建固定Source并导出真实元数据，再跑Native exact；全部fixture/日志私有，仅PASS/类别公开。全metadata数据强比仅排除不同平台构建DLL的AssemblySha256字段。

## 入场奖励计算增量（组件）

`wisdom_pillar::rewards::prepare`复用宿主可信LootRandom及原固定Rules/Pools，支持原宝戒/双倍药剂、GM Epic/Mythic比例，抽样调用的每个bound/顺序和最终奖励顺序均与原public PrepareWisdom比较。192份原Source样本涵盖两难度、两宝戒值、两药剂倍率、四组GM比例和六种注入抽样；36份条件二项式边界输入以原double位模式传递，避免JSON十进制读取改变接近1的roll。实际Source192/36与Native2 tests通过，原12计划亦通过。没有替换Random.Shared，没有将Source奖励输出用作生产输入，也不宣称两实现的独立随机位序列一致。生产入口仍待真实C16/SQL与网络证明；本增量只供该入口冻结原分布计划。
