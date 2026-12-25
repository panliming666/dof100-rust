# 原版赛丽亚普通购买阶段准入（已接可信交易服务）

- 当前原版商店号 15、NPC 2、Town38/Area1，已存在的 15 个原版 offer 保持原价格、支付资产、容量、锁、原生槽和数量规则。没有新增或重新定价的物品，未添加任何 86/90/95 年代归属清单。
- `StageManifest` 只接受当前真实已知 `StageContentKey::ShopOffer { shop, item }`，可信运营配置可以指定所需阶段；这不意味着历史版本已经考证。默认空清单，选择 86/90/95 时所有未配置项目拒绝，100 阶段按原规则。
- `Character::buy_seria_quantity_with_stage` 复用原普通房间、真实 offer 确认和同一完整购买原子候选。阶段拒绝发生在资产扣除及写入前。
- `Seria21Service::with_stage` 返回独立 `StagedSeria21Service`，固定可信策略和清单引用；C21 请求不包含阶段。原当前角色、owner、版本、Town、原生包/装备验证、CAS、提交后回执保持不变。未准入不保存、不发成功回执；不移除已有物品、任务或存档。
- 旧 `Character::buy_seria_quantity`、`Seria21Service::new`、独立 `SeriaShopService` 和旧存储 trait 入口只保留原 CN100 合同。当前还没有可信持久 realm stage 的完整低阶段 host 启动和真实客户端派发，不能将旧入口用于未来低阶段 host。后续需在实际 runtime 独占绑定同一权威阶段及配置，并为独立仓储调用提供等价显式阶段入口，不能称现有全部入口已支持旧阶段。
- 测试中临时阶段规则仅是合成运营配置示例，无实际配置变更或历史归属承诺。

验证入口：`cargo test -p dof100-server --test seria21`。新增测试使用现有真实 MemoryCharacterRepository 的提交和读回协议，覆盖空清单下三种低阶段全部 15 个已知 offer 拒写、显式合成配置与原始资格/CAS/锁合取、100 购买回执与旧入口完全一致。没有实际低阶段 MySQL 运行或客户端会话。
