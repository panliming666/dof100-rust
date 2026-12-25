# 原版 C45 剧情路线普通格子请求与准备回执

此切片针对实际已接受的 `ActiveDungeonRoute`普通剧情路线，不是通用 C45 ≥2B、原教程路线、层切换/特殊副本/同图warp。仅离线请求形状与外部已明确观察的普通格实际移动准备ACK，不判断实际地图/门/怪/清图/奖励或发送 N29。

- C# current full56 commit345f269c `GameServer.SirocoQuestChain.cs` blob5adc907314eac9d05567153d87181796042cbcda L139–154：actual active route matching dungeon，CurrentPlayer+Dungeon，body 64/100且 byte10≤1；x/y为0/1，mode0非layer target，mode1同格下一层需真实当前room。其余字节保留，不能因合法语法推断目标或特殊路线。
- L197–239 原StoryDoor/FullClear/其他实际玩法 gates，通过才变Map/Room或PhaseDungeonSelect，然后 `siroco-chain-move45` class1 ACK [1] 和实际动态N29。Rust仅接受实际观察同 role、same dungeon、非零当前任务及不同map、matching request target、明确当前ordinary story route、真实 beforeDungeon→afterDungeonSelect成功的64B mode0准备ACK，public facts不是授权或commit proof。100B/layer只解析不准备，同图warp及特殊路线拒绝；无通用回复/失败/实际发包。
- C# actual isolated MySQL [51731867659](https://github.com/panliming666/dof100/actions/runs/51731867659) job159922549806，`NativeQuestObjectWalletMySqlRegression/Program.cs` blob290dc81faf7bacc2d54647efacafbaf7e0f952e1 L131–133 exact 64B request[1,0,62zero]，原任务3425/dungeon61/76330→76331实际ACK first byte成功且Map到达、N29，真实日志 `siroco-chain-move45 body=1` + `siroco-chain-map29 body=89`。结合actual assertion及source builder可确定一字节 ACK01（**未打印原始完整hex**）；这不是3145低级剧情实际捕获。后续3145独立原版oracle需确认当前路线、真实metadata与房间权威。额外synthetic parser边界不等同actual gameplay验证。
