#[cfg(test)]
use std::fmt::Write as _;

use super::state::Views;
use adw::prelude::*;
use bellbird::conversion::ImportedSource;
use bellbird::document::LatexTemplate;
use bellbird::i18n::tr;

pub(super) struct ResultWidgets {
    pub(super) file_name: gtk::Label,
    pub(super) template: gtk::DropDown,
    pub(super) spinner: gtk::Spinner,
    pub(super) status: gtk::Label,
    pub(super) resource_notice: gtk::Label,
    pub(super) code_buffer: gtk::TextBuffer,
    pub(super) code_view: gtk::TextView,
    pub(super) copy_button: gtk::Button,
    pub(super) export_button: gtk::Button,
}

pub(super) fn build_result() -> (gtk::Widget, ResultWidgets) {
    let page = gtk::Box::new(gtk::Orientation::Vertical, 12);
    page.set_margin_top(18);
    page.set_margin_bottom(18);
    page.set_margin_start(18);
    page.set_margin_end(18);
    page.set_vexpand(true);

    let details = gtk::Box::new(gtk::Orientation::Horizontal, 12);
    let file_name = gtk::Label::new(None);
    file_name.set_hexpand(true);
    file_name.set_halign(gtk::Align::Start);
    file_name.set_ellipsize(gtk::pango::EllipsizeMode::Middle);
    file_name.set_selectable(true);
    details.append(&file_name);
    let template = build_template_selector();
    let template_accessible = tr("LaTeX style");
    template.update_property(&[gtk::accessible::Property::Label(&template_accessible)]);
    details.append(&template);
    page.append(&details);

    let progress = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    let spinner = gtk::Spinner::new();
    spinner.set_visible(false);
    let status = gtk::Label::new(None);
    status.set_halign(gtk::Align::Start);
    progress.append(&spinner);
    progress.append(&status);
    page.append(&progress);

    let resource_notice = gtk::Label::new(Some(&tr(
        "Images and attached resources are omitted from LaTeX output; image descriptions are kept when available.",
    )));
    resource_notice.set_wrap(true);
    resource_notice.set_halign(gtk::Align::Start);
    resource_notice.add_css_class("warning");
    resource_notice.set_visible(false);
    page.append(&resource_notice);

    let code_buffer = gtk::TextBuffer::new(None);
    code_buffer.set_enable_undo(false);
    let code_view = gtk::TextView::new();
    code_view.set_buffer(Some(&code_buffer));
    code_view.set_editable(false);
    code_view.set_cursor_visible(true);
    code_view.set_monospace(true);
    code_view.set_wrap_mode(gtk::WrapMode::WordChar);
    code_view.set_hexpand(true);
    code_view.set_vexpand(true);
    code_view.set_halign(gtk::Align::Fill);
    code_view.add_css_class("latex-output");
    code_view.set_left_margin(15);
    code_view.set_right_margin(15);
    code_view.set_top_margin(15);
    code_view.set_bottom_margin(15);
    let output_accessible = tr("LaTeX output");
    code_view.update_property(&[
        gtk::accessible::Property::Label(&output_accessible),
        gtk::accessible::Property::ReadOnly(true),
    ]);
    let line_number_gutter = gtk::DrawingArea::new();
    line_number_gutter.set_content_width(74);
    line_number_gutter.set_hexpand(false);
    line_number_gutter.set_vexpand(true);
    line_number_gutter.add_css_class("line-number-gutter");
    let line_numbers_accessible = tr("Line numbers");
    line_number_gutter.update_property(&[
        gtk::accessible::Property::Label(&line_numbers_accessible),
        gtk::accessible::Property::ReadOnly(true),
    ]);
    let editor = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    editor.set_hexpand(true);
    editor.set_vexpand(true);
    let scroller = gtk::ScrolledWindow::new();
    scroller.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
    scroller.set_hexpand(true);
    scroller.set_vexpand(true);
    scroller.set_child(Some(&code_view));
    editor.append(&line_number_gutter);
    editor.append(&scroller);

    let view_for_gutter = code_view.downgrade();
    line_number_gutter.set_draw_func(move |gutter, context, width, _height| {
        if let Some(view) = view_for_gutter.upgrade() {
            draw_line_numbers(gutter, context, width, &view);
        }
    });
    let gutter_for_buffer_change = line_number_gutter.downgrade();
    code_buffer.connect_changed(move |_| {
        if let Some(gutter) = gutter_for_buffer_change.upgrade() {
            gutter.queue_draw();
        }
    });
    let gutter_for_scroll = line_number_gutter.downgrade();
    scroller.vadjustment().connect_value_changed(move |_| {
        if let Some(gutter) = gutter_for_scroll.upgrade() {
            gutter.queue_draw();
        }
    });
    let gutter_for_resize = line_number_gutter.downgrade();
    code_view.connect_notify_local(Some("width"), move |_, _| {
        if let Some(gutter) = gutter_for_resize.upgrade() {
            gutter.queue_draw();
        }
    });

    let output_frame = gtk::Frame::new(None);
    output_frame.add_css_class("latex-output-frame");
    output_frame.set_child(Some(&editor));
    output_frame.set_hexpand(true);
    output_frame.set_vexpand(true);
    page.append(&output_frame);

    let footer = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    footer.set_halign(gtk::Align::End);
    let export_button = gtk::Button::with_label(&tr("Export LaTeX"));
    export_button.set_sensitive(false);
    footer.append(&export_button);
    let copy_button = gtk::Button::with_label(&tr("Copy LaTeX"));
    copy_button.add_css_class("suggested-action");
    copy_button.set_sensitive(false);
    footer.append(&copy_button);
    page.append(&footer);

    (
        page.upcast(),
        ResultWidgets {
            file_name,
            template,
            spinner,
            status,
            resource_notice,
            code_buffer,
            code_view,
            copy_button,
            export_button,
        },
    )
}

