//! OMNIS Monitor - System Monitor Dashboard

use std::cell::RefCell;
use std::time::Duration;

use adw::prelude::*;
use gio::prelude::*;
use glib::clone;
use gtk4::prelude::*;
use gtk4::subclass::prelude::ObjectSubclassIsExt;
use gtk4::{
    Application, ApplicationWindow, Box as GtkBox, Label,
    Orientation, ProgressBar, ScrolledWindow, Separator,
};
use sysinfo::{System, Disks, Networks, Components};

mod imp {
    use super::*;
    use gtk4::subclass::prelude::*;
    use adw::subclass::prelude::*;
    use glib::subclass::types::ObjectSubclassType;
    use std::cell::RefCell;

    #[derive(Default)]
    pub struct OmnisMonitorWindow {
        pub cpu_usage: RefCell<Option<ProgressBar>>,
        pub cpu_label: RefCell<Option<Label>>,
        pub ram_usage: RefCell<Option<ProgressBar>>,
        pub ram_label: RefCell<Option<Label>>,
        pub swap_usage: RefCell<Option<ProgressBar>>,
        pub swap_label: RefCell<Option<Label>>,
        pub disk_usage: RefCell<Option<ProgressBar>>,
        pub disk_label: RefCell<Option<Label>>,
        pub net_up: RefCell<Option<Label>>,
        pub net_down: RefCell<Option<Label>>,
        pub temp_label: RefCell<Option<Label>>,
        pub system: RefCell<System>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for OmnisMonitorWindow {
        const NAME: &'static str = "OmnisMonitorWindow";
        type Type = super::OmnisMonitorWindow;
        type ParentType = adw::ApplicationWindow;
    }

    impl ObjectImpl for OmnisMonitorWindow {
        fn constructed(&self) {
            self.parent_constructed();
            self.obj().setup_ui();
        }
    }

    impl WidgetImpl for OmnisMonitorWindow {}
    impl WindowImpl for OmnisMonitorWindow {}
    impl ApplicationWindowImpl for OmnisMonitorWindow {}
    impl AdwApplicationWindowImpl for OmnisMonitorWindow {}
}

glib::wrapper! {
    pub struct OmnisMonitorWindow(ObjectSubclass<imp::OmnisMonitorWindow>)
        @extends adw::ApplicationWindow, gtk4::ApplicationWindow, gtk4::Window, gtk4::Widget,
        @implements gio::ActionGroup, gio::ActionMap, gtk4::Accessible, gtk4::Buildable,
                    gtk4::ConstraintTarget, gtk4::Native, gtk4::Root, gtk4::ShortcutManager;
}

impl OmnisMonitorWindow {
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

        let title = Label::new(Some("OMNIS Monitor"));
        title.add_css_class("title-label");
        header.set_title_widget(Some(&title));

        main_box.append(&header);

        // Content
        let content = GtkBox::new(Orientation::Vertical, 16);
        content.set_margin_top(16);
        content.set_margin_bottom(16);
        content.set_margin_start(16);
        content.set_margin_end(16);
        content.set_spacing(16);
        content.set_vexpand(true);

        // CPU
        let (cpu_bar, cpu_lbl) = Self::make_meter_row("CPU", "🖥", &imp.cpu_usage, &imp.cpu_label);
        content.append(&cpu_bar);

        // RAM
        let (ram_bar, ram_lbl) = Self::make_meter_row("RAM", "🧠", &imp.ram_usage, &imp.ram_label);
        content.append(&ram_bar);

        // Swap/ZRAM
        let (swap_bar, swap_lbl) = Self::make_meter_row("ZRAM", "💾", &imp.swap_usage, &imp.swap_label);
        content.append(&swap_bar);

        // Disk
        let (disk_bar, disk_lbl) = Self::make_meter_row("Disk", "💿", &imp.disk_usage, &imp.disk_label);
        content.append(&disk_bar);

        // Network
        let net_box = GtkBox::new(Orientation::Horizontal, 16);
        net_box.add_css_class("meter-row");
        net_box.set_margin_top(8);
        net_box.set_margin_bottom(8);

        let net_up = Label::new(Some("↑ 0 B/s"));
        net_up.add_css_class("net-label");
        net_up.add_css_class("net-up");
        imp.net_up.replace(Some(net_up.clone()));
        net_box.append(&net_up);

        let net_down = Label::new(Some("↓ 0 B/s"));
        net_down.add_css_class("net-label");
        net_down.add_css_class("net-down");
        imp.net_down.replace(Some(net_down.clone()));
        net_box.append(&net_down);

        content.append(&net_box);

        // Temperature
        let temp_box = GtkBox::new(Orientation::Horizontal, 16);
        temp_box.add_css_class("meter-row");
        temp_box.set_margin_top(8);
        temp_box.set_margin_bottom(8);

        let temp_icon = Label::new(Some("🌡"));
        temp_icon.add_css_class("meter-icon");
        temp_box.append(&temp_icon);

        let temp_label = Label::new(Some("CPU: --°C"));
        temp_label.add_css_class("meter-label");
        temp_label.set_xalign(0.0);
        temp_label.set_hexpand(true);
        imp.temp_label.replace(Some(temp_label.clone()));
        temp_box.append(&temp_label);

        content.append(&temp_box);

        main_box.append(&content);

        // Update timer
        glib::timeout_add_local(Duration::from_millis(1000), clone!(@weak self as window => @default-return glib::ControlFlow::Break, move || {
            window.update_stats();
            glib::ControlFlow::Continue
        }));
    }

