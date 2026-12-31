use std::fs;
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use super::appearance::Appearance;
use super::import::render_imported;
use super::result::{
    line_number_text, line_number_text_for_wrapped_rows, selected_template_from_index,
    template_selector_enabled,
};
use bellbird::conversion::{ImportedFile, ImportedSource, import_bytes};
use bellbird::document::{Document, LatexTemplate, ResourceReference};
use gtk::prelude::*;

#[test]
fn template_selector_is_reenabled_for_a_new_import() {
    let existing_latex = ImportedSource::ExistingLatex(String::new());
    let document = ImportedSource::Document(Document::default());

    assert!(!template_selector_enabled(Some(&existing_latex)));
    assert!(template_selector_enabled(None));
    assert!(template_selector_enabled(Some(&document)));
}

#[test]
fn selected_template_rendering_borrows_the_imported_document() {
    let imported = import_bytes(
        "memory.md",
        "md",
        b"# Memory fit\n\nA paragraph that remains visible.",
    )
    .unwrap();

    let outputs = LatexTemplate::EXPORT_OPTIONS
        .iter()
        .map(|template| render_imported(&imported, *template).output)
        .collect::<Vec<_>>();

    assert_eq!(outputs.len(), 5);
    assert!(
        outputs
            .iter()
            .all(|output| output.contains("A paragraph that remains visible."))
    );
    assert_ne!(outputs[0], outputs[1]);
    assert_eq!(imported.display_name, "memory.md");
    assert!(matches!(imported.source, ImportedSource::Document(_)));
}

#[test]
fn appearance_options_round_trip_through_their_saved_keys() {
    for appearance in Appearance::ALL {
        assert_eq!(Appearance::from_key(appearance.key()), Some(appearance));
    }
    assert_eq!(Appearance::from_key("unrecognized"), None);
}

#[test]
fn selected_format_matches_the_export_list_order() {
    assert_eq!(selected_template_from_index(0), LatexTemplate::Abnt);
    assert_eq!(selected_template_from_index(1), LatexTemplate::Ieee);
    assert_eq!(selected_template_from_index(2), LatexTemplate::Acm);
    assert_eq!(selected_template_from_index(3), LatexTemplate::Elsevier);
    assert_eq!(
        selected_template_from_index(4),
        LatexTemplate::SpringerNature
    );
    assert_eq!(selected_template_from_index(99), LatexTemplate::Abnt);
}

#[test]
fn line_numbers_follow_source_lines_without_changing_the_source() {
    assert_eq!(line_number_text("first\nsecond\n"), "1\n2");
    assert_eq!(line_number_text(""), "1");
    assert_eq!(line_number_text_for_wrapped_rows(&[1, 3, 1]), "1\n2\n\n\n3");
}

#[test]
fn line_numbers_keep_multi_digit_lines_and_wrapped_rows() {
    let content = (0..12).map(|_| "line").collect::<Vec<_>>().join("\n");
    let expected = (1..=12)
        .map(|line| line.to_string())
        .collect::<Vec<_>>()
        .join("\n");

    assert_eq!(line_number_text(&content), expected);
    assert_eq!(
        line_number_text_for_wrapped_rows(&[0, 12]),
        format!("1\n2{}", "\n".repeat(11))
    );
}

#[test]
#[ignore = "requires an X11 display and session D-Bus; run under Xvfb"]
fn gtk_window_imports_switches_templates_and_copies_output() {
    use adw::prelude::*;

    gtk::init().expect("GTK display should be available");
    let application = adw::Application::builder()
        .application_id("io.github.diegopn.Bellbird.UiTest")
        .build();
    application
        .register(None::<&gtk::gio::Cancellable>)
        .expect("test application should register");
    let (window_weak, buffer_weak, gutter_weak) = exercise_gtk_window(&application);
    application.quit();
    pump_main_context_until(|| {
        window_weak.upgrade().is_none()
            && buffer_weak.upgrade().is_none()
            && gutter_weak.upgrade().is_none()
    });
    assert!(
        window_weak.upgrade().is_none(),
        "closed window should be released"
    );
    assert!(
        buffer_weak.upgrade().is_none(),
        "output buffer should be released"
    );
    assert!(
        gutter_weak.upgrade().is_none(),
        "line gutter should be released"
    );
}

