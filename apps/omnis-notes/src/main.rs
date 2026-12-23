//! OMNIS Notes - Markdown notes with search, tags, auto-save

use std::path::PathBuf;
use std::collections::HashMap;
use std::cell::RefCell;
use std::sync::Arc;
use std::time::Duration;

use adw::prelude::*;
use gio::prelude::*;
use glib::{clone, MainContext};
use gtk4::prelude::*;
use gtk4::subclass::prelude::ObjectSubclassIsExt;
use gtk4::{
    Application, ApplicationWindow, Box as GtkBox, Button, Entry, Label,
    ListBox, ListBoxRow, Orientation, Paned, ScrolledWindow, Stack,
    TextView, TextBuffer, TextTag, TextTagTable,
};
use pulldown_cmark::{Parser, Options, html};
use serde::{Deserialize, Serialize};
use uuid::Uuid;
use chrono::{DateTime, Local};

const NOTES_DIR: &str = "omnis-notes";

#[derive(Serialize, Deserialize, Clone, Debug)]
struct Note {
    id: String,
    title: String,
    content: String,
    tags: Vec<String>,
    created: DateTime<Local>,
    modified: DateTime<Local>,
}

#[derive(Serialize, Deserialize)]
struct NotesData {
    notes: Vec<Note>,
}

mod imp {
    use super::*;
    use gtk4::subclass::prelude::*;
    use adw::subclass::prelude::*;
    use glib::subclass::types::ObjectSubclassType;
    use std::cell::RefCell;

    #[derive(Default)]
    pub struct OmnisNotesWindow {
        pub sidebar: RefCell<Option<ListBox>>,
        pub editor: RefCell<Option<TextView>>,
        pub preview: RefCell<Option<TextView>>,
        pub search_entry: RefCell<Option<Entry>>,
        pub title_entry: RefCell<Option<Entry>>,
        pub tags_entry: RefCell<Option<Entry>>,
        pub notes: RefCell<HashMap<String, Note>>,
        pub current_note_id: RefCell<Option<String>>,
        pub auto_save_timer: RefCell<Option<glib::SourceId>>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for OmnisNotesWindow {
        const NAME: &'static str = "OmnisNotesWindow";
        type Type = super::OmnisNotesWindow;
        type ParentType = adw::ApplicationWindow;
    }

    impl ObjectImpl for OmnisNotesWindow {
        fn constructed(&self) {
            self.parent_constructed();
            self.obj().load_notes();
            self.obj().setup_ui();
        }
    }

    impl WidgetImpl for OmnisNotesWindow {}
    impl WindowImpl for OmnisNotesWindow {}
    impl ApplicationWindowImpl for OmnisNotesWindow {}
    impl AdwApplicationWindowImpl for OmnisNotesWindow {}
}

glib::wrapper! {
    pub struct OmnisNotesWindow(ObjectSubclass<imp::OmnisNotesWindow>)
        @extends adw::ApplicationWindow, gtk4::ApplicationWindow, gtk4::Window, gtk4::Widget,
        @implements gio::ActionGroup, gio::ActionMap, gtk4::Accessible, gtk4::Buildable,
                    gtk4::ConstraintTarget, gtk4::Native, gtk4::Root, gtk4::ShortcutManager;
}

impl OmnisNotesWindow {
    pub fn new(app: &Application) -> Self {
        glib::Object::builder().property("application", app).build()
    }

    fn bind_key(&self, shortcuts: &gtk4::ShortcutController, keys: &str, run: fn(&Self)) {
        let action = gtk4::CallbackAction::new(clone!(@weak self as window => @default-return glib::Propagation::Stop, move |_, _| {
            run(&window);
            glib::Propagation::Stop
        }));
        shortcuts.add_shortcut(gtk4::Shortcut::new(
            gtk4::ShortcutTrigger::parse_string(keys),
            Some(action),
        ));
    }

