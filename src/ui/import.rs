use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use adw::prelude::*;
use bellbird::conversion::{self, ImportedFile, ImportedSource, SUPPORTED_EXTENSIONS};
use bellbird::document::{LatexTemplate, render_latex_with_report};
use bellbird::i18n::tr;
use gtk::{gio, glib};

use super::result;
use super::state::Views;

pub(super) fn open_file_chooser(views: &Views) {
    let Some(window) = views.window.upgrade() else {
        return;
    };
    let dialog = gtk::FileDialog::new();
    dialog.set_title(&tr("Choose a document"));
    dialog.set_accept_label(Some(&tr("Open")));
    dialog.set_modal(true);
    let filter = gtk::FileFilter::new();
    filter.set_name(Some(&tr("Supported documents")));
    for extension in SUPPORTED_EXTENSIONS {
        filter.add_suffix(extension);
    }
    let filters = gio::ListStore::new::<gtk::FileFilter>();
    filters.append(&filter);
    dialog.set_filters(Some(&filters));
    dialog.set_default_filter(Some(&filter));
    let dialog_views = views.clone();
    dialog.open(
        Some(&window),
        Some(&views.dialog_cancellable),
        move |response| match response {
            Ok(file) => {
                if let Some(path) = file.path() {
                    begin_import(path, &dialog_views);
                } else {
                    result::show_toast(
                        &dialog_views,
                        &tr("The selected file is not available as a local path."),
                    );
                }
            }
            Err(error) if error.matches(gio::IOErrorEnum::Cancelled) => {}
            Err(_) => result::show_toast(&dialog_views, &tr("Could not open the file chooser.")),
        },
    );
}

pub(super) fn begin_import(path: std::path::PathBuf, views: &Views) {
    let (generation, cancelled) = {
        let mut state = views.state.borrow_mut();
        state.import_cancelled.store(true, Ordering::Relaxed);
        let cancelled = Arc::new(AtomicBool::new(false));
        state.import_cancelled = cancelled.clone();
        state.import_generation = state.import_generation.wrapping_add(1);
        state.imported = None;
        state.output = String::new();
        (state.import_generation, cancelled)
    };
    if let Some(open_button) = views.open_button.upgrade() {
        open_button.set_visible(true);
        open_button.set_sensitive(false);
    }
    if let Some(menu_button) = views.menu_button.upgrade() {
        menu_button.set_visible(false);
    }
    if let Some(copy_button) = views.copy_button.upgrade() {
        copy_button.set_sensitive(false);
    }
    if let Some(export_button) = views.export_button.upgrade() {
        export_button.set_sensitive(false);
    }
    if let Some(template) = views.template.upgrade() {
        template.set_sensitive(result::template_selector_enabled(None));
    }
    if let Some(file_name) = views.file_name.upgrade() {
        file_name.set_text(
            path.file_name()
                .and_then(|name| name.to_str())
                .unwrap_or_default(),
        );
    }
    if let Some(buffer) = views.code_buffer.upgrade() {
        buffer.set_text("");
    }
    if let Some(status) = views.status.upgrade() {
        status.set_text(&tr("Processing document…"));
    }
    if let Some(resource_notice) = views.resource_notice.upgrade() {
        resource_notice.set_visible(false);
    }
    if let Some(spinner) = views.spinner.upgrade() {
        spinner.set_visible(true);
        spinner.start();
    }
    if let Some(stack) = views.stack.upgrade() {
        stack.set_visible_child_name("result");
    }

    let template = result::selected_template(views);
    let task_views = views.clone();
    glib::MainContext::default().spawn_local(async move {
        let worker_cancelled = cancelled.clone();
        let imported = gio::spawn_blocking(move || {
            if worker_cancelled.load(Ordering::Relaxed) {
                return None;
            }
            let imported = conversion::import_file(&path);
            if worker_cancelled.load(Ordering::Relaxed) {
                return None;
            }
            Some(imported.map(|imported| {
                let rendered = render_imported(&imported, template);
                (imported, rendered)
            }))
        })
        .await;
        if cancelled.load(Ordering::Relaxed)
            || task_views.state.borrow().import_generation != generation
        {
            return;
        }
        match imported {
            Ok(Some(Ok((imported, rendered)))) => {
                if let Some(spinner) = task_views.spinner.upgrade() {
                    spinner.stop();
                    spinner.set_visible(false);
                }
                if let Some(status) = task_views.status.upgrade() {
                    status.set_text("");
                }
                if let Some(template) = task_views.template.upgrade() {
                    template
                        .set_sensitive(result::template_selector_enabled(Some(&imported.source)));
                }
                let selected = result::selected_template(&task_views);
                let rendered = if selected == template {
                    rendered
                } else {
                    render_imported(&imported, selected)
                };
                task_views.state.borrow_mut().imported = Some(imported);
                display_imported(&task_views, &rendered);
                task_views.state.borrow_mut().output = rendered.output;
            }
            Ok(Some(Err(error))) => {
                if let Some(spinner) = task_views.spinner.upgrade() {
                    spinner.stop();
                    spinner.set_visible(false);
                }
                task_views.state.borrow_mut().imported = None;
                if let Some(stack) = task_views.stack.upgrade() {
                    stack.set_visible_child_name("import");
                }
                if let Some(open_button) = task_views.open_button.upgrade() {
                    open_button.set_visible(false);
                    open_button.set_sensitive(true);
                }
                if let Some(menu_button) = task_views.menu_button.upgrade() {
                    menu_button.set_visible(true);
                }
                result::show_toast(&task_views, &error.user_message());
            }
            Err(_) => {
                if let Some(spinner) = task_views.spinner.upgrade() {
                    spinner.stop();
                    spinner.set_visible(false);
                }
                if let Some(stack) = task_views.stack.upgrade() {
                    stack.set_visible_child_name("import");
                }
                if let Some(open_button) = task_views.open_button.upgrade() {
                    open_button.set_visible(false);
                    open_button.set_sensitive(true);
                }
                if let Some(menu_button) = task_views.menu_button.upgrade() {
                    menu_button.set_visible(true);
                }
                result::show_toast(&task_views, &tr("Conversion failed."));
            }
            Ok(None) => {}
        }
    });
}

