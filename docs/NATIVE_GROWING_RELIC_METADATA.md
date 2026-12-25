# 原版成长圣物静态来源目录

最新 C#621399e087213251121df1183d2446e8efef1b08 实际读取 `GrowingRelic.Pvf.cs` blob3807be3dae7e64206ed022ba5773610f6611e811。原 Forge 表72明确来源，原0/3/5各36/13/23；原 Equipment 清单69模板；原 Child 表9明确配对；原 Allowed 内5明示限制来源（490706914、490706966..490706969）及原job code1。来源 Forge 0为确切数值，未知返回None；未列职业声明不能推断可用职业。原 Equipment 与 Child 仅记录源码清单/关系，不推断实际物品分类、奖励、开盒或资格。

按来源/模板/关系排序 U32LE FNV1a 2823866de970c0d2/e7923b65c443ccd5/2596e2dc5e21af75/b097623c6a6d7cde（最后一个为5原限制来源ID，job code另断言）。原 `GiftCatalog.cs` blobe0916ed72d44dc7a85c616514237e9dbe4743c48 181/449/517行实际引用这些原表，并且仍另查原STK类别；本模块不移植该实际逻辑、不猜其他礼盒/品级、不执行开盒、资格、发放、消耗、状态、网络、存档、认证或权限。

`cargo test -p dof100-domain --test native_growing_relic_metadata`
