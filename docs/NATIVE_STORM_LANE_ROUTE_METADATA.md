# 风暴航路原版静态地图目录

来源：C# `2404d16840d358bdd96ecf2ec94fc3174b2da013` [StormLane.Pvf.cs](https://github.com/panliming666/dof100/blob/2404d16840d358bdd96ecf2ec94fc3174b2da013/100CN/02-%E5%BC%80%E5%8F%91%E6%BA%90%E7%A0%81/%E7%B2%BE%E7%81%B5%E7%9A%84%E8%AF%97%E6%AD%8C/src/FreshRoot/StormLane.Pvf.cs) blob f7a4966bfe456d2ecd7fec986c2b74622e7af823。只从原 `Routes` 字典独立抽取布局字段：WDM182、清图任务12172，144个精确DGN键（100000003及100000008–100000150）、864个房间位置、75个不同地图ID。当前源每布局6房且layer=false。重复地图在不同DGN坐标可以不同，例如100000097在DGN100000003为(3,1)，在100000018为(1,0)；最后12布局原Boss map100000218不是最后一房，不按顺序猜首领。

`storm_lane_source_layout(dungeon)` 只查询精确当前目录，未知返回None；`source_room(map)` 局限于所选布局；`storm_lane_source_layouts()` 返回有序静态目录。没有外版历史开放断言，不生成地图/怪物、移动、清图结算、真实角色、存档、网络或奖励。原源码另有场景及战斗门槛，本模块不实现。源数据只读取DGN布局，未读取PVF、未下载客户端资产。

测试独立源字段FNV64折叠值a4ed02887ff1d671；字段次序是按原字典顺序编码DGN、起点、Boss三个LE u32及每房map LE u32、x/y/layer u8。非密码学哈希，仅检测完整表搬运差错，另有明确错键、重复map跨布局、Boss不一定最后等独立样例。候选测试命令：

```sh
cargo test -p dof100-domain --test native_storm_lane_route_metadata --locked
```

提交前未运行该命令；由主分支联合本地验证，不能作为实机或实际入场证明。