    fn setup_ui(&self) {
        let imp = self.imp();

        let main_box = GtkBox::new(Orientation::Horizontal, 0);
        main_box.add_css_class("main-container");
        self.set_content(Some(&main_box));

        // Sidebar
        let sidebar_box = GtkBox::new(Orientation::Vertical, 0);
        sidebar_box.set_size_request(280, -1);
        sidebar_box.add_css_class("sidebar");

        let header = gtk4::HeaderBar::new();
        header.add_css_class("flat");

        let new_btn = Button::from_icon_name("document-new-symbolic");
        new_btn.set_tooltip_text(Some("New Note (Ctrl+N)"));
        new_btn.add_css_class("flat");
        new_btn.connect_clicked(clone!(@weak self as window => move |_| {
            window.new_note();
        }));
        header.pack_start(&new_btn);

        let search_entry = Entry::new();
        search_entry.set_placeholder_text(Some("Search notes..."));
        search_entry.add_css_class("search-entry");
        search_entry.connect_changed(clone!(@weak self as window => move |entry| {
            window.filter_notes(entry.text().to_string());
        }));
        imp.search_entry.replace(Some(search_entry.clone()));
        header.set_title_widget(Some(&search_entry));

        sidebar_box.append(&header);

        let sidebar_list = ListBox::new();
        sidebar_list.set_selection_mode(gtk4::SelectionMode::Single);
        sidebar_list.add_css_class("notes-list");
        imp.sidebar.replace(Some(sidebar_list.clone()));

        let sidebar_scroll = ScrolledWindow::new();
        sidebar_scroll.set_child(Some(&sidebar_list));
        sidebar_scroll.set_vexpand(true);
        sidebar_box.append(&sidebar_scroll);

        // Editor area
        let editor_box = GtkBox::new(Orientation::Vertical, 0);
        editor_box.set_hexpand(true);
        editor_box.add_css_class("editor-area");

        let editor_header = gtk4::HeaderBar::new();
        editor_header.add_css_class("flat");

        let title_entry = Entry::new();
        title_entry.set_placeholder_text(Some("Note title"));
        title_entry.add_css_class("title-entry");
        title_entry.set_hexpand(true);
        title_entry.connect_changed(clone!(@weak self as window => move |entry| {
            window.update_title(entry.text().to_string());
        }));
        imp.title_entry.replace(Some(title_entry.clone()));
        editor_header.set_title_widget(Some(&title_entry));

        let tags_entry = Entry::new();
        tags_entry.set_placeholder_text(Some("Tags (comma-separated)"));
        tags_entry.add_css_class("tags-entry");
        tags_entry.connect_changed(clone!(@weak self as window => move |entry| {
            window.update_tags(entry.text().to_string());
        }));
        imp.tags_entry.replace(Some(tags_entry.clone()));
        editor_header.pack_end(&tags_entry);

        editor_box.append(&editor_header);

        let paned = Paned::new(Orientation::Horizontal);
        paned.set_vexpand(true);
        paned.set_hexpand(true);
        paned.set_wide_handle(true);

        // Editor
        let editor = TextView::new();
        editor.set_wrap_mode(gtk4::WrapMode::WordChar);
        editor.set_left_margin(16);
        editor.set_right_margin(16);
        editor.set_top_margin(16);
        editor.set_bottom_margin(16);
        editor.set_monospace(true);
        editor.buffer().connect_changed(clone!(@weak self as window => move |_| {
            window.on_content_changed();
        }));
        imp.editor.replace(Some(editor.clone()));

        let editor_scroll = ScrolledWindow::new();
        editor_scroll.set_child(Some(&editor));
        editor_scroll.set_vexpand(true);
        editor_scroll.set_hexpand(true);

        // Preview
        let preview = TextView::new();
        preview.set_editable(false);
        preview.set_wrap_mode(gtk4::WrapMode::WordChar);
        preview.set_left_margin(16);
        preview.set_right_margin(16);
        preview.set_top_margin(16);
        preview.set_bottom_margin(16);
        imp.preview.replace(Some(preview.clone()));

        let preview_scroll = ScrolledWindow::new();
        preview_scroll.set_child(Some(&preview));
        preview_scroll.set_vexpand(true);
        preview_scroll.set_hexpand(true);

        paned.set_start_child(Some(&editor_scroll));
        paned.set_end_child(Some(&preview_scroll));
        paned.set_position(600);

        editor_box.append(&paned);

        main_box.append(&sidebar_box);
        main_box.append(&editor_box);

        // Setup sidebar click
        sidebar_list.connect_row_activated(clone!(@weak self as window => move |_, row| {
            {
                let note_id = row.widget_name();
                window.load_note(&note_id);
            }
        }));

        // Keyboard shortcuts
        let shortcuts = gtk4::ShortcutController::new();
        self.bind_key(&shortcuts, "<ctrl>n", |w| { w.new_note() });
        self.bind_key(&shortcuts, "<ctrl>s", |w| { w.save_current_note() });
        self.bind_key(&shortcuts, "<ctrl>f", |w| { if let Some(e) = w.imp().search_entry.borrow().as_ref() { e.grab_focus(); } });
        self.add_controller(shortcuts);

        // Auto-save timer
        let timer = glib::timeout_add_local(Duration::from_secs(2), clone!(@weak self as window => @default-return glib::ControlFlow::Break, move || {
            window.auto_save();
            glib::ControlFlow::Continue
        }));
        *imp.auto_save_timer.borrow_mut() = Some(timer);

        // Load first note
        self.refresh_sidebar();
        let first_id = imp.notes.borrow().keys().next().cloned();
        if let Some(first_id) = first_id {
            self.load_note(&first_id);
        }
    }

