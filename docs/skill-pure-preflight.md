# 普通自然技能显示本地纯预检

本工具仅对合成计算输入做真实源与 Rust 已存在的只读技能显示对照。不是实际角色升级、技能学习、TP奖励、觉醒、登录或业务验收，也不新增生产入口。两个普通职业，六个自然等级边界仅为计算输入；原角色/存档/数据库、外部网络和付费资格均不参与。没有实际学习记录、任务奖励、GM 加点或付费状态。

固定 C# 源提交：`68d38fbd5e2a26e6cbef6a500325a27299ddac1f`。使用合法本地源码工作树，先核对提交：

```bash
test "$(git -C "$SOURCE_REPO" rev-parse HEAD)" = 68d38fbd5e2a26e6cbef6a500325a27299ddac1f
SOURCE_COMMIT=68d38fbd5e2a26e6cbef6a500325a27299ddac1f \
  dotnet run --project tools/csharp-skill-pure-preflight/Oracle.csproj \
  "-p:CSharpSourceRoot=$SOURCE_REPO/100CN/02-开发源码/精灵的诗歌/src/FreshRoot"
cargo +1.88.0 test --locked --manifest-path apps/native-host/Cargo.toml \
  --test skill_pure_preflight -- --nocapture
```

C# 直接调用源 `GetSkills`、`AvailableSp`、`AvailableTp`、`FixedSkillLevels.Rank` 和 `BuildSkillInfo`，Rust 调用原 `skill19_body`。固定源返回的自然TP数量和无收据状态单独核验。两端各 12 个合成纯投影，按相同顺序累积 SHA256，仅输出摘要及用例数量，无源资源、原始响应或实际记录。必须核验两端实际摘要一致才认为本工具的对照通过；摘要不匹配必须记录差异，不为获得一致而修改生产或制造资格。本工具不新增 Actions，不替代以后真实合法业务路径的定向源/SQL/TCP 验证。
