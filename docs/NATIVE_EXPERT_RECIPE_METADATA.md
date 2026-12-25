# 原版普通副职业配方静态闭域

最新 C# a6910295c0fdd63409f79b209a406d5dac3eb010 实际只读确认 `ExpertJobs.Pvf.cs` blob cb32c2713422071e6fee63f483fd5fa6a09f8675 与固定 C# d00c43f849ffa1b519cf63bbcdad73f3362f3036 的原配方表相同。原 Recipes 136条，排除已独立建目录的18提取器工具配方及已验证单配方2600141，新增117条。职业原编号1/2/4各4/66/47；输出原count1有105、原count10有12（2600401..2600412）；原始材料顺序、数量、rank/product/count保留。按recipe排序U32LE FNV1a 7656ec071996440b（词序含材料项数）。SpecialRecipes17和AutoEnchant6不是本普通配方闭域，不由名称、编号猜测。

仅静态描述及纯查找，无实际生产、成功率、熟练度、角色资格、支付、消耗、奖励、库存/存档、网络、认证或权限。其他原模块不修改。

`cargo test -p dof100-domain --test native_expert_recipe_metadata`
