//! OMNIS Calc - Scientific & Programmer Calculator
//! Two modes: Scientific (trig, log, constants) & Programmer (hex, bin, bitwise)

use std::cell::RefCell;
use std::f64::consts::PI;

use adw::prelude::*;
use gio::prelude::*;
use glib::clone;
use gtk4::prelude::*;
use gtk4::subclass::prelude::ObjectSubclassIsExt;
use gtk4::{
    Application, ApplicationWindow, Box as GtkBox, Button, Entry, Grid,
    Label, Orientation, ScrolledWindow, Stack, StackSwitcher,
};

#[derive(Debug, Clone, Copy, PartialEq, Default)]
enum CalcMode {
    #[default]
    Scientific,
    Programmer,
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
enum AngleMode {
    #[default]
    Deg,
    Rad,
}

mod imp {
    use super::*;
    use gtk4::subclass::prelude::*;
    use adw::subclass::prelude::*;
    use std::cell::RefCell;

    #[derive(Default)]
    pub struct OmnisCalcWindow {
        pub display: RefCell<Option<Entry>>,
        pub stack: RefCell<Option<Stack>>,
        pub mode: RefCell<CalcMode>,
        pub angle_mode: RefCell<AngleMode>,
        // Scientific state
        pub sci_accumulator: RefCell<f64>,
        pub sci_pending_op: RefCell<Option<String>>,
        pub sci_new_input: RefCell<bool>,
        // Programmer state
        pub prog_value: RefCell<u64>,
        pub prog_base: RefCell<u32>, // 16, 10, 8, 2
    }

    #[glib::object_subclass]
    impl ObjectSubclass for OmnisCalcWindow {
        const NAME: &'static str = "OmnisCalcWindow";
        type Type = super::OmnisCalcWindow;
        type ParentType = adw::ApplicationWindow;
    }

    impl ObjectImpl for OmnisCalcWindow {
        fn constructed(&self) {
            self.parent_constructed();
            self.obj().setup_ui();
        }
    }

    impl WidgetImpl for OmnisCalcWindow {}
    impl WindowImpl for OmnisCalcWindow {}
    impl ApplicationWindowImpl for OmnisCalcWindow {}
    impl AdwApplicationWindowImpl for OmnisCalcWindow {}
}

glib::wrapper! {
    pub struct OmnisCalcWindow(ObjectSubclass<imp::OmnisCalcWindow>)
        @extends adw::ApplicationWindow, gtk4::ApplicationWindow, gtk4::Window, gtk4::Widget,
        @implements gio::ActionGroup, gio::ActionMap, gtk4::Accessible, gtk4::Buildable,
                    gtk4::ConstraintTarget, gtk4::Native, gtk4::Root, gtk4::ShortcutManager;
}

impl OmnisCalcWindow {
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

    fn show_mode(&self, name: &str) {
        if let Some(stack) = self.imp().stack.borrow().as_ref() {
            stack.set_visible_child_name(name);
        }
    }

