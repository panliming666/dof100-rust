# 本地 C# 原源纯响应预检（普通聊天 / 组队视图）

该工具直接引用固定 C# 源提交 `68d38fbd5e2a26e6cbef6a500325a27299ddac1f` 的 FreshRoot。使用合成本地文本、角色显示 ID 和坐标，调用原 `NativeChat.Read/Ordinary`、`PartyHub`、`Packets.PartyRealtime`；输出原方法实际生成的响应字节（十六进制）、长度、解析结果和集合规则结果。不启动宿主、不连接 Socket/数据库，不读取实际玩家或账号，也不调用私聊、权限或业务发放路径。

## 本地运行

需要 .NET 10 SDK、已取得固定版本的 C# checkout 与 FreshRoot 编译依赖（复用项目既有 NuGet 缓存）。先核对源：

```sh
export SOURCE_COMMIT=68d38fbd5e2a26e6cbef6a500325a27299ddac1f
export CSHARP_CHECKOUT=/path/to/authorized/dof100
test "$(git -C "$CSHARP_CHECKOUT" rev-parse HEAD)" = "$SOURCE_COMMIT"
export CSharpSourceRoot="$CSHARP_CHECKOUT/100CN/02-开发源码/精灵的诗歌/src/FreshRoot"
dotnet run --project tools/csharp-pure-social-oracle/Oracle.csproj \
  -p:CSharpSourceRoot="$CSharpSourceRoot" -- --pure
```

请在确认上述 checkout 及相关源文件没有未经审核的本地修改后执行。在已有离线恢复缓存的环境可先用本地 `dotnet build --no-restore` 编译，再通过 `dotnet run --no-build` 执行。stdout 是 JSON，非零退出表示预检失败。所有输入固定合成，不接受任意请求、地址、身份或数据库参数。

## 覆盖和限制

- 两个普通公开消息的真实源解析及响应序列化，空白/空输入拒绝；
- 普通队伍默认容量、配置容量**元数据**、成员加入顺序、重复成员、离队顺序及空队清理；
- 初始/离队后的实时队伍视图由原源 `Packets.PartyRealtime` 生成。

这里没有模拟响应的金样硬编码，不证明服务端认证、实际会话归属、邀请校验、容量准入、聊天投递范围、数据库事务或真实联机行为。原 helper 只管理集合，不能当作权限入口。真正 SQL/TCP 专项仍由对应业务改动触发；本工具是可重用的本地预验，不新增功能完成项，也不增加 Actions。

## 独立喇叭文本纯规范化

同一固定源和编译方式，显式参数 `--horn-text` 仅运行独立合成文本边界（旧 `--pure` 行为不变）。复用实际 `NativeSocialText.Write` 的原严格字符及编码长度限制，并对照原 .NET UTF-16 长度、百分号替换和空白拒绝；不调用喇叭处理器。输出固定汇总标记，不输出文本或字节。Rust 对应 `cargo test --locked -p dof100-domain --test native_horn_text`。这不证明物品、活动、请求格式、权限或投递，未连接任何实际会话。
