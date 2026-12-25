# 普通入场 N23 / N24 首次自身位置准备

仅原版已证明的普通频道 type22、Town38/area1/x450/y234/dir5、可信当前角色 ID 1…65535。未知、其他地点/频道及越界 ID 拒绝，不从出生状态推断，不进入城镇/在线/真实选角，不发包。一次构造生成同一观察下的两个准备消息体。

- C# oracle 提交 4fe29ced，`100CN/02-开发源码/精灵的诗歌/src/FreshRoot/Packets.cs` blob95d9ca89daff35a5d07bf647985a7ee5d35be17d L11782–11808：UserArea 13B，role u16 / town u32 / area u8 / x u16 / y u16 / dir u8 / 0；AreaUsersSelf 16B，town u32 / area u8 / count u16=1 / role u16 / x u16 / y u16 / dir u8 / 0 / 1。
- `GameServer.cs` TownBurstAsync L2197–2203 依次 N23、N24、（无队伍时）N9、N105、N2。首次 N24 仅 self 行；后续 TownAreaUsers/peers 完整在线名单另有实际权威，不能将此准备体理解为全部用户。
- 实际独立合成 MySQL C# [运行51716557836](https://github.com/panliming666/dof100/actions/runs/51716557836) job159872911173，job9/job10 两次 117 帧完整顺序中的 index31 N23、index32 N24，真实 gzip CRC/ISIZE 通过后读取原始 body。两份 N23/N24 literal 逐字节测试；另验证同角色位置、u16最后ID、错误观察拒绝。
- 不替代真正入场结算、共享文档、疲劳日、在线登记、N2 mode0/1 当前角色统计/技能等其他实际依赖。真实客户端未验。
