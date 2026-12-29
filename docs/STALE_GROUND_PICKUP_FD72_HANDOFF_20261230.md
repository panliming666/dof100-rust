# 已发布地面实例的迟到 C43

目标源fd72e69992bcdf9cf46257469944832420df8a28，Rust起始基线7cd58db49935484537b57043ff58e02a00211413，最终已整合dev3d8dd8acb854e29266116e426c5e92ca0add7671，保留新邮件冷读默认值。本项只实现新版差异第11项；智慧柱归另一独立候选，不在此提前开放新副本或新增拾取资格。

## 原源顺序

- `GameServer.cs:2568`：有Selected且不是CurrentPlayer时，完整派发先发Fail20并返回。因此账号失效的完整入口优先级不同于私有拾取helper。
- `GameServer.cs:5844..5895`：保留各专属活动入口、旧未知实例分支及固定教程金币分支。短包和未知实例不由本次新增guard消费。
- `GameServer.DungeonRewards.cs:29..37`：原专用币处理之后，只有已经在GroundDrops找到key，才检查Phase、Selected、Account和Map。fd72把原静默改成单条ACK43 Fail22，不改地面、Picked、Slot或任何资产。
- 新`stale_ground_pickup::rejected(runtime,selected,account,body)`只实现上述四条件；不新增Alive、TTL、装载、物品类别、期限、数量或收据资格。有效实例返回None，沿原拾取和原重复逻辑处理。

## 实际宿主接线

首次NativeTCP发现game普通match里的hook对Dungeon旧地图不可达：前面的`run_ordinary_card_dispatch`已消费C43，原组件输出空包。保留该实际失败记录，未减为允许静默。

修复在唯一卡牌外壳加入fd72 opt-in：`OrdinaryCommandContext.fd72_stale_ground_feedback`，旧factory默认false，两个历史测试literal显式false，保留旧68夹具和断言；Native宿主设true。原pre-auto先执行，再在Core43处调用同一只读guard，随后原title/rest/recovery/post-auto/mail/Adventure流程继续。该路径只发布同一份ACK，既不另建运行态，也不改Selected或世界。

game内另一个hook服务于外壳未接管的非Dungeon/未选路径；外壳接管时原continue使其不执行。该处先保留有Selected的CurrentPlayer Fail20，再执行同一guard。两路径互斥，已由Socket实际命中证明：跨房旧地图走卡牌Core43；回城、C7未选、重选回Town走fallback。其余C39/C43业务保持原处理。

## 已有实际证据

1. Source19 / Native19：先真实HTTP→585→8→C4→C36→C16→C37，再用原4字节C39请求发布真实N38金币实例，非注入GroundDrops。15条拒绝核全SQL世界版本/globals、账户、物理角色、文档及Selected/地面全量无变化；覆盖四种非Dungeon阶段、地图0/异图、无Selected、账号不符/空账号、带尾部请求和Picked实例迟到。2条完整派发账号失效保留前置Fail20，其余为Fail22。未知key/短包/有效拾取保持原分支。原合法重试实际提交，原同key复报零写。
2. Source真实过图网络：实际清原房→C45/C37邻房→原key拒绝→清邻房→C45/C37回原房→同key成功与重复→C42回Town→C7→C4。4个实际C43迟到请求全部单条Fail22，完整持久状态和全地面不变。没有改变源actor、掉率、疲劳或资格。
3. Native真实Socket执行相同合法流程。它用自身原RNG实际C39/N38发布的key和数量，未装入Source地面或Source掉落结果。4条迟到C43逐个比原完整失败包的class/opcode/长度/保留位/压缩位/整个body，验证本机完整CRC，并在C637完成屏障后确认无额外包。每条核完整Native SQL checkpoint逐值相同。返回原房后相同key准确入账原发布金币数量一次，复报完整SQL零变。C42/C7/C4后该同key继续原失败回执。
4. Rust1.88 strict Clippy覆盖两个新exact及两个因context字段需编译的历史测试；历史literal仍false，无改动原断言。

原RNG可能整房不出金币；Source和Native均只通过原C42→C36→C16→C37进行有界合法重进（最多24次），不改概率、不补实例、不重置资产/疲劳。此过程只是资格化已真实发布的实例；耗尽则失败。首个Source19前置曾误发ushort2B演员请求，已修正原C39 uint4B；另一次原RNG无金币亦保留失败记录，没有把它变成合成资格。

Source与Native使用各自真实RNG，因此本项不把C39随机结果、掉落数量、通道序号或完整C4前缀声称为跨语言逐字节对照。C43拒绝的整个业务包及无副作用逐项强比；序号随各自原随机流和C637屏障不同，校验其本地CRC。原C39经济与结算已有独立专项，本项没有替换它们。

## 复验

- `stale_ground_pickup` exact `actual_fd72_stale_ground_rejections_preserve_original_instance_and_assets`。环境`CSHARP_STALE_GROUND_SOURCE_JSON`。标记`NATIVE_STALE_GROUND_PASS cases=19 rejected=15 outer20=2 published=actual39 retry=original-instance`。
- `stale_ground_pickup_tcp` exact `actual_fd72_stale_ground_socket_preserves_and_retries_native_published_instance`。环境`CSHARP_STALE_GROUND_NETWORK_JSON`、`RUST_STALE_GROUND_{ACCOUNT,SQL_USER,LOGIN_PASSWORD,MAC,TEST_DATABASE}`、`RUST_AUTH_TEST_PASSWORD`。标记`NATIVE_STALE_GROUND_TCP_PASS rejected=4 retry=actual-room-return source-ground=actual39 native-ground=actual39`。
- 专用CI `rust-native-stale-ground-pickup-fd72.yml`，精确分支`feat/prd-stale-ground-pickup-candidate-20261230`。
- 本地共享runner两suite：`stale-ground-fd72` / `stale-ground-network-fd72`。在原4afb6a706之后，需要胶囊runner b7c524749→a9e62b282，再ca47f0a75→5e3fe2b3f。已验证私有synthetic-replay.json可跳过Source，仅新建隔离Native schema复验。

原Source19 fixture：`local-env/private-stale-ground-fd72-runs/20261229191959100-d4680261/stale-ground-fd72/source.json`，SHA256 `303d838f7cdd1a9d8fd3e03f349bcb63ba71493c491a1ecb86cd6afea226250b`。

原网络fixture：`local-env/private-stale-ground-network-fd72-runs/20261229192935676-e870fd78/stale-ground-network-fd72/source.json`，SHA256 `583206f9bd28faf7f3e74bb85a13c74578c61832b0a8ff1a3ee45761f2bc62dd`。同目录synthetic配置已验证；Native首次静默失败与修复后的passed run分别保留，原Source不重建。

## 范围

实际覆盖普通3已发布金币地面、跨房返回、回城/未选/重选。专属活动的更早分支、未知实例的原各模式差异、自动拾取、私有币来源票据、其它道具新增资格和智慧柱未在此声明宿主闭环；旧Source分支仍照原控制流。Native实际wrapper flag的新guard不涉及额外资格或资产提交。并发资产领取继续由原拾取收据/CAS管理，本项不新增事务，也未新增并发领取证据。
