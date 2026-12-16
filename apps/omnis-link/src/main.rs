//! OMNIS Link - Device Link Manager
//! Manages: Syncthing, KDE Connect, Barrier, SSH

use std::cell::RefCell;
use std::process::Command;

use adw::prelude::*;
use gio::prelude::*;
use glib::clone;
use gtk4::prelude::*;
use gtk4::{
    Application, ApplicationWindow, Box as GtkBox, Button, Label,
    ListBox, ListBoxRow, Orientation, ScrolledWindow, Stack,
    Switch, StackSwitcher,
};

#[derive(Debug, Clone, Copy, PartialEq)]
enum Service {
    Syncthing,
    KdeConnect,
    Barrier,
    Ssh,
}

mod imp {
    use super::*;
    use glib::subclass::types::ObjectSubclassType;
    use std::cell::RefCell;

    #[derive(Default)]
    pub struct OmnisLinkWindow {
        pub stack: RefCell<Option<Stack>>,
        pub syncthing_switch: RefCell<Option<Switch>>,
        pub kdeconnect_switch: RefCell<Option<Switch>>,
        pub barrier_switch: RefCell<Option<Switch>>,
        pub ssh_switch: RefCell<Option<Switch>>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for OmnisLinkWindow {
        const NAME: &'static str = "OmnisLinkWindow";
        type Type = super::OmnisLinkWindow;
        type ParentType = adw::ApplicationWindow;
    }

    impl ObjectImpl for OmnisLinkWindow {
        fn constructed(&self) {
            self.parent_constructed();
            self.obj().setup_ui();
        }
    }

    impl WidgetImpl for OmnisLinkWindow {}
    impl WindowImpl for OmnisLinkWindow {}
    impl ApplicationWindowImpl for OmnisLinkWindow {}
    impl AdwApplicationWindowImpl for OmnisLinkWindow {}
}

glib::wrapper! {
    pub struct OmnisLinkWindow(ObjectSubclass<imp::OmnisLinkWindow>)
        @extends adw::ApplicationWindow, gtk4::ApplicationWindow, gtk4::Window, gtk4::Widget,
        @implements gio::ActionGroup, gio::ActionMap, gtk4::Accessible, gtk4::Buildable,
                    gtk4::ConstraintTarget, gtk4::Native, gtk4::Root, gtk4::ShortcutManager;
}

impl OmnisLinkWindow {
    fn setup_ui(&self) {
        let imp = self.imp();

        let main_box = GtkBox::new(Orientation::Vertical, 0);
        main_box.add_css_class("main-container");
        self.set_content(Some(&main_box));

        // Header
        let header = gtk4::HeaderBar::new();
        header.set_show_title_buttons(true);
        header.add_css_class("headerbar");

        let title = Label::new(Some("OMNIS Link"));
        title.add_css_class("title-label");
        header.set_title_widget(Some(&title));

        let refresh_btn = Button::from_icon_name("view-refresh-symbolic");
        refresh_btn.set_tooltip_text(Some("Refresh Status"));
        refresh_btn.add_css_class("flat");
        refresh_btn.connect_clicked(clone!(@weak self as window => move |_| {
            window.refresh_all();
        }));
        header.pack_end(&refresh_btn);

        main_box.append(&header);

        // Stack
        let stack = Stack::new();
        stack.set_vexpand(true);
        stack.set_hexpand(true);
        imp.stack.replace(Some(stack.clone()));

        // Services page
        let services_box = GtkBox::new(Orientation::Vertical, 0);
        services_box.set_margin_top(16);
        services_box.set_margin_bottom(16);
        services_box.set_margin_start(16);
        services_box.set_margin_end(16);
        services_box.set_spacing(16);

        // Syncthing
        services_box.append(&Self::make_service_row("Syncthing", "File Sync",
            "Bidirectional folder sync across devices",
            "syncthing", imp.syncthing_switch.clone(),
            clone!(@weak self as window => move |active| window.toggle_service(Service::Syncthing, active))));

        // KDE Connect
        services_box.append(&Self::make_service_row("KDE Connect", "Device Integration",
            "Clipboard, notifications, file transfer, remote input",
            "kdeconnectd", imp.kdeconnect_switch.clone(),
            clone!(@weak self as window => move |active| window.toggle_service(Service::KdeConnect, active))));

        // Barrier
        services_box.append(&Self::make_service_row("Barrier", "Keyboard/Mouse Share",
            "Control multiple machines with one keyboard/mouse",
            "barrier", imp.barrier_switch.clone(),
            clone!(@weak self as window => move |active| window.toggle_service(Service::Barrier, active))));

        // SSH
        services_box.append(&Self::make_service_row("SSH Server", "Remote Access",
            "SSH into this machine from other devices",
            "ssh", imp.ssh_switch.clone(),
            clone!(@weak self as window => move |active| window.toggle_service(Service::Ssh, active))));

        let services_scroll = ScrolledWindow::new();
        services_scroll.set_child(Some(&services_box));
        services_scroll.set_vexpand(true);
        stack.add_titled(&services_scroll, Some("services"), "Services");

        // Config page
        let config_box = GtkBox::new(Orientation::Vertical, 16);
        config_box.set_margin_top(16);
        config_box.set_margin_bottom(16);
        config_box.set_margin_start(16);
        config_box.set_margin_end(16);

        let syncthing_config = Self::make_config_section("Syncthing Folders", vec![
            ("Sync Folder", "~/Sync", "Folder to synchronize"),
            ("Device ID", "Click to copy", "Your Syncthing device ID"),
        ]);
        config_box.append(&syncthing_config);

        let kdeconnect_config = Self::make_config_section("KDE Connect", vec![
            ("Device Name", "OMNIS-Device", "Visible name on other devices"),
            ("Pairing", "Run 'kdeconnect-cli --pair'", "Pair with phone/other PC"),
        ]);
        config_box.append(&kdeconnect_config);

        let barrier_config = Self::make_config_section("Barrier", vec![
            ("Mode", "Client / Server", "This machine's role"),
            ("Server IP", "192.168.1.x", "Barrier server address"),
            ("Screen Name", "omnis-left", "Unique screen name"),
        ]);
        config_box.append(&barrier_config);

        let config_scroll = ScrolledWindow::new();
        config_scroll.set_child(Some(&config_box));
        config_scroll.set_vexpand(true);
        stack.add_titled(&config_scroll, Some("config"), "Config");

        // Stack switcher in header
        let switcher = StackSwitcher::new();
        switcher.set_stack(Some(&stack));
        header.set_title_widget(Some(&switcher));
        switcher.add_css_class("mode-switcher");

        self.refresh_all();
    }

