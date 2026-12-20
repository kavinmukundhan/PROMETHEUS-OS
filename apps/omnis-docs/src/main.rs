//! OMNIS Docs - Document viewer for PDF, TXT, EPUB
//! Minimalist, keyboard-driven, cyberpunk theme

use std::path::PathBuf;
use std::cell::RefCell;

use adw::prelude::*;
use gio::prelude::*;
use glib::clone;
use gtk4::prelude::*;
use gtk4::{
    Application, ApplicationWindow, Box as GtkBox, Button, Label,
    Orientation, ScrolledWindow, Stack, StackSwitcher,
    TextView, TextBuffer,
};
use poppler::Document as PopplerDocument;

mod imp {
    use super::*;
    use std::cell::RefCell;

    #[derive(Default)]
    pub struct OmnisDocsWindow {
        pub stack: RefCell<Option<Stack>>,
        pub pdf_view: RefCell<Option<gtk4::Widget>>,
        pub text_view: RefCell<Option<TextView>>,
        pub current_file: RefCell<Option<PathBuf>>,
        pub current_page: RefCell<u32>,
        pub total_pages: RefCell<u32>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for OmnisDocsWindow {
        const NAME: &'static str = "OmnisDocsWindow";
        type Type = super::OmnisDocsWindow;
        type ParentType = adw::ApplicationWindow;
    }

    impl ObjectImpl for OmnisDocsWindow {
        fn constructed(&self) {
            self.parent_constructed();
            self.obj().setup_ui();
        }
    }

