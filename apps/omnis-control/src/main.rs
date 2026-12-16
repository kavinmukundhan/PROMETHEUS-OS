//! OMNIS Control - Quick Settings Panel
//! WiFi, Bluetooth, Audio, Brightness, Power, Notifications

use std::cell::RefCell;
use std::process::Command;

use adw::prelude::*;
use gio::prelude::*;
use glib::clone;
use gtk4::prelude::*;
use gtk4::{
    Application, ApplicationWindow, Box as GtkBox, Button, Label,
    Orientation, Scale, ScrolledWindow, Separator, Switch,
};

mod imp {
    use super::*;
    use glib::subclass::types::ObjectSubclassType;
    use std::cell::RefCell;

    #[derive(Default)]
    pub struct OmnisControlWindow {
        pub wifi_switch: RefCell<Option<Switch>>,
        pub bluetooth_switch: RefCell<Option<Switch>>,
        pub volume_scale: RefCell<Option<Scale>>,
        pub brightness_scale: RefCell<Option<Scale>>,
        pub notifications_switch: RefCell<Option<Switch>>,
        pub power_profile: RefCell<Option<gtk4::DropDown>>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for OmnisControlWindow {
        const NAME: &'static str = "OmnisControlWindow";
        type Type = super::OmnisControlWindow;
        type ParentType = adw::ApplicationWindow;
    }

    impl ObjectImpl for OmnisControlWindow {
        fn constructed(&self) {
            self.parent_constructed();
            self.obj().setup_ui();
        }
    }

    impl WidgetImpl for OmnisControlWindow {}
    impl WindowImpl for OmnisControlWindow {}
    impl ApplicationWindowImpl for OmnisControlWindow {}
    impl AdwApplicationWindowImpl for OmnisControlWindow {}
}

glib::wrapper! {
    pub struct OmnisControlWindow(ObjectSubclass<imp::OmnisControlWindow>)
        @extends adw::ApplicationWindow, gtk4::ApplicationWindow, gtk4::Window, gtk4::Widget,
        @implements gio::ActionGroup, gio::ActionMap, gtk4::Accessible, gtk4::Buildable,
                    gtk4::ConstraintTarget, gtk4::Native, gtk4::Root, gtk4::ShortcutManager;
}

impl OmnisControlWindow {
    fn setup_ui(&self) {
        let imp = self.imp();

        let main_box = GtkBox::new(Orientation::Vertical, 0);
        main_box.add_css_class("main-container");
        self.set_content(Some(&main_box));

        // Header
        let header = gtk4::HeaderBar::new();
        header.set_show_title_buttons(true);
        header.add_css_class("headerbar");

        let title = Label::new(Some("OMNIS Control"));
        title.add_css_class("title-label");
        header.set_title_widget(Some(&title));

        main_box.append(&header);

        // Content
        let content = GtkBox::new(Orientation::Vertical, 0);
        content.set_margin_top(16);
        content.set_margin_bottom(16);
        content.set_margin_start(16);
        content.set_margin_end(16);
        content.set_spacing(24);
        content.set_vexpand(true);

        // Network
        content.append(&Self::make_section("Network", vec![
            Self::make_toggle_row("WiFi", "wireless", "wifi", imp.wifi_switch.clone(),
                clone!(@weak self as w => move |a| w.toggle_service("wifi", a))),
            Self::make_toggle_row("Bluetooth", "bluetooth", "bluetooth", imp.bluetooth_switch.clone(),
                clone!(@weak self as w => move |a| w.toggle_service("bluetooth", a))),
        ]));

        // Audio
        content.append(&Self::make_section("Audio", vec![
            Self::make_scale_row("Volume", "audio-volume-high", 0.0, 1.0, 0.8, imp.volume_scale.clone(),
                clone!(@weak self as w => move |v| w.set_volume(v))),
        ]));

        // Display
        content.append(&Self::make_section("Display", vec![
            Self::make_scale_row("Brightness", "display-brightness", 0.0, 1.0, 0.7, imp.brightness_scale.clone(),
                clone!(@weak self as w => move |v| w.set_brightness(v))),
        ]));

        // Power
        content.append(&Self::make_section("Power", vec![
            Self::make_dropdown_row("Profile", vec!["Performance", "Balanced", "Power Saver"], 1,
                imp.power_profile.clone(),
                clone!(@weak self as w => move |i| w.set_power_profile(i))),
        ]));

        // Notifications
        content.append(&Self::make_section("Notifications", vec![
            Self::make_toggle_row("Do Not Disturb", "notifications", "notifications", imp.notifications_switch.clone(),
                clone!(@weak self as w => move |a| w.toggle_dnd(a))),
        ]));

        main_box.append(&content);

        self.refresh_all();
    }

    fn make_section(title: &str, rows: Vec<GtkBox>) -> GtkBox {
        let section = GtkBox::new(Orientation::Vertical, 12);
        section.add_css_class("control-section");

        let title_label = Label::new(Some(title));
        title_label.add_css_class("section-title");
        title_label.set_xalign(0.0);
        section.append(&title_label);

        for row in rows {
            section.append(&row);
        }
        section
    }

