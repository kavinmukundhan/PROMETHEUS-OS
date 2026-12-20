//! OMNIS Image - Minimalist image viewer for OMNIS OS

use std::path::{Path, PathBuf};
use std::cell::RefCell;

use adw::prelude::*;
use gio::prelude::*;
use glib::{clone, subclass::Signal};
use gtk4::prelude::*;
use gtk4::{
    Application, ApplicationWindow, Box as GtkBox, Button, GestureClick,
    Label, Orientation, Picture, ScrolledWindow, Separator, FileChooserNative, FileChooserAction,
    DropTarget, gdk,
};
use gdk_pixbuf::Pixbuf;

mod imp {
    use super::*;
    use glib::subclass::types::ObjectSubclassType;
    use std::cell::RefCell;

    #[derive(Default)]
    pub struct OmnisImageWindow {
        pub picture: RefCell<Option<Picture>>,
        pub filename_label: RefCell<Option<Label>>,
        pub dimensions_label: RefCell<Option<Label>>,
        pub zoom_label: RefCell<Option<Label>>,
        pub current_image: RefCell<Option<PathBuf>>,
        pub current_dir: RefCell<Option<PathBuf>>,
        pub image_files: RefCell<Vec<PathBuf>>,
        pub current_index: RefCell<usize>,
        pub zoom_level: RefCell<f64>,
        pub rotation: RefCell<i32>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for OmnisImageWindow {
        const NAME: &'static str = "OmnisImageWindow";
        type Type = super::OmnisImageWindow;
        type ParentType = adw::ApplicationWindow;
    }

    impl ObjectImpl for OmnisImageWindow {
        fn constructed(&self) {
            self.parent_constructed();
            self.obj().setup_ui();
        }
    }