pub(super) struct RenderedImport {
    pub(super) output: String,
    display_name: String,
    has_resources: bool,
    validation_issue: Option<String>,
    safe_fallback_used: bool,
    simplified_conversion: bool,
}

pub(super) fn render_imported(imported: &ImportedFile, template: LatexTemplate) -> RenderedImport {
    let (output, safe_fallback_used, simplified_conversion, validation_issue) =
        match &imported.source {
            ImportedSource::Document(document) => {
                let report = render_latex_with_report(document, template);
                let simplified_conversion = document.has_simplified_content;
                (
                    report.output,
                    report.used_safe_fallback,
                    simplified_conversion,
                    report.validation_issue,
                )
            }
            ImportedSource::ExistingLatex(source) => (source.clone(), false, false, None),
        };
    RenderedImport {
        output,
        display_name: imported.display_name.clone(),
        has_resources: matches!(
            &imported.source,
            ImportedSource::Document(document) if !document.resources.is_empty()
        ),
        validation_issue,
        safe_fallback_used,
        simplified_conversion,
    }
}

pub(super) fn display_imported(views: &Views, rendered: &RenderedImport) {
    if let Some(file_name) = views.file_name.upgrade() {
        file_name.set_text(&rendered.display_name);
    }
    if let Some(buffer) = views.code_buffer.upgrade() {
        buffer.set_text(&rendered.output);
    }
    if let Some(copy_button) = views.copy_button.upgrade() {
        copy_button.set_sensitive(true);
    }
    if let Some(export_button) = views.export_button.upgrade() {
        export_button.set_sensitive(true);
    }
    if let Some(open_button) = views.open_button.upgrade() {
        open_button.set_visible(true);
        open_button.set_sensitive(true);
    }
    if let Some(menu_button) = views.menu_button.upgrade() {
        menu_button.set_visible(true);
    }
    if let Some(resource_notice) = views.resource_notice.upgrade() {
        resource_notice.set_visible(rendered.has_resources);
    }
    if let Some(stack) = views.stack.upgrade() {
        stack.set_visible_child_name("result");
    }
    if let Some(issue) = &rendered.validation_issue {
        eprintln!("Generated LaTeX needs review: {issue}");
        result::show_toast(
            views,
            &tr("Generated LaTeX has structural or citation issues. Review it before exporting."),
        );
    } else if rendered.safe_fallback_used || rendered.simplified_conversion {
        result::show_toast(
            views,
            &tr("Some content was converted to plain text to preserve valid LaTeX."),
        );
    }
}