    fn make_toggle_row(
        label: &str, icon: &str, service: &str,
        switch_cell: RefCell<Option<Switch>>,
        callback: impl Fn(bool) + 'static,
    ) -> GtkBox {
        let row = GtkBox::new(Orientation::Horizontal, 12);
        row.add_css_class("control-row");

        let icon_btn = Button::from_icon_name(icon);
        icon_btn.add_css_class("control-icon");
        row.append(&icon_btn);

        let label_widget = Label::new(Some(label));
        label_widget.add_css_class("control-label");
        label_widget.set_xalign(0.0);
        label_widget.set_hexpand(true);
        row.append(&label_widget);

        let switch = Switch::new();
        switch.set_valign(gtk4::Align::Center);
        switch.connect_state_notify(clone!(@strong callback => move |s| {
            callback(s.is_active());
        }));
        *switch_cell.borrow_mut() = Some(switch);
        row.append(&switch);

        row
    }

    fn make_scale_row(
        label: &str, icon: &str, min: f64, max: f64, default: f64,
        scale_cell: RefCell<Option<Scale>>,
        callback: impl Fn(f64) + 'static,
    ) -> GtkBox {
        let row = GtkBox::new(Orientation::Horizontal, 12);
        row.add_css_class("control-row");

        let icon_btn = Button::from_icon_name(icon);
        icon_btn.add_css_class("control-icon");
        row.append(&icon_btn);

        let label_widget = Label::new(Some(label));
        label_widget.add_css_class("control-label");
        label_widget.set_xalign(0.0);
        row.append(&label_widget);

        let scale = Scale::new(Orientation::Horizontal, None);
        scale.set_range(min, max);
        scale.set_value(default);
        scale.set_draw_value(false);
        scale.set_hexpand(true);
        scale.set_size_request(200, -1);
        scale.connect_value_changed(clone!(@strong callback => move |s| {
            callback(s.value());
        }));
        *scale_cell.borrow_mut() = Some(scale);
        row.append(&scale);

        row
    }

    fn make_dropdown_row(
        label: &str, items: Vec<&str>, default: u32,
        dropdown_cell: RefCell<Option<gtk4::DropDown>>,
        callback: impl Fn(u32) + 'static,
    ) -> GtkBox {
        let row = GtkBox::new(Orientation::Horizontal, 12);
        row.add_css_class("control-row");

        let label_widget = Label::new(Some(label));
        label_widget.add_css_class("control-label");
        label_widget.set_xalign(0.0);
        row.append(&label_widget);

        let string_items: Vec<&str> = items;
        let model = gtk4::StringList::new(&string_items);
        let dropdown = gtk4::DropDown::new(Some(model), None);
        dropdown.set_selected(default);
        dropdown.connect_selected_item_notify(clone!(@strong callback => move |d| {
            callback(d.selected());
        }));
        *dropdown_cell.borrow_mut() = Some(dropdown);
        dropdown.set_hexpand(true);
        row.append(&dropdown);

        row
    }

    fn toggle_service(&self, service: &str, active: bool) {
        let action = if active { "start" } else { "stop" };
        let service_name = match service {
            "wifi" => "NetworkManager",
            "bluetooth" => "bluetooth",
            _ => return,
        };
        let _ = Command::new("systemctl").args([action, service_name]).status();
    }

    fn set_volume(&self, value: f64) {
        let _ = Command::new("pactl").args(["set-sink-volume", "@DEFAULT_SINK@", &format!("{}%", (value * 100.0) as u32)]).status();
    }

    fn set_brightness(&self, value: f64) {
        let _ = Command::new("brightnessctl").args(["set", &format!("{}%", (value * 100.0) as u32)]).status();
    }

    fn set_power_profile(&self, index: u32) {
        let profile = match index { 0 => "performance", 1 => "balanced", 2 => "power-saver", _ => "balanced" };
        let _ = Command::new("powerprofilesctl").args(["set", profile]).status();
    }

    fn toggle_dnd(&self, active: bool) {
        // Would integrate with dunst
    }

    fn refresh_all(&self) {
        let imp = self.imp();
        // Refresh switches
        if let Some(switch) = imp.wifi_switch.borrow().as_ref() {
            let active = Command::new("nmcli").args(["radio", "wifi"]).output()
                .map(|o| String::from_utf8_lossy(&o.stdout).trim() == "enabled").unwrap_or(false);
            switch.set_active(active);
        }
        if let Some(switch) = imp.bluetooth_switch.borrow().as_ref() {
            let active = Command::new("systemctl").args(["is-active", "bluetooth"]).output()
                .map(|o| o.status.success()).unwrap_or(false);
            switch.set_active(active);
        }
        // Volume, brightness would need pactl/brightnessctl queries
    }
}

fn build_ui(application: &Application) -> OmnisControlWindow {
    let window = OmnisControlWindow::new(application);
    window.set_title(Some("OMNIS Control"));
    window.set_default_size(400, 550);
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
        .application_id("org.omnis.control")
        .build();

    application.connect_activate(|app| {
        let window = build_ui(app);
        window.present();
    });
    application.run();
}