    fn load_notes(&self) {
        let imp = self.imp();
        if let Some(dir) = dirs::data_local_dir() {
            let path = dir.join(NOTES_DIR).join("notes.json");
            if let Ok(json) = std::fs::read_to_string(path) {
                if let Ok(data) = serde_json::from_str::<NotesData>(&json) {
                    let mut map = HashMap::new();
                    for note in data.notes {
                        map.insert(note.id.clone(), note);
                    }
                    *imp.notes.borrow_mut() = map;
                }
            }
        }
    }

    fn save_notes(&self) {
        let imp = self.imp();
        let notes: Vec<Note> = imp.notes.borrow().values().cloned().collect();
        let data = NotesData { notes };
        if let Ok(json) = serde_json::to_string_pretty(&data) {
            if let Some(dir) = dirs::data_local_dir() {
                let path = dir.join(NOTES_DIR);
                let _ = std::fs::create_dir_all(&path);
                let _ = std::fs::write(path.join("notes.json"), json);
            }
        }
    }

    fn auto_save(&self) {
        let imp = self.imp();
        if imp.current_note_id.borrow().is_some() {
            self.save_current_note();
            self.save_notes();
        }
    }

    fn new_note(&self) {
        let imp = self.imp();
        let note = Note {
            id: Uuid::new_v4().to_string(),
            title: "Untitled".to_string(),
            content: String::new(),
            tags: Vec::new(),
            created: Local::now(),
            modified: Local::now(),
        };
        imp.notes.borrow_mut().insert(note.id.clone(), note.clone());
        self.refresh_sidebar();
        self.load_note(&note.id);
        self.save_notes();
    }

    fn load_note(&self, id: &str) {
        let imp = self.imp();
        // bind first: a borrow inside `if let` lasts the whole block, and setting
        // the text below re-enters and borrows the notes mutably
        let note = imp.notes.borrow().get(id).cloned();
        if let Some(note) = note {
            *imp.current_note_id.borrow_mut() = Some(id.to_string());

            if let Some(entry) = imp.title_entry.borrow().as_ref() {
                entry.set_text(&note.title);
            }
            if let Some(entry) = imp.tags_entry.borrow().as_ref() {
                entry.set_text(&note.tags.join(", "));
            }
            if let Some(editor) = imp.editor.borrow().as_ref() {
                let buffer = editor.buffer();
                buffer.set_text(&note.content);
            }
            self.update_preview(&note.content);
            self.refresh_sidebar();
        }
    }