fn exercise_gtk_window(
    application: &adw::Application,
) -> (
    gtk::glib::WeakRef<adw::ApplicationWindow>,
    gtk::glib::WeakRef<gtk::TextBuffer>,
    gtk::glib::WeakRef<gtk::Widget>,
) {
    let views = super::window::build_window_for_test(application);
    let window = views.window.upgrade().expect("window should be alive");
    let stack = views.stack.upgrade().expect("stack should be alive");
    assert_eq!(stack.visible_child_name().as_deref(), Some("import"));
    exercise_menu_actions(&window, &views);

    let mut markdown = String::from("# Interface flow\n\n");
    for line in 0..3_000 {
        markdown.push_str(&format!(
            "Line {line} verifies the generated editor output and its line gutter.\n\n"
        ));
    }
    let path = std::env::temp_dir().join(format!(
        "bellbird-ui-flow-{}-{}.md",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("system clock should be after Unix epoch")
            .as_nanos()
    ));
    fs::write(&path, markdown).expect("write local GTK fixture");

    let drop_target =
        find_drop_target(window.upcast_ref()).expect("landing page should accept file drops");
    drop_target
        .formats()
        .expect("drop target should declare formats");
    assert!(drop_target.actions().contains(gtk::gdk::DragAction::COPY));
    let import_started = Instant::now();
    let accepted = super::landing::handle_file_drop_for_test(&path, &views);
    assert!(accepted, "landing page should accept a local file drop");
    pump_main_context_until(|| views.state.borrow().imported.is_some());
    let import_ms = import_started.elapsed().as_secs_f64() * 1_000.0;
    let rss_after_import = process_rss_kb();
    assert_eq!(stack.visible_child_name().as_deref(), Some("result"));
    assert!(!views.spinner.upgrade().unwrap().is_visible());
    let code_view = find_widget_with_css_class(window.upcast_ref(), "latex-output")
        .expect("code view should be alive")
        .downcast::<gtk::TextView>()
        .expect("output widget should be a text view");
    let visible_lines = super::result::visible_line_numbers(&code_view);
    assert_eq!(visible_lines.first().map(|line| line.number), Some(1));
    assert!(visible_lines.len() < code_view.buffer().line_count() as usize);
    assert!(
        find_widget_with_css_class(window.upcast_ref(), "line-number-gutter")
            .is_some_and(|widget| widget.is::<gtk::DrawingArea>())
    );

    let imported_state = views.state.borrow();
    let imported = imported_state
        .imported
        .as_ref()
        .expect("import should be retained");
    let mut render_timings = Vec::new();
    for (index, template) in LatexTemplate::EXPORT_OPTIONS.iter().copied().enumerate() {
        let started = Instant::now();
        let rendered = render_imported(imported, template);
        render_timings.push((
            index,
            started.elapsed().as_secs_f64() * 1_000.0,
            rendered.output.len(),
        ));
    }
    drop(imported_state);

    let selector = views
        .template
        .upgrade()
        .expect("template selector should be alive");
    let mut outputs = Vec::new();
    let mut template_timings = Vec::new();
    for index in 0..LatexTemplate::EXPORT_OPTIONS.len() {
        let started = Instant::now();
        selector.set_selected(index as u32);
        let signal_ms = started.elapsed().as_secs_f64() * 1_000.0;
        let drain_started = Instant::now();
        drain_main_context();
        let drain_ms = drain_started.elapsed().as_secs_f64() * 1_000.0;
        let output = views.state.borrow().output.clone();
        assert_eq!(buffer_text(&views.code_buffer.upgrade().unwrap()), output);
        template_timings.push((
            index,
            started.elapsed().as_secs_f64() * 1_000.0,
            signal_ms,
            drain_ms,
        ));
        outputs.push(output);
    }
    assert_eq!(outputs.len(), 5);
    assert!(outputs.windows(2).all(|pair| pair[0] != pair[1]));

    let copy_button = views
        .copy_button
        .upgrade()
        .expect("copy button should be alive");
    let copy_started = Instant::now();
    copy_button.emit_clicked();
    let clipboard = gtk::gdk::Display::default()
        .expect("default display should be available")
        .clipboard();
    let clipboard_text = gtk::glib::MainContext::default()
        .block_on(clipboard.read_text_future())
        .expect("clipboard read should succeed")
        .expect("copy action should set clipboard text");
    assert_eq!(clipboard_text.as_str(), views.state.borrow().output);
    let copy_ms = copy_started.elapsed().as_secs_f64() * 1_000.0;

    let open_button = views
        .open_button
        .upgrade()
        .expect("open button should be alive after import");
    let export_button = views
        .export_button
        .upgrade()
        .expect("export button should be alive after import");
    assert!(open_button.is_sensitive());
    assert!(export_button.is_sensitive());

    let code_buffer = code_view.buffer();
    assert!(!code_buffer.enables_undo());
    let output_text = buffer_text(&code_buffer);
    code_buffer.set_text(&format!("first\n{}\nlast", "wrapped ".repeat(120)));
    drain_main_context();
    let wrapped_lines = super::result::visible_line_numbers(&code_view);
    let base_line_height = wrapped_lines
        .iter()
        .map(|line| line.height)
        .min()
        .expect("visible rows should have a height");
    assert_eq!(wrapped_lines.first().map(|line| line.number), Some(1));
    assert_eq!(wrapped_lines.get(1).map(|line| line.number), Some(2));
    assert_eq!(wrapped_lines.get(2).map(|line| line.number), Some(3));
    assert!(
        wrapped_lines
            .windows(2)
            .any(|pair| { pair[1].y - pair[0].y > base_line_height * 2 }),
        "wrapped paragraphs should leave blank gutter rows"
    );
    code_buffer.set_text(&output_text);
    drain_main_context();
    let adjustment = code_view
        .vadjustment()
        .expect("code view should be attached to a vertical adjustment");
    adjustment.set_value(adjustment.upper() - adjustment.page_size());
    drain_main_context();
    let scrolled_lines = super::result::visible_line_numbers(&code_view);
    assert!(scrolled_lines.first().is_some_and(|line| line.number > 1));
    adjustment.set_value(0.0);
    drain_main_context();

    let mut resource_document = Document::default();
    resource_document.resources.push(ResourceReference {
        source: "embedded-image.png".to_owned(),
    });
    let resource_import = ImportedFile {
        display_name: "resources.md".to_owned(),
        source: ImportedSource::Document(resource_document),
    };
    let resource_render = render_imported(&resource_import, LatexTemplate::Abnt);
    super::import::display_imported(&views, &resource_render);
    assert!(views.resource_notice.upgrade().unwrap().is_visible());

    let latex_source =
        "\\documentclass{article}\n\\begin{document}\nExisting LaTeX.\n\\end{document}\n";
    let latex_path = std::env::temp_dir().join(format!(
        "bellbird-ui-latex-{}-{}.tex",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("system clock should be after Unix epoch")
            .as_nanos()
    ));
    fs::write(&latex_path, latex_source).expect("write existing LaTeX fixture");
    let generation_before_replacement = views.state.borrow().import_generation;
    let previous_import = views.state.borrow().import_cancelled.clone();
    super::import::begin_import(path.clone(), &views);
    assert!(previous_import.load(std::sync::atomic::Ordering::Relaxed));
    assert_eq!(views.state.borrow().output.capacity(), 0);
    assert!(super::landing::handle_file_drop_for_test(
        &latex_path,
        &views
    ));
    pump_main_context_until(|| {
        views
            .state
            .borrow()
            .imported
            .as_ref()
            .is_some_and(|imported| imported.display_name.ends_with(".tex"))
    });
    assert_eq!(
        views.state.borrow().import_generation,
        generation_before_replacement.wrapping_add(2)
    );
    assert!(!selector.is_sensitive());
    assert_eq!(
        buffer_text(&views.code_buffer.upgrade().unwrap()),
        latex_source
    );
    assert!(!views.resource_notice.upgrade().unwrap().is_visible());
    copy_button.emit_clicked();
    let latex_clipboard = gtk::gdk::Display::default()
        .expect("default display should be available")
        .clipboard();
    let copied_latex = gtk::glib::MainContext::default()
        .block_on(latex_clipboard.read_text_future())
        .expect("clipboard read should succeed")
        .expect("copy action should set clipboard text");
    assert_eq!(copied_latex.as_str(), latex_source);

    let invalid_path = std::env::temp_dir().join(format!(
        "bellbird-ui-invalid-{}-{}.pdf",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("system clock should be after Unix epoch")
            .as_nanos()
    ));
    fs::write(&invalid_path, b"not a supported document").expect("write invalid fixture");
    assert!(super::landing::handle_file_drop_for_test(
        &invalid_path,
        &views
    ));
    pump_main_context_until(|| {
        stack.visible_child_name().as_deref() == Some("import")
            && !views.spinner.upgrade().unwrap().is_visible()
    });
    assert!(views.state.borrow().imported.is_none());
    assert!(!copy_button.is_sensitive());
    assert!(views.menu_button.upgrade().unwrap().is_visible());

    eprintln!(
        "UI_PROFILE action=markdown_drop_import elapsed_ms={import_ms:.3} rss_after_kib={rss_after_import}"
    );
    for (index, elapsed_ms, output_bytes) in render_timings {
        eprintln!(
            "UI_PROFILE action=render_template_{index} elapsed_ms={elapsed_ms:.3} output_bytes={output_bytes}"
        );
    }
    for (index, elapsed_ms, signal_ms, drain_ms) in template_timings {
        eprintln!(
            "UI_PROFILE action=template_{index} elapsed_ms={elapsed_ms:.3} signal_ms={signal_ms:.3} drain_ms={drain_ms:.3}"
        );
    }
    eprintln!("UI_PROFILE action=copy elapsed_ms={copy_ms:.3}");

    let _ = fs::remove_file(path);
    let _ = fs::remove_file(latex_path);
    let _ = fs::remove_file(invalid_path);
    let window_weak = window.downgrade();
    let buffer_weak = views.code_buffer.clone();
    let gutter_weak = find_widget_with_css_class(window.upcast_ref(), "line-number-gutter")
        .expect("line gutter should be alive")
        .downgrade();
    let pending_import = views.state.borrow().import_cancelled.clone();
    window.close();
    assert!(pending_import.load(std::sync::atomic::Ordering::Relaxed));
    assert!(views.dialog_cancellable.is_cancelled());
    (window_weak, buffer_weak, gutter_weak)
}