    fn setup_ui(&self) {
        let imp = self.imp();

        let main_box = GtkBox::new(Orientation::Vertical, 0);
        main_box.add_css_class("main-container");
        self.set_content(Some(&main_box));

        // Header
        let header = gtk4::HeaderBar::new();
        header.set_show_title_buttons(true);
        header.add_css_class("headerbar");

        let title = Label::new(Some("OMNIS Calc"));
        title.add_css_class("title-label");
        header.set_title_widget(Some(&title));

        // Mode switcher
        let mode_switcher = StackSwitcher::new();
        mode_switcher.add_css_class("mode-switcher");
        header.pack_start(&mode_switcher);

        main_box.append(&header);

        // Stack for modes
        let stack = Stack::new();
        stack.set_vexpand(true);
        stack.set_hexpand(true);
        imp.stack.replace(Some(stack.clone()));
        mode_switcher.set_stack(Some(&stack));

        // Scientific mode
        let sci_grid = self.build_scientific_grid();
        let sci_scroll = ScrolledWindow::new();
        sci_scroll.set_child(Some(&sci_grid));
        sci_scroll.set_policy(gtk4::PolicyType::Never, gtk4::PolicyType::Automatic);
        stack.add_titled(&sci_scroll, Some("scientific"), "Scientific");

        // Programmer mode
        let prog_grid = self.build_programmer_grid();
        let prog_scroll = ScrolledWindow::new();
        prog_scroll.set_child(Some(&prog_grid));
        prog_scroll.set_policy(gtk4::PolicyType::Never, gtk4::PolicyType::Automatic);
        stack.add_titled(&prog_scroll, Some("programmer"), "Programmer");

        // Display (shared)
        let display = Entry::new();
        display.set_editable(false);
        gtk4::prelude::EntryExt::set_alignment(&display, 1.0);
        display.set_text("0");
        display.add_css_class("calc-display");
        imp.display.replace(Some(display.clone()));

        let display_box = GtkBox::new(Orientation::Horizontal, 0);
        display_box.set_margin_top(16);
        display_box.set_margin_bottom(8);
        display_box.set_margin_start(16);
        display_box.set_margin_end(16);
        display_box.append(&display);
        // header, then display, then the button grids
        display.set_hexpand(true);
        main_box.append(&display_box);
        main_box.append(&stack);

        // Keyboard shortcuts
        let shortcuts = gtk4::ShortcutController::new();
        self.bind_key(&shortcuts, "<ctrl>1", |w| { w.show_mode("scientific") });
        self.bind_key(&shortcuts, "<ctrl>2", |w| { w.show_mode("programmer") });
        self.add_controller(shortcuts);
    }

    fn build_scientific_grid(&self) -> Grid {
        let grid = Grid::new();
        grid.set_row_spacing(4);
        grid.set_column_spacing(4);
        grid.set_column_homogeneous(true);
        grid.set_margin_top(8);
        grid.set_margin_bottom(16);
        grid.set_margin_start(16);
        grid.set_margin_end(16);

        let buttons: &[(&str, &str, usize, usize)] = &[
            // Row 0
            ("C", "clear", 0, 0), ("⌫", "backspace", 1, 0), ("(", "paren_left", 2, 0), (")", "paren_right", 3, 0), ("DEG/RAD", "angle_mode", 4, 0),
            // Row 1
            ("sin", "sin", 0, 1), ("cos", "cos", 1, 1), ("tan", "tan", 2, 1), ("π", "pi", 3, 1), ("e", "e", 4, 1),
            // Row 2
            ("asin", "asin", 0, 2), ("acos", "acos", 1, 2), ("atan", "atan", 2, 2), ("x²", "square", 3, 2), ("xʸ", "pow", 4, 2),
            // Row 3
            ("log", "log", 0, 3), ("ln", "ln", 1, 3), ("√", "sqrt", 2, 3), ("∛", "cbrt", 3, 3), ("10ˣ", "pow10", 4, 3),
            // Row 4
            ("7", "7", 0, 4), ("8", "8", 1, 4), ("9", "9", 2, 4), ("÷", "divide", 3, 4), ("%", "modulo", 4, 4),
            // Row 5
            ("4", "4", 0, 5), ("5", "5", 1, 5), ("6", "6", 2, 5), ("×", "multiply", 3, 5), ("1/x", "reciprocal", 4, 5),
            // Row 6
            ("1", "1", 0, 6), ("2", "2", 1, 6), ("3", "3", 2, 6), ("−", "subtract", 3, 6), ("±", "negate", 4, 6),
            // Row 7
            ("0", "0", 0, 7), (".", "decimal", 1, 7), ("=", "equals", 2, 7), ("+", "add", 3, 7), ("!", "factorial", 4, 7),
        ];

        for (label, action, col, row) in buttons {
            let btn = Button::with_label(label);
            btn.add_css_class("calc-button");
            if matches!(*label, "÷" | "×" | "−" | "+" | "=") {
                btn.add_css_class("operator");
            } else if matches!(*label, "C" | "⌫") {
                btn.add_css_class("function");
            }
            btn.connect_clicked(clone!(@weak self as window => move |_| {
                window.handle_scientific_action(action);
            }));
            grid.attach(&btn, *col as i32, *row as i32, 1, 1);
        }

        grid
    }

