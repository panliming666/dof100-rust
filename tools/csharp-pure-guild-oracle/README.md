# 本地 C# 原源纯响应预检（普通公会公开显示）

该工具从固定 C# 源 `68d38fbd5e2a26e6cbef6a500325a27299ddac1f` 直接调用 `GuildExtensionRules` 的设施默认视图、公开文本、已有小组映射、职级名称，以及 `GuildExtensionPackets` 的公会显示、设施、小组列表/成员/详情。固定合成的已有普通会员和公开小组，不调用建会、入会、权限、设施升级、奖励、货币、私组或任何数据库、Socket、服务端会话。不是生产状态，也不证明资格。

## 本地执行

需要 .NET 10 SDK 和固定 C# 源 checkout（复用既有 FreshRoot 编译依赖和 NuGet 缓存）。核对源提交及相关文件无未审核修改：

```sh
export SOURCE_COMMIT=68d38fbd5e2a26e6cbef6a500325a27299ddac1f
export CSHARP_CHECKOUT=/path/to/authorized/dof100
test "$(git -C "$CSHARP_CHECKOUT" rev-parse HEAD)" = "$SOURCE_COMMIT" || exit 1
export CSharpSourceRoot="$CSHARP_CHECKOUT/100CN/02-开发源码/精灵的诗歌/src/FreshRoot"
dotnet run --project tools/csharp-pure-guild-oracle/Oracle.csproj \
  -p:CSharpSourceRoot="$CSharpSourceRoot" -- --pure
```

stdout 为 JSON。每个输出给出真实源字节长度、SHA256、前64字节十六进制和完整 Base64；没有手工拼装的期待响应。预检失败以非零退出提示。不接收自定义身份、请求、地址或数据库参数。较大的固定长度视图用 Base64 避免显示大量重复零填充。不需执行额外 Actions。

这是独立本地纯逻辑预验，可当源显示逻辑修改前的快速检查；并不替代真实 SQL/TCP 的授权、在场、可见性、持久化、重登及错误边界证明，不算新增业务卡完成数。