    impl WidgetImpl for OmnisDocsWindow {}
    impl WindowImpl for OmnisDocsWindow {}
    impl ApplicationWindowImpl for OmnisDocsWindow {}
    impl AdwApplicationWindowImpl for OmnisDocsWindow {}
}

glib::wrapper! {
    pub struct OmnisDocsWindow(ObjectSubclass<imp::OmnisDocsWindow>)
        @extends adw::ApplicationWindow, gtk4::ApplicationWindow, gtk4::Window, gtk4::Widget,
        @implements gio::ActionGroup, gio::ActionMap, gtk4::Accessible, gtk4::Buildable,
                    gtk4::ConstraintTarget, gtk4::Native, gtk4::Root, gtk4::ShortcutManager;
}

impl OmnisDocsWindow {
    fn setup_ui(&self) {
        let imp = self.imp();

        let main_box = GtkBox::new(Orientation::Vertical, 0);
        main_box.add_css_class("main-container");
        self.set_content(Some(&main_box));

        // Header
        let header = gtk4::HeaderBar::new();
        header.add_css_class("headerbar");

        let title = Label::new(Some("OMNIS Docs"));
        title.add_css_class("title-label");
        header.set_title_widget(Some(&title));

        let open_btn = Button::from_icon_name("document-open-symbolic");
        open_btn.set_tooltip_text(Some("Open (Ctrl+O)"));
        open_btn.add_css_class("flat");
        header.pack_start(&open_btn);

        let prev_page_btn = Button::from_icon_name("go-previous-symbolic");
        prev_page_btn.set_tooltip_text(Some("Previous Page (Left)"));
        prev_page_btn.add_css_class("flat");
        header.pack_start(&prev_page_btn);

        let next_page_btn = Button::from_icon_name("go-next-symbolic");
        next_page_btn.set_tooltip_text(Some("Next Page (Right)"));
        next_page_btn.add_css_class("flat");
        header.pack_start(&next_page_btn);

        let page_label = Label::new(Some("Page - / -"));
        page_label.add_css_class("page-label");
        header.pack_start(&page_label);

        let zoom_in_btn = Button::from_icon_name("zoom-in-symbolic");
        zoom_in_btn.set_tooltip_text(Some("Zoom In (+)"));
        zoom_in_btn.add_css_class("flat");
        header.pack_end(&zoom_in_btn);

        let zoom_out_btn = Button::from_icon_name("zoom-out-symbolic");
        zoom_out_btn.set_tooltip_text(Some("Zoom Out (-)"));
        zoom_out_btn.add_css_class("flat");
        header.pack_end(&zoom_out_btn);

        let fit_btn = Button::from_icon_name("zoom-fit-best-symbolic");
        fit_btn.set_tooltip_text(Some("Fit Width (F)"));
        fit_btn.add_css_class("flat");
        header.pack_end(&fit_btn);

        main_box.append(&header);

        // Stack for different viewers
        let stack = Stack::new();
        stack.set_vexpand(true);
        stack.set_hexpand(true);
        imp.stack.replace(Some(stack.clone()));

        // PDF viewer placeholder (would use poppler rendering to Cairo surface)
        let pdf_scrolled = ScrolledWindow::new();
        pdf_scrolled.set_policy(gtk4::PolicyType::Automatic, gtk4::PolicyType::Automatic);
        let pdf_placeholder = Label::new(Some("PDF Viewer\n(Ctrl+O to open a PDF)"));
        pdf_placeholder.add_css_class("placeholder");
        pdf_scrolled.set_child(Some(&pdf_placeholder));
        stack.add_titled(&pdf_scrolled, Some("pdf"), "PDF");

        // Text viewer
        let text_scrolled = ScrolledWindow::new();
        text_scrolled.set_policy(gtk4::PolicyType::Automatic, gtk4::PolicyType::Automatic);
        let text_view = TextView::new();
        text_view.set_editable(false);
        text_view.set_wrap_mode(gtk4::WrapMode::WordChar);
        text_view.set_left_margin(24);
        text_view.set_right_margin(24);
        text_view.set_top_margin(16);
        text_view.set_bottom_margin(16);
        text_scrolled.set_child(Some(&text_view));
        imp.text_view.replace(Some(text_view.clone()));
        stack.add_titled(&text_scrolled, Some("text"), "Text");

        main_box.append(&stack);

        // Connect signals
        open_btn.connect_clicked(clone!(@weak self as window => move |_| {
            window.open_file_dialog();
        }));

        prev_page_btn.connect_clicked(clone!(@weak self as window => move |_| {
            window.prev_page();
        }));

        next_page_btn.connect_clicked(clone!(@weak self as window => move |_| {
            window.next_page();
        }));

        // Keyboard shortcuts
        let shortcuts = gtk4::ShortcutController::new();
        shortcuts.add_shortcut(gtk4::Shortcut::new(
            gtk4::ShortcutTrigger::parse_string("<ctrl>o").unwrap(),
            gtk4::ShortcutAction::parse_string("window.open").unwrap(),
        ));
        shortcuts.add_shortcut(gtk4::Shortcut::new(
            gtk4::ShortcutTrigger::parse_string("Left").unwrap(),
            gtk4::ShortcutAction::parse_string("window.prev-page").unwrap(),
        ));
        shortcuts.add_shortcut(gtk4::Shortcut::new(
            gtk4::ShortcutTrigger::parse_string("Right").unwrap(),
            gtk4::ShortcutAction::parse_string("window.next-page").unwrap(),
        ));
        shortcuts.add_shortcut(gtk4::Shortcut::new(
            gtk4::ShortcutTrigger::parse_string("plus").unwrap(),
            gtk4::ShortcutAction::parse_string("window.zoom-in").unwrap(),
        ));
        shortcuts.add_shortcut(gtk4::Shortcut::new(
            gtk4::ShortcutTrigger::parse_string("minus").unwrap(),
            gtk4::ShortcutAction::parse_string("window.zoom-out").unwrap(),
        ));
        shortcuts.add_shortcut(gtk4::Shortcut::new(
            gtk4::ShortcutTrigger::parse_string("f").unwrap(),
            gtk4::ShortcutAction::parse_string("window.fit").unwrap(),
        ));
        self.add_controller(shortcuts);
    }

    fn open_file_dialog(&self) {
        let dialog = gtk4::FileChooserNative::new(
            Some("Open Document"),
            Some(self),
            gtk4::FileChooserAction::Open,
            Some("Open"),
            Some("Cancel"),
        );

        let pdf_filter = gtk4::FileFilter::new();
        pdf_filter.set_name(Some("PDF Documents"));
        pdf_filter.add_mime_type("application/pdf");
        dialog.add_filter(&pdf_filter);

        let text_filter = gtk4::FileFilter::new();
        text_filter.set_name(Some("Text Files"));
        text_filter.add_mime_type("text/plain");
        text_filter.add_pattern("*.txt");
        text_filter.add_pattern("*.md");
        text_filter.add_pattern("*.log");
        dialog.add_filter(&text_filter);

        let epub_filter = gtk4::FileFilter::new();
        epub_filter.set_name(Some("EPUB Documents"));
        epub_filter.add_mime_type("application/epub+zip");
        dialog.add_filter(&epub_filter);

        let all_filter = gtk4::FileFilter::new();
        all_filter.set_name(Some("All Supported"));
        all_filter.add_mime_type("application/pdf");
        all_filter.add_mime_type("text/plain");
        all_filter.add_mime_type("application/epub+zip");
        dialog.add_filter(&all_filter);

        dialog.connect_response(clone!(@weak self as window => move |dialog, response| {
            if response == gtk4::ResponseType::Accept {
                if let Some(path) = dialog.file().and_then(|file| file.path()) {
                    window.load_document(&path);
                }
            }
            dialog.hide();
        }));
        dialog.show();
    }