    fn build_programmer_grid(&self) -> Grid {
        let grid = Grid::new();
        grid.set_row_spacing(4);
        grid.set_column_spacing(4);
        grid.set_column_homogeneous(true);
        grid.set_margin_top(8);
        grid.set_margin_bottom(16);
        grid.set_margin_start(16);
        grid.set_margin_end(16);

        // Base selector row
        let bases = ["HEX", "DEC", "OCT", "BIN"];
        for (i, base) in bases.iter().enumerate() {
            let btn = Button::with_label(base);
            btn.add_css_class("calc-button");
            btn.add_css_class("base-button");
            let base = *base;
            btn.connect_clicked(clone!(@weak self as window => move |_| {
                window.set_programmer_base(base);
            }));
            grid.attach(&btn, i as i32, 0, 1, 1);
        }

        let buttons: &[(&str, &str, usize, usize)] = &[
            // Row 1
            ("A", "hex_a", 0, 1), ("B", "hex_b", 1, 1), ("C", "hex_c", 2, 1), ("D", "hex_d", 3, 1), ("E", "hex_e", 4, 1), ("F", "hex_f", 5, 1),
            // Row 2
            ("AND", "and", 0, 2), ("OR", "or", 1, 2), ("XOR", "xor", 2, 2), ("NOT", "not", 3, 2), ("<<", "shl", 4, 2), (">>", "shr", 5, 2),
            // Row 3
            ("7", "7", 0, 3), ("8", "8", 1, 3), ("9", "9", 2, 3), ("÷", "divide", 3, 3), ("%", "modulo", 4, 3), ("ROT", "rotate", 5, 3),
            // Row 4
            ("4", "4", 0, 4), ("5", "5", 1, 4), ("6", "6", 2, 4), ("×", "multiply", 3, 4), ("±", "negate", 4, 4), ("MS", "mem_store", 5, 4),
            // Row 5
            ("1", "1", 0, 5), ("2", "2", 1, 5), ("3", "3", 2, 5), ("−", "subtract", 3, 5), ("=", "equals", 4, 5), ("MR", "mem_recall", 5, 5),
            // Row 6
            ("0", "0", 0, 6), ("C", "clear", 1, 6), ("⌫", "backspace", 2, 6), ("+", "add", 3, 6), ("MC", "mem_clear", 4, 6), ("M+", "mem_add", 5, 6),
        ];

        for (label, action, col, row) in buttons {
            let btn = Button::with_label(label);
            btn.add_css_class("calc-button");
            if matches!(*label, "÷" | "×" | "−" | "+" | "=") {
                btn.add_css_class("operator");
            } else if matches!(*label, "C" | "⌫") {
                btn.add_css_class("function");
            }
            btn.connect_clicked(clone!(@weak self as window => move |_| {
                window.handle_programmer_action(action);
            }));
            grid.attach(&btn, *col as i32, *row as i32, 1, 1);
        }

        grid
    }

