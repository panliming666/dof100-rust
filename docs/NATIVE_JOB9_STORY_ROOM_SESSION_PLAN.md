# 原版3145 已付费角色 C37/C45 会话计划（描述型）

原C# GameServer.cs6b604b0 L4946–5051 C37进入 Dungeon、确认PendingRoom/LoadedRooms；链路 GameServer.SirocoQuestChain.cs5adc9073 L139–239 C45检查真实当前角色、64/100长度及mode、原门，再切 DungeonSelect/await C37。实际158 oracle观测六房首次 C37和五C45，不单独证明其原数据库每次无写；该 Rust 闭域不改变持久角色/疲劳/世界版号。

C37也调用 NoteEliteDeployment（AdventureElite e6041138 DGN3 group0）、team/perks、自动修理、待剧情对象。C45后存在 EventFatigue、FestivalTime、SyncAdventure 定期/跨日/活动/共享文档回调。仅真实独立确认本次所有不支持副作用均已知未激活、同日、正确普通角色、无死亡/结算时允许只读计划；任一未知拒绝。不能根据未观测的默认值推无活动。C45复用已实测原版普通64字节 cell parser，100字节/layer未支持。

本 helper 从当前 NPQ2/NER2 描述型数据及完整版本epoch准备：realm owner role/entry/world/stage/roster/wallet/account flags/material/shared doc 版号和日锚。未知账号材料版号拒绝；每一步真实当前必须逐值对应。仅更新会话内 map/visit/loaded/观察revision；无 raw C39、实际选角、网络、ACK、SQL或发放。未来 concrete repository 必须在其同一真实 C16 COMMIT 成功时创建私有 repo-bound session token，并在每次事件真实锁内对比完整当前角色/账号/材料/文档内容（不仅版号），读完成功才更新内存。绝不从公开本计划、解码旧payload或重启恢复发行实际token。

独立测试覆盖匹配C37/C45/revisit，以及未知材料或副作用、旧scope、错误模式/门/坐标，不宣称完整战斗或原版所有变体。当前待实际CI验证。
