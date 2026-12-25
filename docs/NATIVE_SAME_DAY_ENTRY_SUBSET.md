# Schema11 同日已知原版入场状态：三片实际权威读取

原版 C4 SelectBurst 的 N426（当前角色 second notices）、N715（当前账号 tutorial flags）、N36（真实角色疲劳）。C# 实际独立 MySQL [51716557836](https://github.com/panliming666/dof100/actions/runs/51716557836) job159872911173 两份普通入口 117 帧记录对应零基 idx6/9/13，消息体分别 00/00/00009c00000000000000。C# GameServer.cs SelectBurstAsync L746–764：实际登录 C4 之前与之后 daily refresh 不同阶段。Rust 首期只允许实际同日无变化，不将回拨 noop 或计划跨日刷新误认已提交。

- `project_same_day_native_entry_state_parts` 只从显式 NativeEntryPhasePlan 生成三个描述型准备消息体，复用已有 wire codecs。实际当前角色/账号/文档/版本权威由具体 repository 保证，公共纯函数本身不证明。
- `MysqlPinnedSkillRepository::observe_prepared_entry_subset` 调用已存在 schema11 actual `observe_selection_entry_phase`，在同一原版锁读核验 issued list、当前角色 NPL3/owner/world/roster、钱包、受支持 entry records、实际 Present shared doc。返回值保留原私有 sealed admission 与同一快照三个 body；严格同日 pre/post 不变。无二次角色读取、额外权威、写、刷新、旧库迁移或真实用户。
- 实际 schema11 NEA1/Realm policy 明确 Legacy launcher 和 RoomControl、账号flags，但**不实际保存 timed premium contracts**，不能据此准备N1755或凭空造PC领取状态。N19/N21/N2/N13等仍缺对应权威。无 C4 ACK/N124成功、Online/Selected/Town或发送接口，SQL没有实际在线独占lease；此不是完整入场。
- 现 schema11 contract/restart 实际测试新增两份 job9/10 同日原始消息体核对，角色后续真实变动仍取最新快照、错owner/repo/idx/clock/回拨/跨日/role或doc stale拒绝、实际 store 重启后相同状态与原世界/wallet断言。保留原fixture/权限/SQL及两个旧marker，追加两个新的 prepared subset marker。
