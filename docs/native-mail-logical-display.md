# 原版多附件邮件列表逻辑只读观察

原C#当前源码 `AuctionHouse.cs` blob 780cb92b04089696f2e6acab72382880d9a606cc L111–144 定义原附件及header字段，L7642–7708 BuildMailboxList97：每个未领取附件各独立一条摘要，保留原 Items 下标（已领条目的空隙不可重新编号）；第一条剩余摘要携带尚未领取的显示币值，Gold>0优先，Cera仅放进原金币显示字段；无剩余附件时仅在仍有待显示币值时生成纯币摘要。已领取或无可显示摘要的信仍保留独立正文header。最多255摘要。此纯逻辑不计算实际 ClaimId、不处理C95/C96、原始row、真实邮件附件、领取或发包。

原 `GameServer.Mailbox.cs`7715ab19c48b2afd09674552670b3743920fe76e L32–34及77–92：在原服务已完成recipient筛选后，稳定按有剩余值优先、CreatedAt降序，50封正文上限，累计超过255摘要前停在整封信边界（首封大于255的原规则允许正文，实际摘要截255）；独立统计outside/waiting/unread。此纯接口只接受明确完整、已过滤的独立synthetic display观察，**不实现actual recipient/account/access filtering或权限**。输出原mail key/物品零基ordinal/逻辑数量和显示币值，正文仅独立原输入引用及header属性，不制作正文、附件raw、真实协议或资格数据。未知/非法源数值/重复mail key拒绝，不复原真实账本、不凭腐坏值做原unchecked wire cast。

1.2宠物/装扮邮件原接收分流依据CharStore.BagReceipts.cs386a259 L87–130及实测PetMailAuditCases9d56649f，但此是其他机制；N97 BuildFreshMailRow153 L7607–7619只有known creature明确走PetInventory.Core，serial字段不是附件逻辑count；avatar raw/DSTR差异未独立实测。因此本次完全不分类或编码pet/avatar raw，不因接收路径推断显示字节。测试合成逻辑多附件场景，物品24仅作为原素材逻辑count，不宣称该宠物消耗品原协议类型。无真实用户/发送/领取/奖励/DB/网络/v20。
