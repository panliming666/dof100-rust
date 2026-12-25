# 原版幽灵列车 Lv73 任务末层元数据

源 `quest-catalog.json` f83c616e 与 `past-quest-texts.json` 831b9408：任务3581、等级73、前置3580、地下城91、敌人70136×1。73为任务等级而非地下城编号。`epic-quest-layouts.json.gz` 91ea24f9 原 maze0、七个格层、raw boss70077、target0。`SirocoQuestChain.cs` b22cd251 的明确 Ghost Train 修正保留70077开场同格并指定70078为实际末层，源 CMT 标号2447/2448是原注释中的末层/末尾相关标识，纯目录不解释或执行动画脚本。

`epic-quest-rooms.json.gz` ef88fe9c 原base 70077是414；`Packets.ExtendedRooms.cs` d499f43c 先读原gzip再覆盖，故70078使用 `extended-quest-rooms.json` 304a7bcd 的三条实际覆盖记录415/416/418，而不误用原gzip两条。仅415在原敌人表，416 team0，415 team100，418 native index0；源未指定的team/index保持None，不虚构默认。源gzip CRC与长度已验证，未复制资产、动画或资源文件。这里只保存必要数字事实：既不是实况 actor 观察，也不启动剧情、事件、移动、死亡、结算或奖励。

测试 `cargo test -p dof100-domain --test native_ghost_train_metadata --locked`。无真实客户端摄像机或结算修复证据。
