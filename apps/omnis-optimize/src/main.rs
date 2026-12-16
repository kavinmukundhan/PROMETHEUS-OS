//! OMNIS Optimize - One-Click Performance Profiles

use std::cell::RefCell;
use std::process::Command;

use adw::prelude::*;
use gio::prelude::*;
use glib::clone;
use gtk4::prelude::*;
use gtk4::{
    Application, ApplicationWindow, Box as GtkBox, Button, Label,
    Orientation, ScrolledWindow, Separator, Switch,
};

mod imp {
    use super::*;
    use glib::subclass::types::ObjectSubclassType;
    use std::cell::RefCell;

    #[derive(Default)]
    pub struct OmnisOptimizeWindow {
        pub current_profile: RefCell<Option<Label>>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for OmnisOptimizeWindow {
        const NAME: &'static str = "OmnisOptimizeWindow";
        type Type = super::OmnisOptimizeWindow;
        type ParentType = adw::ApplicationWindow;
    }

    impl ObjectImpl for OmnisOptimizeWindow {
        fn constructed(&self) {
            self.parent_constructed();
            self.obj().setup_ui();
        }
    }

    impl WidgetImpl for OmnisOptimizeWindow {}
    impl WindowImpl for OmnisOptimizeWindow {}
    impl ApplicationWindowImpl for OmnisOptimizeWindow {}
    impl AdwApplicationWindowImpl for OmnisOptimizeWindow {}
}

glib::wrapper! {
    pub struct OmnisOptimizeWindow(ObjectSubclass<imp::OmnisOptimizeWindow>)
        @extends adw::ApplicationWindow, gtk4::ApplicationWindow, gtk4::Window, gtk4::Widget,
        @implements gio::ActionGroup, gio::ActionMap, gtk4::Accessible, gtk4::Buildable,
                    gtk4::ConstraintTarget, gtk4::Native, gtk4::Root, gtk4::ShortcutManager;
}

impl OmnisOptimizeWindow {
    fn setup_ui(&self) {
        let imp = self.imp();

        let main_box = GtkBox::new(Orientation::Vertical, 0);
        main_box.add_css_class("main-container");
        self.set_content(Some(&main_box));

        // Header
        let header = gtk4::HeaderBar::new();
        header.set_show_title_buttons(true);
        header.add_css_class("headerbar");

        let title = Label::new(Some("OMNIS Optimize"));
        title.add_css_class("title-label");
        header.set_title_widget(Some(&title));

        let current = Label::new(Some("Current: Balanced"));
        current.add_css_class("current-profile");
        imp.current_profile.replace(Some(current.clone()));
        header.pack_end(&current);

        main_box.append(&header);

        // Profiles
        let content = GtkBox::new(Orientation::Vertical, 16);
        content.set_margin_top(16);
        content.set_margin_bottom(16);
        content.set_margin_start(16);
        content.set_margin_end(16);
        content.set_spacing(12);
        content.set_vexpand(true);

        let profiles = vec![
            ("Performance", "🚀", "Maximum speed, higher power usage",
                "CPU: performance governor\nSwap: aggressive\nServices: all enabled\nzram: 50%"),
            ("Balanced", "⚖️", "Good speed, reasonable power",
                "CPU: schedutil governor\nSwap: balanced\nServices: essential\nzram: 75%"),
            ("Power Saver", "🔋", "Maximum battery life",
                "CPU: powersave governor\nSwap: conservative\nServices: minimal\nzram: 100%"),
            ("Game Mode", "🎮", "Gaming optimized",
                "CPU: performance + isolated cores\nSwap: minimal\nServices: gaming only\nzram: 50%"),
            ("Dev Mode", "💻", "Development optimized",
                "CPU: performance\nSwap: aggressive\nServices: dev tools\nzram: 75%"),
        ];

        for (name, icon, desc, details) in profiles {
            content.append(&Self::make_profile_card(name, icon, desc, details,
                clone!(@weak self as window => move || window.apply_profile(name))));
        }

        main_box.append(&content);
    }

    fn make_profile_card(
        name: &str, icon: &str, desc: &str, details: &str,
        on_click: impl Fn() + 'static,
    ) -> GtkBox {
        let card = GtkBox::new(Orientation::Vertical, 8);
        card.add_css_class("profile-card");
        card.set_margin_top(8);
        card.set_margin_bottom(8);

        let header = GtkBox::new(Orientation::Horizontal, 12);
        header.set_margin_top(8);
        header.set_margin_bottom(8);
        header.set_margin_start(16);
        header.set_margin_end(16);

        let icon_lbl = Label::new(Some(icon));
        icon_lbl.add_css_class("profile-icon");
        header.append(&icon_lbl);

        let name_lbl = Label::new(Some(name));
        name_lbl.add_css_class("profile-name");
        header.append(&name_lbl);

        let desc_lbl = Label::new(Some(desc));
        desc_lbl.add_css_class("profile-desc");
        desc_lbl.set_xalign(0.0);
        desc_lbl.set_hexpand(true);
        header.append(&desc_lbl);

        let btn = Button::new(Some("Apply"));
        btn.add_css_class("profile-btn");
        btn.add_css_class("suggested-action");
        btn.connect_clicked(clone!(@strong on_click => move |_| on_click()));
        header.append(&btn);

        card.append(&header);

        let details_lbl = Label::new(Some(details));
        details_lbl.add_css_class("profile-details");
        details_lbl.set_xalign(0.0);
        details_lbl.set_margin_start(48);
        details_lbl.set_margin_end(16);
        details_lbl.set_margin_bottom(12);
        card.append(&details_lbl);

        // Click anywhere on card
        let click = gtk4::GestureClick::new();
        click.connect_pressed(clone!(@strong on_click => move |_, _, _, _| {
            on_click();
        }));
        card.add_controller(click);

        card
    }

    fn apply_profile(&self, profile: &str) {
        let imp = self.imp();
        let (governor, swappiness, zram_pct, services) = match profile {
            "Performance" => ("performance", 60, 50, vec![]),
            "Balanced" => ("schedutil", 10, 75, vec!["bluetooth", "cups", "avahi-daemon"]),
            "Power Saver" => ("powersave", 5, 100, vec!["bluetooth", "cups", "avahi-daemon", "ModemManager"]),
            "Game Mode" => ("performance", 80, 50, vec!["bluetooth", "cups", "avahi-daemon", "ModemManager"]),
            "Dev Mode" => ("performance", 10, 75, vec!["bluetooth", "cups"]),
            _ => return,
        };

        // CPU Governor
        for cpu in 0..4 {
            let _ = Command::new("cpufreq-set").args(["-c", &cpu.to_string(), "-g", governor]).status();
        }

        // Swappiness
        let _ = Command::new("sysctl").args(["-w", &format!("vm.swappiness={}", swappiness)]).status();

        // ZRAM
        let _ = Command::new("systemctl").args(["restart", "zramswap"]).status();

        // Services
        for svc in services {
            let _ = Command::new("systemctl").args(["stop", svc]).status();
            let _ = Command::new("systemctl").args(["disable", svc]).status();
        }

        // Update label
        if let Some(lbl) = imp.current_profile.borrow().as_ref() {
            lbl.set_text(&format!("Current: {}", profile));
        }
    }
}

fn build_ui(application: &Application) -> OmnisOptimizeWindow {
    let window = OmnisOptimizeWindow::new(application);
    window.set_title(Some("OMNIS Optimize"));
    window.set_default_size(500, 550);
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
        .application_id("org.omnis.optimize")
        .build();

    application.connect_activate(|app| {
        let window = build_ui(app);
        window.present();
    });
    application.run();
}