fn find_drop_target(widget: &gtk::Widget) -> Option<gtk::DropTarget> {
    let controllers = widget.observe_controllers();
    for index in 0..controllers.n_items() {
        if let Some(controller) = controllers.item(index)
            && let Ok(target) = controller.downcast::<gtk::DropTarget>()
        {
            return Some(target);
        }
    }
    let mut child = widget.first_child();
    while let Some(current) = child {
        if let Some(target) = find_drop_target(&current) {
            return Some(target);
        }
        child = current.next_sibling();
    }
    None
}

fn find_widget_with_css_class(widget: &gtk::Widget, class: &str) -> Option<gtk::Widget> {
    if widget.css_classes().iter().any(|current| current == class) {
        return Some(widget.clone());
    }
    let mut child = widget.first_child();
    while let Some(current) = child {
        if let Some(found) = find_widget_with_css_class(&current, class) {
            return Some(found);
        }
        child = current.next_sibling();
    }
    None
}

fn exercise_menu_actions(window: &adw::ApplicationWindow, views: &super::state::Views) {
    use adw::prelude::*;

    let menu_button = views
        .menu_button
        .upgrade()
        .expect("menu button should be alive");
    let popover = menu_button.popover().expect("menu should have a popover");
    popover.popup();
    drain_main_context();
    let content = popover.child().expect("menu should have content");
    let style_manager = adw::StyleManager::default();
    for (appearance, expected) in [
        (Appearance::Dark, adw::ColorScheme::ForceDark),
        (Appearance::Light, adw::ColorScheme::ForceLight),
        (Appearance::Automatic, adw::ColorScheme::Default),
    ] {
        let label = appearance.label();
        let choice = find_button_with_tooltip(&content, &label)
            .unwrap_or_else(|| panic!("menu should offer {label} appearance"));
        choice.emit_clicked();
        assert_eq!(style_manager.color_scheme(), expected);
        assert_eq!(super::appearance::load_appearance(), appearance);
    }

    let about_button = find_button_containing_label(&content, "About Bellbird")
        .expect("menu should offer About Bellbird");
    about_button.emit_clicked();
    pump_main_context_until(|| {
        find_label_text(window.upcast_ref(), "Report an issue").is_some()
            || gtk::Window::list_toplevels()
                .iter()
                .any(|toplevel| find_label_text(toplevel, "Report an issue").is_some())
    });
    let close_button = find_button_with_tooltip(window.upcast_ref(), "Close")
        .or_else(|| {
            gtk::Window::list_toplevels()
                .iter()
                .find_map(|toplevel| find_button_with_tooltip(toplevel, "Close"))
        })
        .expect("About dialog should offer Close");
    close_button.emit_clicked();
    drain_main_context();
}