    fn make_meter_row(
        label: &str, icon: &str,
        bar_cell: &RefCell<Option<ProgressBar>>,
        label_cell: &RefCell<Option<Label>>,
    ) -> (GtkBox, Label) {
        let row = GtkBox::new(Orientation::Horizontal, 12);
        row.add_css_class("meter-row");
        row.set_margin_top(8);
        row.set_margin_bottom(8);

        let icon_lbl = Label::new(Some(icon));
        icon_lbl.add_css_class("meter-icon");
        row.append(&icon_lbl);

        let name_lbl = Label::new(Some(label));
        name_lbl.add_css_class("meter-name");
        name_lbl.set_size_request(60, -1);
        row.append(&name_lbl);

        let bar = ProgressBar::new();
        bar.set_show_text(false);
        bar.set_hexpand(true);
        bar.add_css_class("meter-bar");
        *bar_cell.borrow_mut() = Some(bar.clone());
        row.append(&bar);

        let value_lbl = Label::new(Some("0%"));
        value_lbl.add_css_class("meter-value");
        value_lbl.set_size_request(60, -1);
        value_lbl.set_xalign(1.0);
        *label_cell.borrow_mut() = Some(value_lbl.clone());
        row.append(&value_lbl);

        (row, value_lbl)
    }

    fn update_stats(&self) {
        let imp = self.imp();
        let mut sys = imp.system.borrow_mut();
        sys.refresh_all();

        // CPU
        let cpu_usage = sys.global_cpu_info().cpu_usage();
        if let Some(bar) = imp.cpu_usage.borrow().as_ref() {
            bar.set_fraction(cpu_usage as f64 / 100.0);
        }
        if let Some(lbl) = imp.cpu_label.borrow().as_ref() {
            lbl.set_text(&format!("{:.0}%", cpu_usage));
        }

        // RAM
        let total_ram = sys.total_memory();
        let used_ram = sys.used_memory();
        let ram_pct = (used_ram as f64 / total_ram as f64) * 100.0;
        if let Some(bar) = imp.ram_usage.borrow().as_ref() {
            bar.set_fraction(ram_pct / 100.0);
        }
        if let Some(lbl) = imp.ram_label.borrow().as_ref() {
            lbl.set_text(&format!("{:.0}%", ram_pct));
        }

        // Swap
        let total_swap = sys.total_swap();
        let used_swap = sys.used_swap();
        let swap_pct = if total_swap > 0 {
            (used_swap as f64 / total_swap as f64) * 100.0
        } else { 0.0 };
        if let Some(bar) = imp.swap_usage.borrow().as_ref() {
            bar.set_fraction(swap_pct / 100.0);
        }
        if let Some(lbl) = imp.swap_label.borrow().as_ref() {
            lbl.set_text(&format!("{:.0}%", swap_pct));
        }

        // Disk (root)
        let disks = Disks::new_with_refreshed_list();
        if let Some(disk) = disks.iter().find(|d| d.mount_point() == std::path::Path::new("/")) {
            let total = disk.total_space();
            let available = disk.available_space();
            let used = total - available;
            let disk_pct = (used as f64 / total as f64) * 100.0;
            if let Some(bar) = imp.disk_usage.borrow().as_ref() {
                bar.set_fraction(disk_pct / 100.0);
            }
            if let Some(lbl) = imp.disk_label.borrow().as_ref() {
                lbl.set_text(&format!("{:.0}%", disk_pct));
            }
        }

        // Network
        let networks = Networks::new_with_refreshed_list();
        let networks = networks.iter();
        let mut total_up: u64 = 0;
        let mut total_down: u64 = 0;
        for (_name, data) in networks {
            total_up += data.transmitted();
            total_down += data.received();
        }
        if let Some(lbl) = imp.net_up.borrow().as_ref() {
            lbl.set_text(&format!("↑ {}", format_bytes(total_up)));
        }
        if let Some(lbl) = imp.net_down.borrow().as_ref() {
            lbl.set_text(&format!("↓ {}", format_bytes(total_down)));
        }

        // Temperature
        let components = Components::new_with_refreshed_list();
        let components = components.iter();
        let mut max_temp = 0.0;
        for comp in components {
            if comp.temperature() > max_temp {
                max_temp = comp.temperature();
            }
        }
        if let Some(lbl) = imp.temp_label.borrow().as_ref() {
            if max_temp > 0.0 {
                lbl.set_text(&format!("CPU: {:.0}°C", max_temp));
            } else {
                lbl.set_text("CPU: N/A");
            }
        }
    }
}

fn format_bytes(bytes: u64) -> String {
    const UNITS: &[&str] = &["B/s", "KB/s", "MB/s", "GB/s"];
    let mut value = bytes as f64;
    let mut unit = 0;
    while value >= 1024.0 && unit < UNITS.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }
    format!("{:.1} {}", value, UNITS[unit])
}

fn build_ui(application: &Application) -> OmnisMonitorWindow {
    let window = OmnisMonitorWindow::new(application);
    window.set_title(Some("OMNIS Monitor"));
    window.set_default_size(400, 450);
    window.set_resizable(false);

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
        .application_id("org.omnis.monitor")
        .build();

    application.connect_activate(|app| {
        adw::init().expect("libadwaita");
        adw::StyleManager::default().set_color_scheme(adw::ColorScheme::ForceDark);
        let window = build_ui(app);
        window.present();
    });
    application.run();
}