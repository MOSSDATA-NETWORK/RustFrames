use std::{collections::BTreeMap, sync::OnceLock};
type Pack = BTreeMap<String, String>;
static PACK: OnceLock<Pack> = OnceLock::new();
pub fn init(english: bool, isolated: bool) {
    let mut pack: Pack = if english {
        serde_json::from_str(include_str!("en.json")).unwrap_or_default()
    } else {
        Pack::new()
    };
    if !isolated {
        let path = super::home().join("language.json");
        if std::fs::symlink_metadata(&path).is_ok_and(|m| m.is_file() && m.len() <= 262144) {
            if let Some(extra) = std::fs::read(&path)
                .ok()
                .and_then(|b| serde_json::from_slice::<Pack>(&b).ok())
            {
                pack.extend(extra.into_iter().filter(|(_, s)| {
                    !s.trim().is_empty() && s.len() <= 512 && !s.contains(char::is_control)
                }))
            }
        }
    }
    let _ = PACK.set(pack);
}
pub fn tr(label: &str) -> &str {
    PACK.get()
        .and_then(|p| p.get(label))
        .map(String::as_str)
        .unwrap_or(label)
}
#[test]
fn english() {
    let map: Pack = serde_json::from_str(include_str!("en.json")).unwrap();
    assert_eq!(map["诊断"], "Diagnostics");
    assert_eq!(
        map["检查更新（连接 GitHub）"],
        "Check for updates via GitHub"
    );
    assert_eq!(map["新建数据分区…"], "New data frame…");
}
