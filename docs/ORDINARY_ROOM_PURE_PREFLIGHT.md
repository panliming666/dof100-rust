# 普通已注册房间的本地纯预检

用于在提交前快速发现固定 C# 源与 Rust 当前房间目录的低敏聚合差异，不使用数据库、Socket、角色、战斗、资产、奖励、实际房间坐标、地图正文、怪物目录或协议包。

范围固定为 16 个已经注册并具有普通单人历史验收的路由；不开放其他地图或模式。直接调用固定 C# 的 DungeonRooms、TryOrdinaryRoomCoordinates、RoomAt、IsBossRoom，只输出每条实际路由六个整数：房数、不同房数、已知坐标数、不同坐标数、往返查询匹配数、Boss房数。Rust 本地忽略测试读取同次实际生成的摘要，对照生产 base_catalog、坐标首次查找规则和 base_boss，不使用预录期望数。此摘要不等于完整目录、物件、帧、真实入场或通关验收；发现差异不得放宽生产边界。

## 本地显式运行

在当前 Rust 仓库根目录执行，CSharpSourceRoot 指向独立已授权 C# 的 FreshRoot.csproj 所在目录（不能使用其他分支或有源码变动的工作副本）。先确认 C# 工作副本 HEAD 为 `68d38fbd5e2a26e6cbef6a500325a27299ddac1f`，工作区源码干净；摘要版本标签本身不是 Git 身份验证。以下需要本机已经恢复的 .NET 10 和 Rust 1.88 依赖，不运行 Actions。

```sh
set -eu
test "$(git -C "$CSharpSourceRoot" rev-parse HEAD)" = 68d38fbd5e2a26e6cbef6a500325a27299ddac1f
test -z "$(git -C "$CSharpSourceRoot" status --porcelain --untracked-files=no)"
umask 077
summary="$(mktemp)"
trap 'rm -f "$summary"' EXIT
dotnet build tools/csharp-ordinary-room-preflight/Oracle.csproj --no-restore -p:CSharpSourceRoot="$CSharpSourceRoot"
dotnet tools/csharp-ordinary-room-preflight/bin/Debug/net10.0/CN100.FullFeatureRegression.dll --summary > "$summary"
ORDINARY_ROOM_PREFLIGHT="$summary" cargo +1.88.0 test --locked --offline --manifest-path apps/native-host/Cargo.toml --lib ordinary3_room::pure_preflight::csharp_fixed_ordinary_rooms -- --ignored --exact
```

仅明确执行该纯预检；不得因此运行旧全集或宣称任一 PRD 完整交付。摘要保存在当前本机私有临时文件，退出清理；不要上传原始目录或诊断工件。