    fn handle_scientific_action(&self, action: &str) {
        let imp = self.imp();
        let display = imp.display.borrow().as_ref().unwrap().clone();
        let mut text = display.text().to_string();

        match action {
            s if (s.len() == 1 && s.chars().next().unwrap().is_ascii_digit()) || s == "." => {
                if *imp.sci_new_input.borrow() {
                    text = if action == "." { "0." } else { action }.to_string();
                    *imp.sci_new_input.borrow_mut() = false;
                } else if action == "." && text.contains('.') {
                    return;
                } else {
                    text.push_str(action);
                }
                display.set_text(&text);
            }
            "pi" => {
                display.set_text(&PI.to_string());
                *imp.sci_new_input.borrow_mut() = true;
            }
            "e" => {
                display.set_text(&std::f64::consts::E.to_string());
                *imp.sci_new_input.borrow_mut() = true;
            }
            "clear" => {
                display.set_text("0");
                *imp.sci_accumulator.borrow_mut() = 0.0;
                *imp.sci_pending_op.borrow_mut() = None;
                *imp.sci_new_input.borrow_mut() = true;
            }
            "backspace" => {
                if text.len() > 1 {
                    text.pop();
                    display.set_text(&text);
                } else {
                    display.set_text("0");
                    *imp.sci_new_input.borrow_mut() = true;
                }
            }
            "add" | "subtract" | "multiply" | "divide" | "pow" | "modulo" => {
                let value = text.parse::<f64>().unwrap_or(0.0);
                let pending = imp.sci_pending_op.borrow().clone();
                if let Some(op) = pending {
                    let acc = *imp.sci_accumulator.borrow();
                    let result = match op.as_str() {
                        "add" => acc + value,
                        "subtract" => acc - value,
                        "multiply" => acc * value,
                        "divide" => if value != 0.0 { acc / value } else { 0.0 },
                        "pow" => acc.powf(value),
                        "modulo" => acc % value,
                        _ => value,
                    };
                    display.set_text(&result.to_string());
                    *imp.sci_accumulator.borrow_mut() = result;
                } else {
                    *imp.sci_accumulator.borrow_mut() = value;
                }
                *imp.sci_pending_op.borrow_mut() = Some(action.to_string());
                *imp.sci_new_input.borrow_mut() = true;
            }
            "equals" => {
                let value = text.parse::<f64>().unwrap_or(0.0);
                if let Some(op) = imp.sci_pending_op.borrow().as_ref() {
                    let acc = *imp.sci_accumulator.borrow();
                    let result = match op.as_str() {
                        "add" => acc + value,
                        "subtract" => acc - value,
                        "multiply" => acc * value,
                        "divide" => if value != 0.0 { acc / value } else { 0.0 },
                        "pow" => acc.powf(value),
                        "modulo" => acc % value,
                        _ => value,
                    };
                    display.set_text(&result.to_string());
                    *imp.sci_accumulator.borrow_mut() = result;
                    *imp.sci_pending_op.borrow_mut() = None;
                }
                *imp.sci_new_input.borrow_mut() = true;
            }
            "sin" | "cos" | "tan" => {
                let value = text.parse::<f64>().unwrap_or(0.0);
                let rad = if *imp.angle_mode.borrow() == AngleMode::Deg {
                    value * PI / 180.0
                } else {
                    value
                };
                let result = match action {
                    "sin" => rad.sin(),
                    "cos" => rad.cos(),
                    "tan" => rad.tan(),
                    _ => value,
                };
                display.set_text(&result.to_string());
                *imp.sci_new_input.borrow_mut() = true;
            }
            "asin" | "acos" | "atan" => {
                let value = text.parse::<f64>().unwrap_or(0.0);
                let result = match action {
                    "asin" => value.asin(),
                    "acos" => value.acos(),
                    "atan" => value.atan(),
                    _ => value,
                };
                let deg = if *imp.angle_mode.borrow() == AngleMode::Deg {
                    result * 180.0 / PI
                } else {
                    result
                };
                display.set_text(&deg.to_string());
                *imp.sci_new_input.borrow_mut() = true;
            }
            "log" => {
                let value = text.parse::<f64>().unwrap_or(0.0);
                display.set_text(&value.log10().to_string());
                *imp.sci_new_input.borrow_mut() = true;
            }
            "ln" => {
                let value = text.parse::<f64>().unwrap_or(0.0);
                display.set_text(&value.ln().to_string());
                *imp.sci_new_input.borrow_mut() = true;
            }
            "sqrt" => {
                let value = text.parse::<f64>().unwrap_or(0.0);
                display.set_text(&value.sqrt().to_string());
                *imp.sci_new_input.borrow_mut() = true;
            }
            "cbrt" => {
                let value = text.parse::<f64>().unwrap_or(0.0);
                display.set_text(&value.cbrt().to_string());
                *imp.sci_new_input.borrow_mut() = true;
            }
            "square" => {
                let value = text.parse::<f64>().unwrap_or(0.0);
                display.set_text(&(value * value).to_string());
                *imp.sci_new_input.borrow_mut() = true;
            }
            "reciprocal" => {
                let value = text.parse::<f64>().unwrap_or(0.0);
                if value != 0.0 {
                    display.set_text(&(1.0 / value).to_string());
                }
                *imp.sci_new_input.borrow_mut() = true;
            }
            "negate" => {
                let value = text.parse::<f64>().unwrap_or(0.0);
                display.set_text(&(-value).to_string());
                *imp.sci_new_input.borrow_mut() = true;
            }
            "pow10" => {
                let value = text.parse::<f64>().unwrap_or(0.0);
                display.set_text(&(10.0_f64.powf(value)).to_string());
                *imp.sci_new_input.borrow_mut() = true;
            }
            "factorial" => {
                let value = text.parse::<f64>().unwrap_or(0.0);
                if value >= 0.0 && value.fract() == 0.0 && value <= 170.0 {
                    let mut result = 1.0;
                    for i in 2..=value as u64 {
                        result *= i as f64;
                    }
                    display.set_text(&result.to_string());
                }
                *imp.sci_new_input.borrow_mut() = true;
            }
            "angle_mode" => {
                let new_mode = if *imp.angle_mode.borrow() == AngleMode::Deg {
                    AngleMode::Rad
                } else {
                    AngleMode::Deg
                };
                *imp.angle_mode.borrow_mut() = new_mode;
                println!("Angle mode: {:?}", new_mode);
            }
            _ => {}
        }
    }

