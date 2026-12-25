# 原版六个邮件附件模板的双维只读源码分类

现行同版 C# 源（原独立实际普通 oracle head d00c43f849ffa1b519cf63bbcdad73f3362f3036）：PetProgress.Pvf.cs f2aaf065d23ae7d55f9a7366ce2f11b02a7e999d 的原1999条八元表，63000是原creature(start1,max50)，63006是原egg(start1,max50)；24/63500/3300/101600022不在该表，原PetProgress.Hatch.cs fd608134只替换已存在蛋记录，不创建模板。PetArtifacts.Pvf.cs 348f90d1763994d766805e5436227a7e38105f1f 明确63500；GiftCatalog.cs 85d27f655305ac0a6df5e125f9c9ec049db27896 L101–104 明确宠物食品24及artifact识别。3300原ordinary material，现行同版实际独立仓库及邮件测试中使用。CharStore.cs471481eea6dc07d0ae2ad1fc5a8af8666cb53971 L1714–19 明确101600022武器装扮，其 IsKnownEquipment L1611–68/1701–11 同时因top101判普通装备标记条件真。

原运行时嵌入 equipment-kinds.json.gz 6efd417a711d8fe198f70443bfc681e7b66d75be 内存严格校验解压4821941B CRC32=276B48A4：101600022=[weapon avatar]，其他五项无kind。wear-sale.json.gz 92734eb0c0187bc4fc62ca05dbca5252f5edd2ae 解压1699163B CRC32=80208C62：六项均无wear sale entry；medal-daphne.json f05a2150b5c08ad833c47d259a7f7a784ac17829 六项均不在Flags/Gems；原低ID不属于固定starter equipment。仅确认原无MOD分类。

原源码接收类别（CharStore.BagReceipts.cs 386a259197fd2ef84baa9b4a42eec7209b99ae18 L87–145）和原N97 fresh摘要分支（AuctionHouse.cs780cb92b04089696f2e6acab72382880d9a606cc L7607–7619,7680–7683）不是同一回事：
- 63000/63006：普通宠物/宠物蛋，fresh仅明确宠物专用分支（PetInventory.cs5351c2bd L37–43）。
- 63500宠物装备、24宠物消耗品、3300普通材料：不同接收类别，却同为fresh通用数量字段分支。
- 101600022武器装扮属于装扮接收类别；当前原C#鲜附件摘要却因 IsKnownEquipment 进入通用装备标记分支，**仅证明源码分支，不证明客户端显示正确、也不补造装扮raw**。

原 C# PetMailAuditCases9d56649f30a4f5537101df83f9c0cd1f1d7a7cce 的宠物及装扮实际回归动态选模板（食品24确定）；不能据此声称六个固定ID的实际raw帧或视觉已验证。RawItem原始保存行存在时覆盖fresh分支；本模块仅区分Absent/Present/Unknown，后两者保持未分类，不读或制造原raw；不计算标记数值/网络包，不接收邮件或检查接收权限，不做真实发放/领取/发送/账户/存档、也不接入现有logical mail display。其他模板不在六个证实的闭域内，不推断其行为；不表示它们在原版不存在。