fn find_button_with_tooltip(widget: &gtk::Widget, tooltip: &str) -> Option<gtk::Button> {
    if let Ok(button) = widget.clone().downcast::<gtk::Button>()
        && button.tooltip_text().as_deref() == Some(tooltip)
    {
        return Some(button);
    }
    let mut child = widget.first_child();
    while let Some(current) = child {
        if let Some(button) = find_button_with_tooltip(&current, tooltip) {
            return Some(button);
        }
        child = current.next_sibling();
    }
    None
}

fn find_button_containing_label(widget: &gtk::Widget, text: &str) -> Option<gtk::Button> {
    if let Ok(button) = widget.clone().downcast::<gtk::Button>()
        && find_label_text(button.upcast_ref(), text).is_some()
    {
        return Some(button);
    }
    let mut child = widget.first_child();
    while let Some(current) = child {
        if let Some(button) = find_button_containing_label(&current, text) {
            return Some(button);
        }
        child = current.next_sibling();
    }
    None
}

fn find_label_text(widget: &gtk::Widget, text: &str) -> Option<gtk::Label> {
    if let Ok(label) = widget.clone().downcast::<gtk::Label>()
        && label.text() == text
    {
        return Some(label);
    }
    let mut child = widget.first_child();
    while let Some(current) = child {
        if let Some(label) = find_label_text(&current, text) {
            return Some(label);
        }
        child = current.next_sibling();
    }
    None
}

fn pump_main_context_until(mut condition: impl FnMut() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(10);
    while !condition() {
        drain_main_context();
        assert!(Instant::now() < deadline, "GTK action timed out");
        thread::sleep(Duration::from_millis(2));
    }
    drain_main_context();
}

fn drain_main_context() {
    let context = gtk::glib::MainContext::default();
    while context.pending() {
        context.iteration(false);
    }
}

fn buffer_text(buffer: &gtk::TextBuffer) -> String {
    buffer
        .text(&buffer.start_iter(), &buffer.end_iter(), true)
        .to_string()
}

fn process_rss_kb() -> u64 {
    fs::read_to_string("/proc/self/status")
        .ok()
        .and_then(|status| {
            status
                .lines()
                .find(|line| line.starts_with("VmRSS:"))
                .and_then(|line| line.split_whitespace().nth(1))
                .and_then(|rss| rss.parse::<u64>().ok())
        })
        .unwrap_or_default()
}