    fn update_title(&self, title: String) {
        let imp = self.imp();
        if let Some(id) = imp.current_note_id.borrow().as_ref().cloned() {
            if let Some(note) = imp.notes.borrow_mut().get_mut(&id) {
                note.title = title;
                note.modified = Local::now();
            }
            self.refresh_sidebar();
        }
    }

    fn update_tags(&self, tags_str: String) {
        let imp = self.imp();
        if let Some(id) = imp.current_note_id.borrow().as_ref().cloned() {
            if let Some(note) = imp.notes.borrow_mut().get_mut(&id) {
                note.tags = tags_str.split(',').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect();
                note.modified = Local::now();
            }
        }
    }

    fn on_content_changed(&self) {
        let imp = self.imp();
        if let Some(editor) = imp.editor.borrow().as_ref() {
            {
                let buffer = editor.buffer();
                let content = buffer.text(&buffer.start_iter(), &buffer.end_iter(), false).to_string();
                self.update_preview(&content);
                if let Some(id) = imp.current_note_id.borrow().as_ref().cloned() {
                    if let Some(note) = imp.notes.borrow_mut().get_mut(&id) {
                        note.content = content;
                        note.modified = Local::now();
                    }
                }
            }
        }
    }

    fn update_preview(&self, content: &str) {
        let imp = self.imp();
        let parser = Parser::new_ext(content, Options::all());
        let mut html_output = String::new();
        html::push_html(&mut html_output, parser);

        if let Some(preview) = imp.preview.borrow().as_ref() {
            // Simple text preview for now
            let buffer = preview.buffer();
            buffer.set_text(&html_output);
        }
    }

    fn save_current_note(&self) {
        // Already saved in on_content_changed
    }

    fn filter_notes(&self, query: String) {
        let imp = self.imp();
        let sidebar = imp.sidebar.borrow();
        if let Some(list) = sidebar.as_ref() {
            // Filter logic would go here
        }
    }

    fn refresh_sidebar(&self) {
        let imp = self.imp();
        if let Some(list) = imp.sidebar.borrow().as_ref() {
            // Clear
            while let Some(child) = list.first_child() {
                list.remove(&child);
            }

            // Add notes
            let mut notes: Vec<Note> = imp.notes.borrow().values().cloned().collect();
            notes.sort_by(|a, b| b.modified.cmp(&a.modified));

            for note in notes {
                let row = ListBoxRow::new();
                row.set_widget_name(&note.id);
                row.add_css_class("note-row");

                let box_ = GtkBox::new(Orientation::Vertical, 4);
                box_.set_margin_top(8);
                box_.set_margin_bottom(8);
                box_.set_margin_start(12);
                box_.set_margin_end(12);

                let title = Label::new(Some(&note.title));
                title.set_xalign(0.0);
                title.add_css_class("note-title");
                box_.append(&title);

                let meta = Label::new(Some(&format!("{} • {}",
                    note.modified.format("%Y-%m-%d %H:%M"),
                    if note.tags.is_empty() { "".to_string() } else { format!("#{}", note.tags.join(" #")) }
                )));
                meta.set_xalign(0.0);
                meta.add_css_class("note-meta");
                box_.append(&meta);

                row.set_child(Some(&box_));
                list.append(&row);
            }
        }
    }
}

fn build_ui(application: &Application) -> OmnisNotesWindow {
    let window = OmnisNotesWindow::new(application);
    window.set_title(Some("OMNIS Notes"));
    window.set_default_size(1000, 700);

    let css_provider = gtk4::CssProvider::new();
    css_provider.load_from_data(include_str!("style.css"));
    if let Some(display) = gtk4::gdk::Display::default() {
        gtk4::style_context_add_provider_for_display(
            &display, &css_provider, gtk4::STYLE_PROVIDER_PRIORITY_APPLICATION,
        );
    }
    window
}

fn main() {
    let application = Application::builder()
        .application_id("org.omnis.notes")
        .build();

    application.connect_activate(|app| {
        adw::init().expect("libadwaita");
        adw::StyleManager::default().set_color_scheme(adw::ColorScheme::ForceDark);
        let window = build_ui(app);
        window.present();
    });
    application.run();
}