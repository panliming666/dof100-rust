//! CN100 1.2 Lost Land chest description: source names and supplied-list text.
//! Names: LostLandCN.Chest.Pvf.cs, blob e248b3d405211f6bcd10d5e121992afff356e7e6,
//! lines 47–86. Text rule: LostLandCN.Chest.cs, blob
//! 5a69fca3487a21bbec4f6c5e97fa5e9903490c64, lines 12–13.
//! No item creation, selection, acquisition or action is performed.

static NAMES: [(i32, &str); 37] = [
    (10092844, "蓝色转移晶石"),
    (10092845, "红色转移晶石"),
    (10092846, "白色转移晶石"),
    (10092847, "黑色转移晶石"),
    (10092848, "金色转移晶石"),
    (10092849, "七彩转移晶石"),
    (10092850, "蓝色邀请函信封"),
    (10092851, "红色邀请函信封"),
    (10092852, "白色邀请函信封"),
    (10092853, "黑色邀请函信封"),
    (10092854, "金色邀请函信封"),
    (10092855, "七彩邀请函信封"),
    (10092856, "转移晶石袋"),
    (10092904, "梦幻水晶项链 组装图"),
    (10092905, "梦幻水晶戒指 组装图"),
    (10092906, "梦幻水晶手镯 组装图"),
    (10092907, "遗忘水晶项链 组装图"),
    (10092908, "遗忘水晶戒指 组装图"),
    (10092909, "遗忘水晶手镯 组装图"),
    (10092910, "堕落水晶项链 组装图"),
    (10092911, "堕落水晶戒指 组装图"),
    (10092912, "堕落水晶手镯 组装图"),
    (10093341, "免罪符"),
    (10093342, "瞬移胶囊 (死亡港口)"),
    (10093343, "瞬移胶囊 (纷争之森)"),
    (10093344, "瞬移胶囊 (云雾雪山)"),
    (10093345, "瞬移胶囊 (消失的村庄)"),
    (10093346, "瞬移胶囊 (魔女庄园)"),
    (10093456, "遗忘之地修理券"),
    (10093469, "遗忘之地的生命秘药"),
    (10093470, "遗忘之地的生命圣药"),
    (10093471, "遗忘之地的魔力秘药"),
    (10093472, "遗忘之地的魔力圣药"),
    (10093473, "监视者的威严"),
    (100300143, "[遗]佩鲁斯的荣誉"),
    (100321908, "[遗]黑珍珠 - 米斯特"),
    (100321909, "[遗]远古之艾尔文指环"),
];

pub fn lost_land_chest_source_names() -> &'static [(i32, &'static str)] {
    &NAMES
}

pub fn lost_land_chest_source_name(template: i32) -> Option<&'static str> {
    let index = NAMES.binary_search_by_key(&template, |row| row.0).ok()?;
    Some(NAMES[index].1)
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ChestDescriptionError {
    UnknownTemplate(i32),
}

/// Format an explicitly supplied synthetic list. Groups retain the first
/// appearance order. Unknown names reject the whole description.
pub fn describe_lost_land_chest_items(templates: &[i32]) -> Result<String, ChestDescriptionError> {
    let mut groups: Vec<(i32, &'static str, usize)> = Vec::new();
    for &template in templates {
        let name = lost_land_chest_source_name(template)
            .ok_or(ChestDescriptionError::UnknownTemplate(template))?;
        if let Some(group) = groups.iter_mut().find(|group| group.0 == template) {
            group.2 += 1;
        } else {
            groups.push((template, name, 1));
        }
    }
    let parts: Vec<_> = groups
        .into_iter()
        .map(|(_, name, count)| format!("{name}×{count}"))
        .collect();
    Ok(parts.join("、"))
}