fn build_template_selector() -> gtk::DropDown {
    let labels = LatexTemplate::EXPORT_OPTIONS
        .iter()
        .map(|template| tr(template.label()))
        .collect::<Vec<_>>();
    let label_refs = labels.iter().map(String::as_str).collect::<Vec<_>>();
    let template = gtk::DropDown::from_strings(&label_refs);
    template.set_selected(0);
    template
}

pub(super) fn selected_template(views: &Views) -> LatexTemplate {
    views
        .template
        .upgrade()
        .map(|template| selected_template_from_index(template.selected()))
        .unwrap_or(LatexTemplate::Abnt)
}

pub(super) fn selected_template_from_index(index: u32) -> LatexTemplate {
    LatexTemplate::EXPORT_OPTIONS
        .get(index as usize)
        .copied()
        .unwrap_or(LatexTemplate::Abnt)
}

#[cfg(test)]
pub(super) fn line_number_text(content: &str) -> String {
    let count = content.lines().count().max(1);
    let capacity = number_character_count(count).saturating_add(count.saturating_sub(1));
    let mut output = String::with_capacity(capacity);
    for line in 1..=count {
        if line > 1 {
            output.push('\n');
        }
        write!(output, "{line}").expect("writing to a String cannot fail");
    }
    output
}

#[cfg(test)]
pub(super) fn line_number_text_for_wrapped_rows(wrapped_rows: &[usize]) -> String {
    if wrapped_rows.is_empty() {
        return String::new();
    }
    let total_rows = wrapped_rows
        .iter()
        .fold(0usize, |total, rows| total.saturating_add((*rows).max(1)));
    let capacity =
        number_character_count(wrapped_rows.len()).saturating_add(total_rows.saturating_sub(1));
    let mut output = String::with_capacity(capacity);
    let mut first = true;
    for (index, visual_rows) in wrapped_rows.iter().enumerate() {
        for row in 0..(*visual_rows).max(1) {
            if !first {
                output.push('\n');
            }
            if row == 0 {
                write!(output, "{}", index + 1).expect("writing to a String cannot fail");
            }
            first = false;
        }
    }
    output
}

#[cfg(test)]
fn number_character_count(count: usize) -> usize {
    let mut total = 0usize;
    let mut first = 1usize;
    let mut digits = 1usize;
    while first <= count {
        let last = first
            .checked_mul(10)
            .map(|next| next - 1)
            .unwrap_or(usize::MAX)
            .min(count);
        let numbers = last - first + 1;
        total = total.saturating_add(numbers.saturating_mul(digits));
        if last == count {
            break;
        }
        first = last + 1;
        digits += 1;
    }
    total
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct VisibleLineNumber {
    pub(super) number: usize,
    pub(super) y: i32,
    pub(super) height: i32,
}

pub(super) fn visible_line_numbers(view: &gtk::TextView) -> Vec<VisibleLineNumber> {
    let buffer = view.buffer();
    let visible = view.visible_rect();
    if visible.height() <= 0 {
        return Vec::new();
    }

    let visible_bottom = visible.y() + visible.height();
    let (first_visible, _) = view.line_at_y(visible.y());
    let mut line = first_visible.line();
    let line_count = buffer.line_count();
    let mut numbers = Vec::new();
    while line < line_count {
        let Some(mut iter) = buffer.iter_at_line(line) else {
            break;
        };
        iter.set_line_offset(0);
        let location = view.iter_location(&iter);
        if location.y() >= visible_bottom {
            break;
        }
        if location.y() >= visible.y() && location.height() > 0 {
            numbers.push(VisibleLineNumber {
                number: line as usize + 1,
                y: location.y() - visible.y(),
                height: location.height(),
            });
        }
        line += 1;
    }
    numbers
}

fn draw_line_numbers(
    gutter: &gtk::DrawingArea,
    context: &gtk::cairo::Context,
    width: i32,
    view: &gtk::TextView,
) {
    let layout = gutter.create_pango_layout(None);
    #[allow(deprecated)]
    let style = gutter.style_context();
    for visible_line in visible_line_numbers(view) {
        let text = visible_line.number.to_string();
        layout.set_text(&text);
        let (text_width, text_height) = layout.pixel_size();
        let x = (width - 10 - text_width).max(0);
        let y = visible_line.y + (visible_line.height - text_height).max(0) / 2;
        #[allow(deprecated)]
        gtk::render_layout(&style, context, f64::from(x), f64::from(y), &layout);
    }
}

pub(super) fn template_selector_enabled(source: Option<&ImportedSource>) -> bool {
    !matches!(source, Some(ImportedSource::ExistingLatex(_)))
}

pub(super) fn show_toast(views: &Views, message: &str) {
    if let Some(overlay) = views.toast_overlay.upgrade() {
        overlay.add_toast(adw::Toast::new(message));
    }
}
