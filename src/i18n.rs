pub const LOCALE: &str = "en";

pub fn install() {
    rust_i18n::set_locale(LOCALE);
}
