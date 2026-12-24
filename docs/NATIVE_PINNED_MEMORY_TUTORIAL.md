# 固定名称合成 Memory 原版普通教程结算

仅使用已实际提交的 pinned role 与现有单一 Memory realm 锁；没有第二仓储、名称转换、真实账号/网络/SQL、奖励或 C42/C46/C117 等 wire。完整固定名称 profile 明确指定，ASCII mode 的旧教程 API 不变。

`MemoryPinnedTutorialStart` 绑定 realm/profile/owner-selected character/expected role revision/current trusted run ID/ordinary dungeon。仓储从真实已提交 pinned role 读回 fresh profile，并复用实际 16 普通教程 routes 与 `NativeTutorialRun` 的可信装图/坐标/独立 actor 清除观察合同。仅合成宿主观察，不能把客户端自报当实际战斗结果。未结算不会写角色。

`NativePinnedMemoryTutorialSession` 封闭持有本仓储生命周期、完整 role before、原版 scope/run、私有 session token 与 pending completion；提交在原 writer lock 下 recheck pinned profile/realm/owner/character/current exact row/role revision，更新现有 live tutorial flag 与角色/世界版本各+1，不改变名字/raw key、初始 profile、历史 ledger、当前 live starter、native quests、点券、账号 roster 或 ID highwater；stage clone并检查替换行完全相同，再一次 publish。只有实际 `MemoryPinnedTutorialReceipt` 同 repo/token/session/scope 可规划一次原 town38 area0 x1677 y222 direction5 返回，不是 wire ACK/持久回执。

回归：16 actual synthetic routes、中文及非BMP名称 readback、原角色所有字段（含独立 live starter）不误改、完整钱包/名单/其他角色不变、未结算/错误run、owner、realm、profile、mode、scope rev、来源仓储及错误token拒绝，并发两个完成session仅一个 actual publish、重复返城拒绝、world overflow回滚、已有 birth proposal因世界版变化失效，下一正常 ID 不消耗多余值。旧 ASCII 回归与 NRB1 未修改；pinned NPB1 codec 只支持初始角色，后续在其 owner 线独立验证 post-tutorial reject。
