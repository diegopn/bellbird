#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

mod ui;

#[cfg(target_os = "windows")]
fn prepare_windows_runtime() -> Option<std::path::PathBuf> {
    use std::os::windows::process::CommandExt;

    let bin = std::env::current_exe().ok()?.parent()?.to_path_buf();
    let root = bin.parent()?;
    let loaders = root.join("lib/gdk-pixbuf-2.0/2.10.0/loaders");
    if !loaders.is_dir() {
        return None;
    }
    // SAFETY: these variables are set before GTK starts any threads.
    unsafe {
        std::env::set_var("GTK_DATA_PREFIX", root);
        std::env::set_var("GSETTINGS_SCHEMA_DIR", root.join("share/glib-2.0/schemas"));
        std::env::set_var("GDK_PIXBUF_MODULEDIR", loaders);
    }
    let output = std::process::Command::new(bin.join("gdk-pixbuf-query-loaders.exe"))
        .creation_flags(0x08000000)
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let cache = std::env::temp_dir().join(format!(
        "bellbird-loaders-{}-{}.cache",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .ok()?
            .as_nanos()
    ));
    use std::io::Write;
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&cache)
        .ok()?;
    file.write_all(&output.stdout).ok()?;
    // SAFETY: GTK has not started yet.
    unsafe { std::env::set_var("GDK_PIXBUF_MODULE_FILE", &cache) };
    Some(cache)
}

fn main() -> gtk::glib::ExitCode {
    #[cfg(target_os = "windows")]
    let cache = prepare_windows_runtime();
    bellbird::i18n::initialize();
    let result = ui::run();
    #[cfg(target_os = "windows")]
    if let Some(cache) = cache {
        let _ = std::fs::remove_file(cache);
    }
    result
}
