//! Anton raid dungeon name reference.
//! Accepted C# 997f246, AntonRaidCatalog.cs, DungeonNames (blob 06fa8b4).
//! Names are reference labels, not admission or routing information.

pub const fn dungeon_name(dungeon: i32) -> Option<&'static str> {
    match dungeon {
        210 | 211 => Some("黑雾之源"),
        212 => Some("震颤的大地 A战区"),
        213 => Some("擎天之柱 A战区"),
        214 => Some("震颤的大地 B战区"),
        215 => Some("擎天之柱 B战区"),
        216 => Some("舰炮防御战"),
        218 => Some("能量阻截战"),
        219 => Some("黑色火山"),
        220 => Some("安徒恩的心脏"),
        221 => Some("第一孵化中心"),
        222 => Some("第二孵化中心"),
        223 => Some("第三孵化中心"),
        224 => Some("第四孵化中心"),
        _ => None,
    }
}
