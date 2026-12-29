#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

mod ui;

#[cfg(any(target_os = "windows", target_os = "macos"))]
fn save_loader_cache(contents: &[u8]) -> Option<std::path::PathBuf> {
    use std::io::Write;

    let cache = std::env::temp_dir().join(format!(
        "bellbird-loaders-{}-{}.cache",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .ok()?
            .as_nanos()
    ));
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&cache)
        .ok()?;
    file.write_all(contents).ok()?;
    // SAFETY: GTK has not started yet.
    unsafe { std::env::set_var("GDK_PIXBUF_MODULE_FILE", &cache) };
    Some(cache)
}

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
    save_loader_cache(&output.stdout)
}

#[cfg(target_os = "macos")]
fn prepare_macos_runtime() -> Option<std::path::PathBuf> {
    let bin = std::env::current_exe().ok()?.parent()?.to_path_buf();
    let resources = bin.parent()?.join("Resources");
    let loaders = resources.join("lib/gdk-pixbuf-2.0/2.10.0/loaders");
    if !loaders.is_dir() {
        return None;
    }
    // SAFETY: these variables are set before GTK starts any threads.
    unsafe {
        std::env::set_var("XDG_DATA_DIRS", resources.join("share"));
        std::env::set_var(
            "GSETTINGS_SCHEMA_DIR",
            resources.join("share/glib-2.0/schemas"),
        );
        std::env::set_var("GDK_PIXBUF_MODULEDIR", loaders);
    }
    let output = std::process::Command::new(bin.join("gdk-pixbuf-query-loaders"))
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    save_loader_cache(&output.stdout)
}

fn main() -> gtk::glib::ExitCode {
    #[cfg(target_os = "windows")]
    let cache = prepare_windows_runtime();
    #[cfg(target_os = "macos")]
    let cache = prepare_macos_runtime();
    bellbird::i18n::initialize();
    let result = ui::run();
    #[cfg(any(target_os = "windows", target_os = "macos"))]
    if let Some(cache) = cache {
        let _ = std::fs::remove_file(cache);
    }
    result
}
