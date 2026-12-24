# 原版 C25 材料制作：可信应用服务

## 证据和资格

固定 C# 基线 `5cce93724c3d1761e6e1bc43b4e7c9c7a63d80e5`，RogerProduction.cs 的 AtProduction/PlanRogerProduct，LevelShops.Pvf.cs 的 NPC29 位置，NpcFavorCN.Pvf.cs 的 NPC59 位置，GameServer.TownResume.cs、TownResume.Pvf.cs 的地区访问规则，QuestCatalog.cs EffectiveCompleted 及 LevelStory.Pvf.cs SceneFlag。

- 当前可信选角归属与角色版本一致；Town、存活、普通 run=0、party=0、非 raid；职业 0..15。
- 罗杰位于 Town40/Area0 或 3；不额外臆造级别或任务门槛。
- 梅尔文位于 Town6/Area0；持久化等级至少63，必须已有完成任务3515的记录。原版 EffectiveCompleted 的额外场景/分支补全不产生3515，因此不把等级、活动任务或其他任务当作完成凭据。
- Rust 角色已有真实持久化等级、任务和版本；职业/会话位置尚未真实接线，必须由独立可信宿主提供与选角版本关联的显式投影，未知拒绝，不能从客户端请求解析自报身份或资格。合成回归中的任务目录仅为记录状态测试，不宣称原版3515具体步骤。

## 事务契约

- 用户意图仅配方号和 u16 数量；服务端持有库存目录。可信调用者与当前选角身份一致后 owner 限定 load；错误角色或旧版本拒绝。
- 原版31条配方及43个材料模板、未锁材料扣除、空槽复用、金币、数量等继续复用已验 C25 纯资产计划，不重复造逻辑。
- 单次 CAS 保存完整替换，包含所有未改动状态；成功回执必须匹配完整预期角色与递增版本，且区分本次产出与合并后栈总量。仓储不明确或返回不一致不返回成功回执，不重试，不把未知状态误报为回滚。
- 同一旧版本最多一项提交成功；已保存的新版本合法重复执行仍再次收费和扣料，符合原 C25 没有业务 nonce 的事实。
- 无 C25 网络 parser、客户端 ACK/N561、真实认证或真实宿主接入。无新 schema、无 MOD；新应用服务未单独验证实际 MySQL 执行。通用合成 Command 不增加任意发放通道。

## 回归

Dot 云 Rust 1.100.1 实际测试提交 `e1af814fb02fadd21fa9df8dd7927cff9a542889`：workspace 264/264（新增7项），fmt check、严格 Clippy、Release 和既有六个 CLI 自检全部通过。包含两种罗杰位置、梅尔文等级和完成状态边界、非法场景/身份、失败全状态不变、并发CAS与新版本重复、未知/虚假仓储返回不发回执、真实隔离 Unix 文件仓重开及写失败。实际客户端、真实宿主、MySQL C25事务不在本次验收。
