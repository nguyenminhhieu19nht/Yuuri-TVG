pub fn select<'a>(locale: &str, en: &'a str, vi: &'a str, zh: &'a str) -> &'a str {
    match locale {
        "vi" => vi,
        "zh-CN" => zh,
        _ => en,
    }
}
