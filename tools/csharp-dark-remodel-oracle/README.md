# F-121 原 C# 改造礼盒纯参考

目标固定为 `fd72e69992bcdf9cf46257469944832420df8a28`，运行环境 .NET 10。通过 `CSharpReferenceAssembly` 指向该版本构建的原 FreshRoot.dll，并设置 `SOURCE_COMMIT` 为目标提交。项目 AssemblyName 使用原有测试可见性，原程序集和资源保持原样。

```powershell
$env:SOURCE_COMMIT='fd72e69992bcdf9cf46257469944832420df8a28'
dotnet run --project tools/csharp-dark-remodel-oracle/Oracle.csproj -p:CSharpReferenceAssembly=ORIGINAL_DLL -- OUTPUT_JSON
```

构建应复用仓库已有离线 NuGet 配置和独立 artifacts 目录。私有输出不得提交或上传；仅发布固定标记、固定源提交和输出 SHA。

每个490017043至490017077实际从原Definitions读取分类/颜色和等级边界，调用原GiftCatalog.Build，随后按原PreviewGift、WriteReceivedItems、ApplyDarkProduct生成完整候选state。35个模板各有空装备栏和已持有同种装备/改造记录两种输入，共70个真实计划；保留消费后的栈、唯一新增槽、旧改造、无关字段、完整原始JSON、原Opened正文。另有12个原ApplyDarkProduct实际拒绝的计划变体。

通过标记为 `CSHARP_FD72_DARK_REMODEL_PASS templates=35 plans=70 rejected=12 host=false no-mysql=true`。

这只是原纯组件参考，没有实际C44分派、账号/活动资格、SQL提交、旧raw/hidden并发或发送故障证据。生产开发应复用既有资格与提交入口，分别验收后再扩展范围，不把本参考计作F-121完整功能。
