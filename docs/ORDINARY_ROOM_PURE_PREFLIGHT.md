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

## 普通房间显示缓存预检

独立第二模式调用固定源原有的纯内存显示转换，并以原函数产生的待加载标记构造六类合成缓存输入：首次、未确认重复、已确认、已确认重复、同格错图缓存、其他格缓存。没有真实角色或账号，未调用入场、确认加载的生产请求、战斗、资格判断或资产逻辑；缓存输入只存在于本地测试对象中，不是游戏进度证明。

原 C# 与 Rust 分别调用各自已有显示转换，逐图每种情况仅输出观察次数、返回内容未变次数、存在待确认标记次数、标记与当前显示单元匹配次数四个聚合整数。内部显示内容从实际源函数产生，只用于内存比较，不输出原始包、长度、坐标、具体地图或怪物。聚合一致不代表逐帧或完整加载闭环通过；实际差异应保留，不能通过制造资格或修改生产规则迎合预检。

使用前节的同一已验证 C# 工作副本及已构建工具，在私有临时文件流程中将最后两条命令替换为：

```sh
dotnet tools/csharp-ordinary-room-preflight/bin/Debug/net10.0/CN100.FullFeatureRegression.dll --visit-summary > "$summary"
ORDINARY_ROOM_VISIT_PREFLIGHT="$summary" cargo +1.88.0 test --locked --offline --manifest-path apps/native-host/Cargo.toml --lib ordinary3_room::pure_visit_preflight::csharp_fixed_ordinary_visits -- --ignored --exact
```

只执行明确指定的测试；该工具不是新的游戏功能，也不触发 CI。
