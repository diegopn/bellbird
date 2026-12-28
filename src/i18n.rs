use gettextrs::{LocaleCategory, bind_textdomain_codeset, bindtextdomain, setlocale, textdomain};
use std::path::PathBuf;

const APP_ID: &str = "io.github.diegopn.Bellbird";

fn locale_directory() -> PathBuf {
    if let Ok(executable) = std::env::current_exe()
        && let Some(bin) = executable.parent()
    {
        for candidate in [
            bin.join("../share/locale"),
            bin.join("../Resources/share/locale"),
        ] {
            if candidate.is_dir() {
                return candidate;
            }
        }
    }
    PathBuf::from(env!("BELLBIRD_LOCALE_DIR"))
}

pub fn initialize() {
    // SAFETY: initialization runs on the main thread before the application starts workers.
    let _ = unsafe { setlocale(LocaleCategory::LcAll, "") };
    let _ = bindtextdomain(APP_ID, locale_directory());
    let _ = bind_textdomain_codeset(APP_ID, "UTF-8");
    let _ = textdomain(APP_ID);
}

pub fn tr(message: &str) -> String {
    gettextrs::gettext(message)
}
