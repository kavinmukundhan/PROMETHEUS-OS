//! OMNIS Dash - Dashboard / Launcher
//! App grid + live widgets (system stats, weather, calendar, notes)

use std::cell::RefCell;
use std::time::Duration;

use adw::prelude::*;
use gio::prelude::*;
use glib::clone;
use gtk4::prelude::*;
use gtk4::subclass::prelude::ObjectSubclassIsExt;
use gtk4::{
    Application, ApplicationWindow, Box as GtkBox, Button, Entry,
    FlowBox, FlowBoxChild, Label, Orientation, ScrolledWindow,
    Separator,
};
use sysinfo::System;

mod imp {
    use super::*;
    use gtk4::subclass::prelude::*;
    use adw::subclass::prelude::*;
    use glib::subclass::types::ObjectSubclassType;
    use std::cell::RefCell;

    #[derive(Default)]
    pub struct OmnisDashWindow {
        pub search_entry: RefCell<Option<Entry>>,
        pub app_grid: RefCell<Option<FlowBox>>,
        pub cpu_label: RefCell<Option<Label>>,
        pub ram_label: RefCell<Option<Label>>,
        pub time_label: RefCell<Option<Label>>,
        pub system: RefCell<System>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for OmnisDashWindow {
        const NAME: &'static str = "OmnisDashWindow";
        type Type = super::OmnisDashWindow;
        type ParentType = adw::ApplicationWindow;
    }

    impl ObjectImpl for OmnisDashWindow {
        fn constructed(&self) {
            self.parent_constructed();
            self.obj().setup_ui();
        }
    }

    impl WidgetImpl for OmnisDashWindow {}
    impl WindowImpl for OmnisDashWindow {}
    impl ApplicationWindowImpl for OmnisDashWindow {}
    impl AdwApplicationWindowImpl for OmnisDashWindow {}
}

glib::wrapper! {
    pub struct OmnisDashWindow(ObjectSubclass<imp::OmnisDashWindow>)
        @extends adw::ApplicationWindow, gtk4::ApplicationWindow, gtk4::Window, gtk4::Widget,
        @implements gio::ActionGroup, gio::ActionMap, gtk4::Accessible, gtk4::Buildable,
                    gtk4::ConstraintTarget, gtk4::Native, gtk4::Root, gtk4::ShortcutManager;
}

impl OmnisDashWindow {
    pub fn new(app: &Application) -> Self {
        glib::Object::builder().property("application", app).build()
    }

    fn setup_ui(&self) {
        let imp = self.imp();
        *imp.system.borrow_mut() = System::new_all();

        let main_box = GtkBox::new(Orientation::Vertical, 0);
        main_box.add_css_class("main-container");
        self.set_content(Some(&main_box));

        // Header
        let header = gtk4::HeaderBar::new();
        header.set_show_title_buttons(true);
        header.add_css_class("headerbar");

        let title = Label::new(Some("OMNIS"));
        title.add_css_class("dash-title");
        header.set_title_widget(Some(&title));

        let search_entry = Entry::new();
        search_entry.set_placeholder_text(Some("Search apps, files, settings..."));
        search_entry.add_css_class("dash-search");
        search_entry.set_hexpand(true);
        search_entry.connect_changed(clone!(@weak self as window => move |entry| {
            window.filter_apps(entry.text().to_string());
        }));
        search_entry.connect_activate(clone!(@weak self as window => move |entry| {
            window.launch_first_match(entry.text().to_string());
        }));
        imp.search_entry.replace(Some(search_entry.clone()));
        header.pack_start(&search_entry);

        main_box.append(&header);

        // Content
        let content = GtkBox::new(Orientation::Vertical, 16);
        content.set_margin_top(16);
        content.set_margin_bottom(16);
        content.set_margin_start(16);
        content.set_margin_end(16);
        content.set_spacing(24);
        content.set_vexpand(true);

        // Stats bar
        let stats_box = GtkBox::new(Orientation::Horizontal, 24);
        stats_box.add_css_class("stats-bar");

        let cpu_box = Self::make_stat_widget("CPU", "0%", &imp.cpu_label);
        let ram_box = Self::make_stat_widget("RAM", "0%", &imp.ram_label);
        let time_box = Self::make_stat_widget("TIME", "00:00", &imp.time_label);

        stats_box.append(&cpu_box);
        stats_box.append(&ram_box);
        stats_box.append(&time_box);
        content.append(&stats_box);

        // Separator
        let sep = Separator::new(Orientation::Horizontal);
        sep.add_css_class("dash-sep");
        content.append(&sep);

        // App Grid
        let apps_label = Label::new(Some("Applications"));
        apps_label.add_css_class("section-title");
        apps_label.set_xalign(0.0);
        content.append(&apps_label);

        let app_grid = FlowBox::new();
        app_grid.set_max_children_per_line(6);
        app_grid.set_min_children_per_line(4);
        app_grid.set_selection_mode(gtk4::SelectionMode::None);
        app_grid.add_css_class("app-grid");
        imp.app_grid.replace(Some(app_grid.clone()));

        let grid_scroll = ScrolledWindow::new();
        grid_scroll.set_child(Some(&app_grid));
        grid_scroll.set_vexpand(true);
        grid_scroll.set_policy(gtk4::PolicyType::Never, gtk4::PolicyType::Automatic);
        content.append(&grid_scroll);

        main_box.append(&content);

        // Populate apps
        self.populate_apps();

        // Update timer
        glib::timeout_add_local(Duration::from_millis(1000), clone!(@weak self as window => @default-return glib::ControlFlow::Break, move || {
            window.update_stats();
            glib::ControlFlow::Continue
        }));
    }

