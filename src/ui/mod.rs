mod appearance;
mod export;
mod import;
mod landing;
mod menu;
mod result;
mod state;
mod window;

use adw::prelude::*;
use gtk::glib;

const APP_ID: &str = "io.github.diegopn.Bellbird";

pub fn run() -> glib::ExitCode {
    // A strictly confined snap cannot own the application's session bus name
    // without a separately approved D-Bus slot.
    let flags = if std::env::var_os("SNAP").is_some() {
        gtk::gio::ApplicationFlags::NON_UNIQUE
    } else {
        gtk::gio::ApplicationFlags::empty()
    };
    let application = adw::Application::builder()
        .application_id(APP_ID)
        .flags(flags)
        .build();
    application.connect_activate(window::build_window);
    application.run()
}

#[cfg(test)]
mod tests;
