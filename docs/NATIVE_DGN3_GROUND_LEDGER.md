# 原版3145/DGN3 地面物品运行账本（纯候选）

源 GameServer.StoryDrops.cs e891eff3 L351–360：普通房间每条掉落 scene=2000+GroundDrops.Count，key=200000+scene；GameServer.DungeonRewards.cs2ad445e6 L23、50/116/127 显示拾取只可同当前map且记录仍保留，全局编号不重置。该闭域只允许独立可信首次死亡、明确 no-activity 普通原始roll；候选保存 exact source entry/map/actor/facts。由已付费的真实主机未来绑定 actual realm/run/role 后，才可用此描述型账本；公开 AdmissionObservation 或本候选不是选角、支付、击杀或store授权。

账本从首房未加载且无任何已观察死亡的纯来源开始；每次要求现有源 run 观察与**全部**历史map-local死亡（包括零掉落）精确匹配，原 current visit+loaded+actor/template 合法，roll实际 provenance一致。重复已观察死亡必须不提供新roll且不生成任何新记录。旧stamp/visit、不同realm/run、错actor、跳过历史死亡、未加载均拒绝。房间往返保留同一map内未拾取ground条目和全局key；没有拾取入口，也没有角色金币、材料、装备、N38、发奖或持久化。将来实际拾取必须按原来源 `pickup:{entryUtcTicks}:{key}` 的真实同角色原子资产交易和去重，不能从地面候选直接入包。

专项测试包括零掉落也有去重、重复无新roll、不同map全局编号和重访、旧visit/realm/角色来源及缺漏拒绝；全部28实际hostile最大合法tape共253条地面编号仅为确定性边界测试，不代表已观测真实随机结果。尚未实际CI。