    impl WidgetImpl for OmnisImageWindow {}
    impl WindowImpl for OmnisImageWindow {}
    impl ApplicationWindowImpl for OmnisImageWindow {}
    impl AdwApplicationWindowImpl for OmnisImageWindow {}
}

glib::wrapper! {
    pub struct OmnisImageWindow(ObjectSubclass<imp::OmnisImageWindow>)
        @extends adw::ApplicationWindow, gtk4::ApplicationWindow, gtk4::Window, gtk4::Widget,
        @implements gio::ActionGroup, gio::ActionMap, gtk4::Accessible, gtk4::Buildable,
                    gtk4::ConstraintTarget, gtk4::Native, gtk4::Root, gtk4::ShortcutManager;
}

impl OmnisImageWindow {
    fn setup_ui(&self) {
        let imp = self.imp();

        let main_box = GtkBox::new(Orientation::Vertical, 0);
        main_box.add_css_class("main-container");
        self.set_content(Some(&main_box));

        // Header
        let header = gtk4::HeaderBar::new();
        header.add_css_class("headerbar");

        let title = Label::new(Some("OMNIS Image"));
        title.add_css_class("title-label");
        header.set_title_widget(Some(&title));

        let open_btn = Button::from_icon_name("document-open-symbolic");
        open_btn.set_tooltip_text(Some("Open (Ctrl+O)"));
        open_btn.add_css_class("flat");
        header.pack_start(&open_btn);

        let zoom_in_btn = Button::from_icon_name("zoom-in-symbolic");
        zoom_in_btn.set_tooltip_text(Some("Zoom In (+)"));
        zoom_in_btn.add_css_class("flat");
        zoom_in_btn.connect_clicked(clone!(@weak self as window => move |_| {
            window.zoom(1.25);
        }));
        header.pack_start(&zoom_in_btn);

        let zoom_out_btn = Button::from_icon_name("zoom-out-symbolic");
        zoom_out_btn.set_tooltip_text(Some("Zoom Out (-)"));
        zoom_out_btn.add_css_class("flat");
        zoom_out_btn.connect_clicked(clone!(@weak self as window => move |_| {
            window.zoom(0.8);
        }));
        header.pack_start(&zoom_out_btn);

        let fit_btn = Button::from_icon_name("zoom-fit-best-symbolic");
        fit_btn.set_tooltip_text(Some("Fit to Window (F)"));
        fit_btn.add_css_class("flat");
        fit_btn.connect_clicked(clone!(@weak self as window => move |_| {
            window.fit_to_window();
        }));
        header.pack_start(&fit_btn);

        let rotate_btn = Button::from_icon_name("object-rotate-right-symbolic");
        rotate_btn.set_tooltip_text(Some("Rotate (R)"));
        rotate_btn.add_css_class("flat");
        rotate_btn.connect_clicked(clone!(@weak self as window => move |_| {
            window.rotate(90);
        }));
        header.pack_end(&rotate_btn);

        main_box.append(&header);

        // Picture
        let picture = Picture::new();
        picture.set_can_shrink(true);
        picture.set_keep_aspect_ratio(true);
        picture.add_css_class("image-view");
        imp.picture.replace(Some(picture.clone()));

        let scrolled = ScrolledWindow::new();
        scrolled.set_child(Some(&picture));
        scrolled.set_vexpand(true);
        scrolled.set_hexpand(true);
        scrolled.set_policy(gtk4::PolicyType::Automatic, gtk4::PolicyType::Automatic);
        main_box.append(&scrolled);

        // Status bar
        let status_box = GtkBox::new(Orientation::Horizontal, 16);
        status_box.set_margin_top(8);
        status_box.set_margin_bottom(8);
        status_box.set_margin_start(16);
        status_box.set_margin_end(16);
        status_box.add_css_class("status-bar");

        let filename_label = Label::new(Some("No image loaded"));
        filename_label.add_css_class("status-label");
        filename_label.set_xalign(0.0);
        filename_label.set_hexpand(true);
        imp.filename_label.replace(Some(filename_label.clone()));

        let dimensions_label = Label::new(Some(""));
        dimensions_label.add_css_class("status-label");
        imp.dimensions_label.replace(Some(dimensions_label.clone()));

        let zoom_label = Label::new(Some("100%"));
        zoom_label.add_css_class("status-label");
        zoom_label.add_css_class("zoom-label");
        imp.zoom_label.replace(Some(zoom_label.clone()));

        status_box.append(&filename_label);
        status_box.append(&dimensions_label);
        status_box.append(&zoom_label);

        main_box.append(&status_box);

        // Signals
        open_btn.connect_clicked(clone!(@weak self as window => move |_| {
            window.open_file_dialog();
        }));

        // Scroll zoom
        let scroll_controller = gtk4::EventControllerScroll::new(
            gtk4::EventControllerScrollFlags::VERTICAL | gtk4::EventControllerScrollFlags::DISCRETE
        );
        scroll_controller.connect_scroll(clone!(@weak self as window => move |_, _, dy| {
            if dy < 0.0 { window.zoom(1.1); } else { window.zoom(0.9); }
            glib::Propagation::Stop
        }));
        scrolled.add_controller(scroll_controller);

        // Keyboard shortcuts
        let shortcuts = gtk4::ShortcutController::new();
        shortcuts.add_shortcut(gtk4::Shortcut::new(
            gtk4::ShortcutTrigger::parse_string("<ctrl>o").unwrap(),
            gtk4::ShortcutAction::parse_string("window.open").unwrap(),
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
        shortcuts.add_shortcut(gtk4::Shortcut::new(
            gtk4::ShortcutTrigger::parse_string("r").unwrap(),
            gtk4::ShortcutAction::parse_string("window.rotate").unwrap(),
        ));
        shortcuts.add_shortcut(gtk4::Shortcut::new(
            gtk4::ShortcutTrigger::parse_string("Left").unwrap(),
            gtk4::ShortcutAction::parse_string("window.prev").unwrap(),
        ));
        shortcuts.add_shortcut(gtk4::Shortcut::new(
            gtk4::ShortcutTrigger::parse_string("Right").unwrap(),
            gtk4::ShortcutAction::parse_string("window.next").unwrap(),
        ));
        self.add_controller(shortcuts);

        // Drag & drop
        let drop_target = DropTarget::new(gdk::FileList::static_type(), gdk::DragAction::COPY);
        drop_target.connect_drop(clone!(@weak self as window => move |_, value, _, _| {
            if let Ok(files) = value.get::<gdk::FileList>() {
                for file in files.iter() {
                    if let Some(path) = file.path() {
                        if Self::is_image_file(&path) {
                            window.load_image(&path);
                            break;
                        }
                    }
                }
            }
            glib::Propagation::Stop
        }));
        picture.add_controller(drop_target);

        // Click for next/prev
        let click = GestureClick::new();
        click.set_button(0);
        click.connect_pressed(clone!(@weak self as window => move |_, _, x, _| {
            if let Some(pic) = window.imp().picture.borrow().as_ref() {
                let width = pic.width() as f64;
                if x < width / 3.0 { window.prev_image(); }
                else if x > 2.0 * width / 3.0 { window.next_image(); }
            }
        }));
        picture.add_controller(click);
    }

    fn open_file_dialog(&self) {
        let dialog = FileChooserNative::new(
            Some("Open Image"),
            Some(self),
            FileChooserAction::Open,
            Some("Open"),
            Some("Cancel"),
        );
        let filter = gtk4::FileFilter::new();
        filter.set_name(Some("Images"));
        filter.add_mime_type("image/png");
        filter.add_mime_type("image/jpeg");
        filter.add_mime_type("image/webp");
        filter.add_mime_type("image/bmp");
        filter.add_mime_type("image/tiff");
        filter.add_mime_type("image/gif");
        filter.add_mime_type("image/svg+xml");
        dialog.add_filter(&filter);

        dialog.connect_response(clone!(@weak self as window => move |dialog, response| {
            if response == gtk4::ResponseType::Accept {
                if let Some(path) = dialog.file().and_then(|file| file.path()) {
                    window.load_image(&path);
                }
            }
            dialog.hide();
        }));
        dialog.show();
    }

    fn load_image(&self, path: &Path) {
        let imp = self.imp();

        let pixbuf = match Pixbuf::from_file(path) {
            Ok(p) => p,
            Err(e) => { eprintln!("Failed to load image: {}", e); return; }
        };

        if let Some(picture) = imp.picture.borrow().as_ref() {
            picture.set_pixbuf(Some(&pixbuf));
        }

        *imp.current_image.borrow_mut() = Some(path.to_path_buf());
        *imp.current_dir.borrow_mut() = path.parent().map(|p| p.to_path_buf());
        self.scan_directory(path.parent().unwrap_or(Path::new(".")));

        if let Some(label) = imp.filename_label.borrow().as_ref() {
            label.set_text(path.file_name().unwrap().to_str().unwrap_or(""));
        }
        if let Some(label) = imp.dimensions_label.borrow().as_ref() {
            label.set_text(&format!("{} × {}", pixbuf.width(), pixbuf.height()));
        }
        if let Some(label) = imp.zoom_label.borrow().as_ref() {
            label.set_text("100%");
        }

        *imp.zoom_level.borrow_mut() = 1.0;
        *imp.rotation.borrow_mut() = 0;
        *imp.current_index.borrow_mut() = imp.image_files.borrow().iter()
            .position(|p| p == path).unwrap_or(0);
    }

    fn scan_directory(&self, dir: &Path) {
        let imp = self.imp();
        let mut files = Vec::new();

        if let Ok(entries) = std::fs::read_dir(dir) {
            for entry in entries.flatten() {
                let path = entry.path();
                if path.is_file() && Self::is_image_file(&path) {
                    files.push(path);
                }
            }
        }
        files.sort();
        *imp.image_files.borrow_mut() = files;
    }

    fn zoom(&self, factor: f64) {
        let imp = self.imp();
        let mut zoom = *imp.zoom_level.borrow();
        zoom = (zoom * factor).clamp(0.1, 10.0);
        *imp.zoom_level.borrow_mut() = zoom;

        // Note: GTK4 Picture doesn't support direct zoom, would need Cairo overlay
        if let Some(label) = imp.zoom_label.borrow().as_ref() {
            label.set_text(&format!("{}%", (zoom * 100.0) as u32));
        }
    }

    fn fit_to_window(&self) {
        let imp = self.imp();
        *imp.zoom_level.borrow_mut() = 1.0;
        if let Some(picture) = imp.picture.borrow().as_ref() {
            picture.set_keep_aspect_ratio(true);
        }
        if let Some(label) = imp.zoom_label.borrow().as_ref() {
            label.set_text("Fit");
        }
    }

    fn rotate(&self, degrees: i32) {
        let imp = self.imp();
        let mut rot = *imp.rotation.borrow();
        rot = (rot + degrees) % 360;
        *imp.rotation.borrow_mut() = rot;
        // Would need to reload with rotation transform
    }

    fn prev_image(&self) {
        let imp = self.imp();
        let mut idx = *imp.current_index.borrow();
        let files = imp.image_files.borrow();
        if idx > 0 {
            idx -= 1;
            *imp.current_index.borrow_mut() = idx;
            self.load_image(&files[idx]);
        }
    }

    fn next_image(&self) {
        let imp = self.imp();
        let mut idx = *imp.current_index.borrow();
        let files = imp.image_files.borrow();
        if idx + 1 < files.len() {
            idx += 1;
            *imp.current_index.borrow_mut() = idx;
            self.load_image(&files[idx]);
        }
    }

    fn is_image_file(path: &Path) -> bool {
        matches!(
            path.extension().and_then(|s| s.to_str()).unwrap_or("").to_lowercase().as_str(),
            "png" | "jpg" | "jpeg" | "webp" | "bmp" | "tiff" | "tif" | "gif" | "svg"
        )
    }
}

fn build_ui(application: &Application) -> OmnisImageWindow {
    let window = OmnisImageWindow::new(application);
    window.set_title(Some("OMNIS Image"));
    window.set_default_size(800, 600);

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
        .application_id("org.omnis.image")
        .build();

    application.connect_activate(|app| {
        let window = build_ui(app);
        window.present();
    });
    application.run();
}