    fn load_document(&self, path: &std::path::Path) {
        let imp = self.imp();
        *imp.current_file.borrow_mut() = Some(path.to_path_buf());

        let ext = path.extension().and_then(|s| s.to_str()).unwrap_or("").to_lowercase();

        match ext.as_str() {
            "pdf" => self.load_pdf(path),
            "txt" | "md" | "log" => self.load_text(path),
            "epub" => self.load_epub(path),
            _ => self.load_text(path),
        }
    }

    fn load_pdf(&self, path: &std::path::Path) {
        let imp = self.imp();
        match PopplerDocument::from_file(path.to_str().unwrap_or(""), None) {
            Ok(doc) => {
                let pages = doc.n_pages();
                *imp.total_pages.borrow_mut() = pages;
                *imp.current_page.borrow_mut() = 0;

                if let Some(stack) = imp.stack.borrow().as_ref() {
                    stack.set_visible_child_name("pdf");
                }
                // Render first page (simplified - would use Cairo)
                println!("Loaded PDF: {} pages", pages);
            }
            Err(e) => {
                eprintln!("Failed to load PDF: {}", e);
            }
        }
    }

    fn load_text(&self, path: &std::path::Path) {
        let imp = self.imp();
        match std::fs::read_to_string(path) {
            Ok(content) => {
                if let Some(text_view) = imp.text_view.borrow().as_ref() {
                    if let Some(buffer) = text_view.buffer() {
                        buffer.set_text(&content);
                    }
                }
                if let Some(stack) = imp.stack.borrow().as_ref() {
                    stack.set_visible_child_name("text");
                }
            }
            Err(e) => {
                eprintln!("Failed to load text: {}", e);
            }
        }
    }

    fn load_epub(&self, path: &std::path::Path) {
        // EPUB loading would use epub crate
        // For now, show placeholder
        let imp = self.imp();
        if let Some(text_view) = imp.text_view.borrow().as_ref() {
            if let Some(buffer) = text_view.buffer() {
                buffer.set_text("EPUB support coming soon...\nUse calibre or Firefox for now.");
            }
        }
        if let Some(stack) = imp.stack.borrow().as_ref() {
            stack.set_visible_child_name("text");
        }
    }

    fn prev_page(&self) {
        let imp = self.imp();
        let mut page = *imp.current_page.borrow();
        if page > 0 {
            page -= 1;
            *imp.current_page.borrow_mut() = page;
            // Render page
        }
    }

    fn next_page(&self) {
        let imp = self.imp();
        let mut page = *imp.current_page.borrow();
        let total = *imp.total_pages.borrow();
        if page + 1 < total {
            page += 1;
            *imp.current_page.borrow_mut() = page;
            // Render page
        }
    }
}

fn build_ui(application: &Application) -> OmnisDocsWindow {
    let window = OmnisDocsWindow::new(application);
    window.set_title(Some("OMNIS Docs"));
    window.set_default_size(900, 700);

    let css_provider = gtk4::CssProvider::new();
    css_provider.load_from_data(include_str!("style.css"));
    if let Some(display) = gtk4::gdk::Display::default() {
        gtk4::style_context_add_provider_for_display(
            &display,
            &css_provider,
            gtk4::STYLE_PROVIDER_PRIORITY_APPLICATION,
        );
    }

    window
}

fn main() {
    let application = Application::builder()
        .application_id("org.omnis.docs")
        .build();

    application.connect_activate(|app| {
        let window = build_ui(app);
        window.present();
    });

    application.run();
}