    fn make_service_row(
        name: &str,
        subtitle: &str,
        desc: &str,
        service_name: &str,
        switch_cell: RefCell<Option<Switch>>,
        callback: impl Fn(bool) + 'static,
    ) -> GtkBox {
        let row = GtkBox::new(Orientation::Horizontal, 16);
        row.add_css_class("service-row");
        row.set_margin_top(8);
        row.set_margin_bottom(8);

        let info_box = GtkBox::new(Orientation::Vertical, 4);
        info_box.set_hexpand(true);

        let name_label = Label::new(Some(name));
        name_label.add_css_class("service-name");
        name_label.set_xalign(0.0);
        info_box.append(&name_label);

        let subtitle_label = Label::new(Some(subtitle));
        subtitle_label.add_css_class("service-subtitle");
        subtitle_label.set_xalign(0.0);
        info_box.append(&subtitle_label);

        let desc_label = Label::new(Some(desc));
        desc_label.add_css_class("service-desc");
        desc_label.set_xalign(0.0);
        info_box.append(&desc_label);

        let switch = Switch::new();
        switch.set_valign(gtk4::Align::Center);
        switch.connect_state_notify(clone!(@strong callback => move |s| {
            callback(s.is_active());
        }));
        *switch_cell.borrow_mut() = Some(switch);

        row.append(&info_box);
        row.append(&switch);
        row
    }

    fn make_config_section(title: &str, items: Vec<(&str, &str, &str)>) -> GtkBox {
        let section = GtkBox::new(Orientation::Vertical, 8);
        section.add_css_class("config-section");

        let title_label = Label::new(Some(title));
        title_label.add_css_class("config-title");
        title_label.set_xalign(0.0);
        section.append(&title_label);

        for (label, value, desc) in items {
            let row = GtkBox::new(Orientation::Horizontal, 12);
            row.add_css_class("config-row");

            let label_widget = Label::new(Some(label));
            label_widget.add_css_class("config-label");
            label_widget.set_xalign(0.0);
            label_widget.set_size_request(150, -1);
            row.append(&label_widget);

            let value_widget = Label::new(Some(value));
            value_widget.add_css_class("config-value");
            value_widget.set_xalign(0.0);
            value_widget.set_hexpand(true);
            row.append(&value_widget);

            let desc_widget = Label::new(Some(desc));
            desc_widget.add_css_class("config-desc");
            desc_widget.set_xalign(0.0);
            row.append(&desc_widget);

            section.append(&row);
        }
        section
    }

    fn toggle_service(&self, service: Service, active: bool) {
        let action = if active { "start" } else { "stop" };
        let service_name = match service {
            Service::Syncthing => "syncthing",
            Service::KdeConnect => "kdeconnectd",
            Service::Barrier => "barrier",
            Service::Ssh => "ssh",
        };
        let _ = Command::new("systemctl").args(["--user", action, service_name]).status();
    }

    fn refresh_all(&self) {
        let imp = self.imp();
        let services = [
            (Service::Syncthing, "syncthing", imp.syncthing_switch.clone()),
            (Service::KdeConnect, "kdeconnectd", imp.kdeconnect_switch.clone()),
            (Service::Barrier, "barrier", imp.barrier_switch.clone()),
            (Service::Ssh, "ssh", imp.ssh_switch.clone()),
        ];

        for (_, name, switch_cell) in services {
            if let Some(switch) = switch_cell.borrow().as_ref() {
                let active = Command::new("systemctl").args(["--user", "is-active", name])
                    .output().map(|o| o.status.success()).unwrap_or(false);
                switch.set_active(active);
            }
        }
    }
}

fn build_ui(application: &Application) -> OmnisLinkWindow {
    let window = OmnisLinkWindow::new(application);
    window.set_title(Some("OMNIS Link"));
    window.set_default_size(700, 550);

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
        .application_id("org.omnis.link")
        .build();

    application.connect_activate(|app| {
        let window = build_ui(app);
        window.present();
    });
    application.run();
}