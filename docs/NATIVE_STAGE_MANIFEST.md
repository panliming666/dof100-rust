# 原版入口的可选阶段 Manifest

本模块依赖 `content_stage` 基线 `1189bce` 的 86/90/95/100 等级及内容策略。默认100严格保留现有原版 gate 判定，阶段规则不放宽任何资格。当前原版 CN100 已知身份与历史发行阶段是不同的字段；本次没有86/90/95历史地图白名单，不从副本ID、等级或名称推断。

## 有证据的当前身份

- 普通教程：`native_tutorial::ordinary_tutorial(job)`（现源3c9a1a17）；准确job、DGN及原房间。
- 已建模剧情：`native_story::route`（0fccddb）、`native_story_full_clear::route`（4c4338d），完整 quest+DGN+maze 及 route中实际map；未知普通副本未扩大。
- 团本首图：`RaidMode::first_maps`（ee95d8e），精确 mode + first map，不包含未证后续切换；原入场roster、等级100、当日/周次数、门票等照旧。
- 普通多目标狩猎：`native_hunts::definition`（daf169e），精确任务+源目标副本/区域；未接入普通入口的2942、17004专用事务不自动启用。
- 普通赛丽亚商店：现 `SERIA_SHOP=15` 与 `SeriaOffer::lookup`（fb915ba）准确的15项现行商品；独立活动/未知物品不配置，不替代NPC/房间、价格、数量、槽、CAS等原交易条件。
- 通关目标：`native_clear_quests::definition`（f0af9ce），精确 quest+DGN；原难度、资格、父子顺序、真正结算与团本终态条件仍由原 owner 判定。

上述依赖固定同版C#原来源，例如 `StoryEntry.Pvf.cs`df76fc0、`RaidAdmission.cs`73ef64c、`RaidAdmission.Pvf.cs`b8d397a、`epic-quests-meta.json`f082f9c。它们提供当前目录及当前限制，不能证明内容首次开放于哪个历史版本。

## 配置合同与边界

`StageManifest::from_server_config` 接受由未来可信服务器加载的 typed rules（key+required_stage）。显式运营管理员选择的最低开放阶段意味着当前内容在此策略允许，**不是历史版本证据**。全量校验每条 key 的当前目录存在性、禁止任何重复（相同或冲突阶段）及未知 key。不接受客户端参数、未经审核的开放标记或单纯ID范围。默认空；没有配置时86/90/95全部未证内容闭锁，100继续原判定。

`admit(policy,key,original_allowed)` 对可信原 gate 与显式策略合取；`admit_room` 仅对已证真实路线房间继承该路线规则。任务、地图、团本可分别配置，不相互授权。未来 host 必须在实际进入/切房/击杀/结算等真实入口从同一个 server-owned manifest 取结果，并继续调用原权限；多项相关内容都需要相应 gate 通过。本模块不接实际路由、不解析外部配置文件、不重写原目录或默认玩法。100默认对未知 identity 也保持原判断，未增加任何原本不存在的允许条件。

测试命令（候选，待实际 CI，不是完成实测）：

```sh
cargo fmt --all -- --check
cargo test -p dof100-domain --test native_stage_manifest --locked
cargo clippy -p dof100-domain --test native_stage_manifest --locked -- -D warnings
```

覆盖已知/不匹配路线、未知/重复/冲突配置、三低段缺配置拒绝、显式运营阶段、100兼容、真实原Sirocco纯admission在86级拒绝即便规则设86、准确地图继承及错房拒绝。均纯内存合成合同；不创建玩家存档、不接网络/MySQL、无历史内容或真实客户端玩法宣称。
