# O028 增量：静态普通目录现有 manifest 离线校验

此工具只校验现有 `apps/native-host/resources/native-entry/manifest.json` 里八个明确的普通静态目录，
源固定为用户仓库 `panliming666/dof100` / `dev` /
`68d38fbd5e2a26e6cbef6a500325a27299ddac1f`，不生成目录、资源或新 manifest。
它不是发行包生成器，不对完整发行版、资源来源真实性、运行兼容或部署给出通过结论。

```sh
python3 tools/check-catalog-manifest.py apps/native-host/resources/native-entry
```

要求 Python 3.11+ 标准库及支持 O_NOFOLLOW 和目录描述符的 POSIX 平台。
只允许调用者明确选定的本地目录，逐层拒绝符号链接、父目录逃逸，
只打开固定 manifest 和八个固定普通文件（不使用 manifest 提供的路径进行文件查找），
拒绝缺失、重复键、未知格式/字段、源版本不一致、异常大小、变化中的文件。
仅按块计算文件 SHA256，不解码或输出资源内容，不读取其余资产、网络协议捕获、数据库或凭据；
不扫描、联网、写文件或改变运行配置。manifest 最多1 MiB，单资源最多32 MiB。

范围：tp_catalog、challenge_catalog、numeric_catalog、quest_catalog、quest_progress_catalog、
journey_catalog、craft_display、medal_rune_catalog。结果仅返回已核范围与摘要匹配分类；
任何一项不一致返回非零（其余损坏/不支持也非零）。摘要是与现有声明的校验，
manifest 本身没有外部签名，因此 `integrityAuthenticated=false`。
范围未覆盖完整 manifest，`completeManifestVerified=false`。

**历史字节差异，现已明确区分仓库与历史导出摘要**：dev `3768e238893e6c5ab9ad69f0c75f5943d8a9276f`
原专项 run 52257666362 / job 161603602106 真实检查八项，六项一致、两项非零拒绝。
追溯至现 dev `1ce8c0d2c51f00edee284950c76373d34dfc315b`，两文件的Git blob与开工冻结一致；
craft_display 为 `7a0169e9155350c68fd2f88c965bba0b1e23d3bd`（在历史 medal 任务 head
`8db9f07abcd9e116dd599c26a9c55707bf793002` 时已存在），medal_rune_catalog 为
`998b0488179388a083160215692dafd02b29f47d`。历史源运行52025004759/job160857871981、
52027837241/job160866879940为成功状态，仅核元数据，未重新读取原附件或假装重新认证来源。
两仓库文件分别2248/13064字节，只有唯一末尾LF且没有CR；仅该LF改成CRLF后分别精确命中原声明SHA256。
原 `sha256` 和来源记录全部保持不变，仅两项新增 `repository_sha256`：
- craft_display: af7a11f8273519bb9e7d7ad893c10b95e7d42d021c64fca6952e6837c2479ba3
- medal_rune_catalog: a865607ef04fcbfe50ac7b8f164b12956107260ebc005df9616b1f6cab72050d

校验先要求仓库原始字节SHA256与该新增字段严格一致，同时仅这两项要求唯一末尾LF且无CR、
唯一末尾LF变成CRLF后的SHA256与保留旧字段严格一致；普通目录仍按原字节核验、不进行全局换行转换。
缺少或不符合任一摘要均非零，明确输出匹配类别；异常换行不被忽略。
资源并未改变，仍不计 O028 完整发行验收，也不证明原C#数据真实性。专项包含合成正常、双摘要不一致、
非法换行、分块边界和当前八项真实字节验证。

专项测试：`python3 -m unittest discover -s tools -p test_check_catalog_manifest.py -v`。