    fn handle_programmer_action(&self, action: &str) {
        let imp = self.imp();
        let display = imp.display.borrow().as_ref().unwrap().clone();
        let mut text = display.text().to_string();
        let base = *imp.prog_base.borrow();

        match action {
            s if s.len() == 1 && s.chars().next().unwrap().is_ascii_hexdigit() => {
                let digit = action.to_lowercase();
                if *imp.prog_base.borrow() == 2 && !matches!(digit.as_str(), "0" | "1") { return; }
                if *imp.prog_base.borrow() == 8 && digit.parse::<u32>().unwrap_or(10) >= 8 { return; }
                if text == "0" {
                    text = digit.to_uppercase();
                } else {
                    text.push_str(&digit.to_uppercase());
                }
                display.set_text(&text);
            }
            "hex_a" | "hex_b" | "hex_c" | "hex_d" | "hex_e" | "hex_f" => {
                if base < 16 { return; }
                let digit = action.chars().last().unwrap().to_uppercase().to_string();
                if text == "0" { text = digit; } else { text.push_str(&digit); }
                display.set_text(&text);
            }
            "clear" => {
                display.set_text("0");
                *imp.prog_value.borrow_mut() = 0;
            }
            "backspace" => {
                if text.len() > 1 { text.pop(); display.set_text(&text); } else { display.set_text("0"); }
            }
            "and" | "or" | "xor" => {
                let value = u64::from_str_radix(&text, base).unwrap_or(0);
                *imp.prog_value.borrow_mut() = value;
                // Store pending op
            }
            "not" => {
                let value = u64::from_str_radix(&text, base).unwrap_or(0);
                display.set_text(&format!("{:X}", !value));
            }
            "shl" | "shr" => {
                // Shift operations
            }
            "divide" | "multiply" | "subtract" | "add" | "modulo" => {
                // Basic arithmetic in programmer mode
            }
            "equals" => {
                // Evaluate
            }
            "negate" => {
                let value = u64::from_str_radix(&text, base).unwrap_or(0);
                display.set_text(&format!("{:X}", value.wrapping_neg()));
            }
            _ => {}
        }
    }

    fn set_programmer_base(&self, base: &str) {
        let imp = self.imp();
        let new_base = match base {
            "HEX" => 16,
            "DEC" => 10,
            "OCT" => 8,
            "BIN" => 2,
            _ => return,
        };
        *imp.prog_base.borrow_mut() = new_base;
        // Convert current display value
        let display = imp.display.borrow().as_ref().unwrap().clone();
        let text = display.text().to_string();
        if let Ok(value) = u64::from_str_radix(&text, *imp.prog_base.borrow()) {
            let new_text = match new_base {
                16 => format!("{:X}", value),
                10 => value.to_string(),
                8 => format!("{:o}", value),
                2 => format!("{:b}", value),
                _ => text,
            };
            display.set_text(&new_text);
        }
    }
}

fn build_ui(application: &Application) -> OmnisCalcWindow {
    let window = OmnisCalcWindow::new(application);
    window.set_title(Some("OMNIS Calc"));
    window.set_default_size(420, 620);
    window.set_resizable(false);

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
        .application_id("org.omnis.calc")
        .build();

    application.connect_activate(|app| {
        adw::init().expect("libadwaita");
        adw::StyleManager::default().set_color_scheme(adw::ColorScheme::ForceDark);
        let window = build_ui(app);
        window.present();
    });

    application.run();
}