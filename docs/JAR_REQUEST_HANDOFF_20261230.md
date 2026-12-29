# fd72 四契约道具与经典袖珍罐

Rust起点0c7004e30f4f72874cc4ded2f1fea9183d69b74a（dev/#390）。固定源fd72e69992bcdf9cf46257469944832420df8a28。C1787候选均另树冻结，本项不混入其交付。

## 两个独立入口与边界

- FD72差异8/F116：C44原UseStackable解析之后，实际背包物品31/44/2660409/10000388进入ActivateJarContractAsync（BagProtectionAndRewards.cs95）和UseJarContract37。只准Town、原位置/锁/唯一库存；四原规则服务类型22/27/84/97、均259200秒，一次扣一份，max(now,原到期)+259200 checked延长。PrepareBagRemoval→WithInventory→CommitPremiumGift，角色与PremiumExpirations同一次SaveFile，**不调用DropMissingSwitchItems**。成功ACK44→CraftChanges→PremiumContracts；专用拒绝Fail20+detail/short文字，compact外层锁拒绝仍只有原失败包。原实例字段不充当随机种子或持久实例权限。
- FD72差异9/R009的C1956（不把它算作活动615的A073已完成）：Jar490711015、event2636、本人Town+普通特殊本/团本限制及VisibleTogether2636。原body20字节：13字节prefix、mode0/1、slotU16、jarU32；扣1/10只，每只grade→goods→grade-items三次原权重抽取。ClassicBeforeReply在上一结果发出前拒绝；合法相同body在结果后仍可再消费，不按body去重。
- 每份奖励整份优先TryPlaceJarReward，失败仅回滚该份草案、整份邮件。原类别65/121/289及宠物/装扮/共享石/符文/护石排除保留，四契约例外保留。FestivalOperationAsync把费用/角色、邮件、LastClassic（Character/Revision/Draws/MailIds/BagRewards）同次CommitAuctionChange。MailIds.Length+BagRewards=Draws.Length*2，提醒按实际待领MailIds，只读提醒不再抽奖。

## 真实原数据已取得，未冒充请求交付

独立.NET10工具引用已编译原fd72 DLL（SHA256 fd27c3c166af4068ee899009ab6e31ba0c367eacc70bfc1cdc70fa79e881e806），未重编FreshRoot、未建账号/数据库。实际取四契约范围、堆叠、原Pet定义检查、四扩展阶段允许位置与checked续期边界；全部四物品原PetKnown=false、无PetDefinition，类别65..120、cap2147483647、可堆叠。

经典原Goods17项，三个grade权重97500/1500/1000，grade子池30/16/2项；各权重总数均100000。53个不同奖励分别调用原TryPlaceJarReward的空包位置试放，四扩展阶段均取得真实输出，全部53在空包可放。此项不证明满包、活动资格、支付/邮件事务或实际随机请求通过。

原数据保存resources/native-entry/jar-request-catalog.json，SHA256 ba9020372ba8c2c91c1d802f26c0bd2db2ce03749cf44e239ae3e3486628056f。后续先实现C44专用jar_contract模块及实际Source/SQL/TCP，再独立classic_jar模块；保留原准入、奖池、失败与已提交前缀。共享game/lib接线只新增本功能段，避免覆盖并行功能。

后续补导原.NET10 byte字典键10项，当前资源SHA256为a81414645a23b138c73e3e6ac87a4b1ca6814f01dc3e6c967f5f82c67b7a4757。前零可接受，前+、空白、尾NUL、-0及溢出拒绝，和Int32 tint键不同；Native已有PremiumView的digits-only读取正确，本模块保留该资格并保持规范化字典插入顺序。

新增jar_contract::{read,plan,execute,publish}，仅四物品、list0/compact，识别其它分支返回None。服务保留旧raw/hidden凭据、一次原子SaveFile、不prune switch；发布采用后才懒ACK→CraftChanges→Premium/PC通知，错误反馈保留compact外层与专用处理器区别。实际cargo check及4项普通测试已通过，覆盖原四规则/四扩展阶段所有位置、checked期限边界、未改字段、重复旧库存、字典键与顺序；真实Source请求、Native SQL/TCP及生产game接线尚待本轮后续完成，不能以这些组件计作功能已验收。

首块6aee687189a4813e1c48f73c5ad66cba129bba71已实际执行完整Source64/Native SQL64、24次提交和纯4，全通过；私有summary在local-env/private-jar-runs/20261229163828909-cee4a94a/summary.json，清理true，source.json SHA256 70c1c63aa47942618adc8cdeee4434c70d401a651c0b8e19f398cd4a860a47b4。保持所有原角色StateJson/世界原串/账户/文档及顺序强断言，没有输入替换。

第二块新增真实game_jar_contract C44窄入口（不识别其它家族则原fallback继续）、current-ID saved采用与纯IO错误保留；Source另外四family32同socket步骤，第四family经原Commit加入3033×23，四个连续成功含compact/long无code/zero实例/完全移除，再重复/零code/错code/短包拒绝。Source与Native期望16次提交，Native每步完整原帧及全部SQL读回；此块提交时仅check/strict-clippy完成，整链结果待runner，不能提前计作通过。经典C1956仍未接入。

完整生产候选06eb38d8ca0950ac0d68cd4691f34c2bc86af59f已本地Source64/24提交、Source同连接32/16提交、Native SQL64/24、TCP32/16和纯4全绿。私有local-env/private-jar-runs/20261229164421477-eec9e3f7/source.json SHA256 c9d59238e2241537991d7fea4143cdaeed2056ccfd03d3f566377707ebcba5f9，summary清理true。首次TCP真对照暴露清空后compact code0被旧路由吞掉；06eb按原1563前置失败修复，原64/32断言全部保留并重跑通过。

runner新增SourceFixture/SourceFixtureSha256/SourceFixtureProducer三个必须同时匹配的复用输入，只复制完整原fixture字节，RUST_COMMIT取其原producer，summary RepoCommit仍记实际Native整合head，不读取或编译原Source。原TCP使用economy-test-only测试密码与aabbccddee95合成MAC，直接核原PBKDF2；不依赖synthetic proof秘密。本候选不含C1956交付。
