#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Language {
    En,
    Ko,
}

impl Language {
    pub fn of_this_computer() -> Self {
        Self::of_locale(tauri_plugin_os::locale().as_deref())
    }

    fn of_locale(locale: Option<&str>) -> Self {
        let primary = locale.and_then(|tag| tag.split(['-', '_']).next());
        match primary {
            Some("ko") => Self::Ko,
            _ => Self::En,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn korean_on_a_korean_mac_and_english_otherwise() {
        assert_eq!(Language::of_locale(Some("ko-KR")), Language::Ko);
        assert_eq!(Language::of_locale(Some("ko")), Language::Ko);
        assert_eq!(Language::of_locale(Some("ko_KR")), Language::Ko);
        assert_eq!(Language::of_locale(Some("en-US")), Language::En);
        assert_eq!(Language::of_locale(Some("kok-IN")), Language::En);
        assert_eq!(Language::of_locale(None), Language::En);
    }
}