    fn make_stat_widget(label: &str, initial: &str, label_cell: &RefCell<Option<Label>>) -> GtkBox {
        let box_ = GtkBox::new(Orientation::Vertical, 4);
        box_.add_css_class("stat-widget");

        let name = Label::new(Some(label));
        name.add_css_class("stat-name");
        box_.append(&name);

        let value = Label::new(Some(initial));
        value.add_css_class("stat-value");
        *label_cell.borrow_mut() = Some(value.clone());
        box_.append(&value);

        box_
    }

    fn populate_apps(&self) {
        let imp = self.imp();
        if let Some(grid) = imp.app_grid.borrow().as_ref() {
            let apps = vec![
                ("Terminal", "utilities-terminal", "alacritty"),
                ("File Manager", "system-file-manager", "pcmanfm-qt"),
                ("Web Browser", "web-browser", "firefox-esr"),
                ("Text Editor", "text-editor", "featherpad"),
                ("Audio Player", "audio-x-generic", "omnis-audio"),
                ("Image Viewer", "image-x-generic", "omnis-image"),
                ("Documents", "applications-office", "omnis-docs"),
                ("Calculator", "accessories-calculator", "omnis-calc"),
                ("Notes", "accessories-text-editor", "omnis-notes"),
                ("System Monitor", "utilities-system-monitor", "omnis-monitor"),
                ("Quick Settings", "preferences-system", "omnis-control"),
                ("Device Link", "network-workgroup", "omnis-link"),
                ("Optimize", "system-run", "omnis-optimize"),
                ("Settings", "preferences-system", "lxqt-config"),
                ("Synaptic", "package-manager", "synaptic"),
                ("Screenshot", "applications-graphics", "flameshot"),
            ];

            for (name, icon, cmd) in apps {
                if glib::find_program_in_path(cmd).is_none() {
                    continue;
                }
                let child = FlowBoxChild::new();
                let btn = Button::new();
                btn.add_css_class("app-button");

                let box_ = GtkBox::new(Orientation::Vertical, 8);
                box_.set_margin_top(12);
                box_.set_margin_bottom(12);
                box_.set_margin_start(8);
                box_.set_margin_end(8);

                let icon_img = gtk4::Image::from_icon_name(icon);
                icon_img.set_pixel_size(48);
                icon_img.add_css_class("app-icon");
                box_.append(&icon_img);

                let label = Label::new(Some(name));
                label.add_css_class("app-label");
                box_.append(&label);

                btn.set_child(Some(&box_));
                btn.connect_clicked(clone!(@strong cmd => move |_| {
                    let _ = std::process::Command::new(cmd).spawn();
                }));

                child.set_child(Some(&btn));
                grid.append(&child);
            }
        }
    }

    fn filter_apps(&self, query: String) {
        let imp = self.imp();
        if let Some(grid) = imp.app_grid.borrow().as_ref() {
            let q = query.to_lowercase();
            let mut next = grid.first_child();
            while let Some(widget) = next {
                next = widget.next_sibling();
                if let Some(child) = widget.downcast_ref::<gtk4::FlowBoxChild>() {
                    if let Some(btn) = child.child() {
                        if let Some(box_) = btn.downcast_ref::<GtkBox>().and_then(|b| b.last_child()) {
                            if let Some(label) = box_.downcast_ref::<Label>() {
                                let name = label.text().to_lowercase();
                                child.set_visible(q.is_empty() || name.contains(&q));
                            }
                        }
                    }
                }
            }
        }
    }

    fn launch_first_match(&self, query: String) {
        let imp = self.imp();
        if let Some(grid) = imp.app_grid.borrow().as_ref() {
            let q = query.to_lowercase();
            let mut next = grid.first_child();
            while let Some(widget) = next {
                next = widget.next_sibling();
                if let Some(child) = widget.downcast_ref::<gtk4::FlowBoxChild>() {
                    if child.is_visible() {
                        if let Some(btn) = child.child() {
                            btn.activate();
                            break;
                        }
                    }
                }
            }
        }
    }

    fn update_stats(&self) {
        let imp = self.imp();
        let mut sys = imp.system.borrow_mut();
        sys.refresh_cpu_usage();
        sys.refresh_memory();

        let cpu = sys.global_cpu_info().cpu_usage();
        if let Some(lbl) = imp.cpu_label.borrow().as_ref() {
            lbl.set_text(&format!("{:.0}%", cpu));
        }

        let ram_pct = (sys.used_memory() as f64 / sys.total_memory() as f64) * 100.0;
        if let Some(lbl) = imp.ram_label.borrow().as_ref() {
            lbl.set_text(&format!("{:.0}%", ram_pct));
        }

        let time = chrono::Local::now().format("%H:%M").to_string();
        if let Some(lbl) = imp.time_label.borrow().as_ref() {
            lbl.set_text(&time);
        }
    }
}

fn build_ui(application: &Application) -> OmnisDashWindow {
    let window = OmnisDashWindow::new(application);
    window.set_title(Some("OMNIS Dash"));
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
        .application_id("org.omnis.dash")
        .build();

    application.connect_activate(|app| {
        adw::init().expect("libadwaita");
        adw::StyleManager::default().set_color_scheme(adw::ColorScheme::ForceDark);
        let window = build_ui(app);
        window.present();
    });
    application.run();
}