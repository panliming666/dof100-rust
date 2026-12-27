# F124 C20 个人仓库整理候选
从新 dev bf609cf4e2a7fff61e8ed3bb6433a25652e8a448 起，对照固定 C# 的 GameServer.InventorySort.cs、CharStore.MaterialSortMerge.cs、CharStore.AdventureShop.cs。
C20 list2 使用原 protobuf 参数与 N13→ACK 顺序；原货物模板/槽位排序、锁定位置、已知普通材料按原上限合并、元数据证据拒绝重定向合并、装备四属性图和期限记录同步迁移；已整理/空仓库原不保存，失败不消耗。
独立 source/native TCP/MySQL 对照覆盖普通材料整并与上限、装备/期限/锁元数据、写失败重试、重选、非法参数和旧超容量。未知普通品类、其他 C20 list、现金/道具扩容未处理，不宣称完整 F124。
