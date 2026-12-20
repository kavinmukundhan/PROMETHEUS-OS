//! OMNIS Audio - Minimalist audio player for OMNIS OS

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;
use std::collections::HashMap;

use adw::prelude::*;
use gio::prelude::*;
use glib::{clone, MainContext};
use gtk4::prelude::*;
use gtk4::{
    Application, ApplicationWindow, Box as GtkBox, Button, CenterBox, Label,
    ListBox, ListBoxRow, Orientation, Picture, Scale, ScrolledWindow,
    Separator, FileChooserNative, FileChooserAction, DropTarget, gdk,
};
use gstreamer::{self as gst, prelude::*};
use gstreamer_tag as gst_tag;
use mpris::Player as MprisPlayer;
use serde::{Deserialize, Serialize};

const PLAYLIST_FILE: &str = "playlist.json";

#[derive(Serialize, Deserialize)]
struct PlaylistData {
    items: Vec<String>,
    current_index: usize,
}

mod imp {
    use super::*;
    use glib::subclass::types::ObjectSubclassType;
    use std::cell::RefCell;

    #[derive(Default)]
    pub struct OmnisAudioWindow {
        pub play_button: RefCell<Option<Button>>,
        pub pause_button: RefCell<Option<Button>>,
        pub stop_button: RefCell<Option<Button>>,
        pub prev_button: RefCell<Option<Button>>,
        pub next_button: RefCell<Option<Button>>,
        pub volume_scale: RefCell<Option<Scale>>,
        pub progress_scale: RefCell<Option<Scale>>,
        pub current_time: RefCell<Option<Label>>,
        pub total_time: RefCell<Option<Label>>,
        pub track_title: RefCell<Option<Label>>,
        pub track_artist: RefCell<Option<Label>>,
        pub playlist: RefCell<Option<ListBox>>,
        pub album_art: RefCell<Option<Picture>>,
        pub player: RefCell<Option<gst::Player>>,
        pub mpris: RefCell<Option<MprisPlayer>>,
        pub current_index: RefCell<usize>,
        pub playlist_items: RefCell<Vec<PathBuf>>,
        pub is_playing: RefCell<bool>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for OmnisAudioWindow {
        const NAME: &'static str = "OmnisAudioWindow";
        type Type = super::OmnisAudioWindow;
        type ParentType = adw::ApplicationWindow;
    }

    impl ObjectImpl for OmnisAudioWindow {
        fn constructed(&self) {
            self.parent_constructed();
            self.obj().setup_player();
            self.obj().setup_mpris();
            self.obj().setup_ui();
            self.obj().load_playlist();
        }
    }

    impl WidgetImpl for OmnisAudioWindow {}
    impl WindowImpl for OmnisAudioWindow {}
    impl ApplicationWindowImpl for OmnisAudioWindow {}
    impl AdwApplicationWindowImpl for OmnisAudioWindow {}
}

glib::wrapper! {
    pub struct OmnisAudioWindow(ObjectSubclass<imp::OmnisAudioWindow>)
        @extends adw::ApplicationWindow, gtk4::ApplicationWindow, gtk4::Window, gtk4::Widget,
        @implements gio::ActionGroup, gio::ActionMap, gtk4::Accessible, gtk4::Buildable,
                    gtk4::ConstraintTarget, gtk4::Native, gtk4::Root, gtk4::ShortcutManager;
}

impl OmnisAudioWindow {
    fn setup_player(&self) {
        gst::init().unwrap();
        let player = gst::Player::new(None).unwrap();
        player.set_volume(0.8);
        *self.imp().player.borrow_mut() = Some(player);
    }

    fn setup_mpris(&self) {
        if let Ok(mpris) = MprisPlayer::new("omnis-audio") {
            mpris.set_identity("OMNIS Audio");
            *self.imp().mpris.borrow_mut() = Some(mpris);
        }
    }

    fn setup_ui(&self) {
        let imp = self.imp();

        let main_box = GtkBox::new(Orientation::Vertical, 0);
        main_box.add_css_class("main-container");
        self.set_content(Some(&main_box));

        // Header
        let header = gtk4::HeaderBar::new();
        header.add_css_class("headerbar");

        let title = Label::new(Some("OMNIS Audio"));
        title.add_css_class("title-label");
        header.set_title_widget(Some(&title));

        let open_btn = Button::from_icon_name("document-open-symbolic");
        open_btn.set_tooltip_text(Some("Add Files (Ctrl+O)"));
        open_btn.add_css_class("flat");
        open_btn.connect_clicked(clone!(@weak self as window => move |_| {
            window.open_file_dialog();
        }));
        header.pack_start(&open_btn);

        let clear_btn = Button::from_icon_name("edit-clear-symbolic");
        clear_btn.set_tooltip_text(Some("Clear Playlist"));
        clear_btn.add_css_class("flat");
        clear_btn.connect_clicked(clone!(@weak self as window => move |_| {
            window.clear_playlist();
        }));
        header.pack_start(&clear_btn);

        main_box.append(&header);

        // Album art
        let album_art = Picture::new();
        album_art.set_size_request(200, 200);
        album_art.add_css_class("album-art");
        imp.album_art.replace(Some(album_art.clone()));

        // Track info
        let track_title = Label::new(Some("No track loaded"));
        track_title.add_css_class("title-label");
        imp.track_title.replace(Some(track_title.clone()));

        let track_artist = Label::new(Some("Unknown Artist"));
        track_artist.add_css_class("artist-label");
        imp.track_artist.replace(Some(track_artist.clone()));

        // Progress
        let progress_box = GtkBox::new(Orientation::Horizontal, 8);
        progress_box.set_margin_top(12);
        progress_box.set_margin_bottom(12);
        progress_box.set_margin_start(16);
        progress_box.set_margin_end(16);

        let current_time = Label::new(Some("00:00"));
        current_time.add_css_class("time-label");
        imp.current_time.replace(Some(current_time.clone()));

        let progress_scale = Scale::new(Orientation::Horizontal, None);
        progress_scale.set_draw_value(false);
        progress_scale.set_hexpand(true);
        imp.progress_scale.replace(Some(progress_scale.clone()));

        let total_time = Label::new(Some("00:00"));
        total_time.add_css_class("time-label");
        imp.total_time.replace(Some(total_time.clone()));

        progress_box.append(&current_time);
        progress_box.append(&progress_scale);
        progress_box.append(&total_time);

        // Controls
        let controls = CenterBox::new();
        controls.set_margin_top(8);
        controls.set_margin_bottom(16);

        let prev_button = Button::from_icon_name("media-skip-backward-symbolic");
        prev_button.add_css_class("control-button");
        imp.prev_button.replace(Some(prev_button.clone()));

        let play_button = Button::from_icon_name("media-playback-start-symbolic");
        play_button.add_css_class("control-button");
        play_button.add_css_class("suggested-action");
        imp.play_button.replace(Some(play_button.clone()));

        let pause_button = Button::from_icon_name("media-playback-pause-symbolic");
        pause_button.add_css_class("control-button");
        imp.pause_button.replace(Some(pause_button.clone()));

        let stop_button = Button::from_icon_name("media-playback-stop-symbolic");
        stop_button.add_css_class("control-button");
        imp.stop_button.replace(Some(stop_button.clone()));

        let next_button = Button::from_icon_name("media-skip-forward-symbolic");
        next_button.add_css_class("control-button");
        imp.next_button.replace(Some(next_button.clone()));

        controls.set_start_widget(Some(&prev_button));
        controls.set_center_widget(Some(&GtkBox::new(Orientation::Horizontal, 8)
            .with_children(&[&play_button, &pause_button, &stop_button])));
        controls.set_end_widget(Some(&next_button));

        // Volume
        let volume_box = GtkBox::new(Orientation::Horizontal, 8);
        volume_box.set_margin_top(8);
        volume_box.set_margin_bottom(16);
        volume_box.set_margin_start(16);
        volume_box.set_margin_end(16);

        let volume_icon = Button::from_icon_name("audio-volume-high-symbolic");
        volume_icon.add_css_class("flat");

        let volume_scale = Scale::new(Orientation::Horizontal, None);
        volume_scale.set_range(0.0, 1.0);
        volume_scale.set_value(0.8);
        volume_scale.set_draw_value(false);
        volume_scale.set_hexpand(true);
        imp.volume_scale.replace(Some(volume_scale.clone()));

        volume_box.append(&volume_icon);
        volume_box.append(&volume_scale);

        // Playlist
        let playlist = ListBox::new();
        playlist.set_selection_mode(gtk4::SelectionMode::Single);
        playlist.set_vexpand(true);
        playlist.add_css_class("playlist");
        imp.playlist.replace(Some(playlist.clone()));

        let playlist_scroll = ScrolledWindow::new();
        playlist_scroll.set_child(Some(&playlist));
        playlist_scroll.set_vexpand(true);

        // Drag & drop
        let drop_target = DropTarget::new(gdk::FileList::static_type(), gdk::DragAction::COPY);
        drop_target.connect_drop(clone!(@weak self as window => move |_, value, _, _| {
            if let Ok(files) = value.get::<gdk::FileList>() {
                for file in files.iter() {
                    if let Some(path) = file.path() {
                        if Self::is_audio_file(&path) {
                            window.add_file(path);
                        }
                    }
                }
            }
            glib::Propagation::Stop
        }));
        playlist.add_controller(drop_target);

        // Double-click to play
        playlist.connect_row_activated(clone!(@weak self as window => move |_, row| {
            if let Some(idx) = row.index().as_u32() {
                window.play_index(idx as usize);
            }
        }));

        // Assemble
        let info_box = GtkBox::new(Orientation::Vertical, 4);
        info_box.set_margin_top(16);
        info_box.append(&album_art);
        info_box.append(&track_title);
        info_box.append(&track_artist);

        let center_box = GtkBox::new(Orientation::Vertical, 0);
        center_box.set_hexpand(true);
        center_box.append(&info_box);
        center_box.append(&progress_box);
        center_box.append(&controls);
        center_box.append(&volume_box);

        let separator = Separator::new(Orientation::Horizontal);
        separator.add_css_class("playlist-separator");

        main_box.append(&center_box);
        main_box.append(&separator);
        main_box.append(&playlist_scroll);

        // Signals
        self.connect_signals();
        self.setup_shortcuts();
    }

    fn connect_signals(&self) {
        let imp = self.imp();

        // Volume
        if let Some(volume_scale) = imp.volume_scale.borrow().as_ref() {
            volume_scale.connect_value_changed(clone!(@weak self as window => move |scale| {
                if let Some(player) = window.imp().player.borrow().as_ref() {
                    let _ = player.set_volume(scale.value());
                }
                if let Some(mpris) = window.imp().mpris.borrow().as_ref() {
                    mpris.set_volume(scale.value() as f64);
                }
            }));
        }

        // Play
        if let Some(btn) = imp.play_button.borrow().as_ref() {
            btn.connect_clicked(clone!(@weak self as window => move |_| {
                window.play();
            }));
        }

        // Pause
        if let Some(btn) = imp.pause_button.borrow().as_ref() {
            btn.connect_clicked(clone!(@weak self as window => move |_| {
                window.pause();
            }));
        }

        // Stop
        if let Some(btn) = imp.stop_button.borrow().as_ref() {
            btn.connect_clicked(clone!(@weak self as window => move |_| {
                window.stop();
            }));
        }

        // Prev
        if let Some(btn) = imp.prev_button.borrow().as_ref() {
            btn.connect_clicked(clone!(@weak self as window => move |_| {
                let idx = *window.imp().current_index.borrow();
                if idx > 0 {
                    window.play_index(idx - 1);
                }
            }));
        }

        // Next
        if let Some(btn) = imp.next_button.borrow().as_ref() {
            btn.connect_clicked(clone!(@weak self as window => move |_| {
                let idx = *window.imp().current_index.borrow();
                let len = window.imp().playlist_items.borrow().len();
                if idx + 1 < len {
                    window.play_index(idx + 1);
                }
            }));
        }

        // Progress seek
        if let Some(scale) = imp.progress_scale.borrow().as_ref() {
            scale.connect_change_value(clone!(@weak self as window => move |_, _, value| {
                if let Some(player) = window.imp().player.borrow().as_ref() {
                    let _ = player.seek(gst::SeekFlags::FLUSH | gst::SeekFlags::KEY_UNIT,
                        gst::ClockTime::from_nseconds((value * 1e9) as u64));
                }
                glib::Propagation::Proceed
            }));
        }

        // Periodic update
        glib::timeout_add_local(Duration::from_millis(500), clone!(@weak self as window => move || {
            window.update_position();
            glib::Continue(true)
        }));
    }

    fn setup_shortcuts(&self) {
        let shortcuts = gtk4::ShortcutController::new();
        shortcuts.add_shortcut(gtk4::Shortcut::new(
            gtk4::ShortcutTrigger::parse_string("space").unwrap(),
            gtk4::ShortcutAction::parse_string("window.play-pause").unwrap(),
        ));
        shortcuts.add_shortcut(gtk4::Shortcut::new(
            gtk4::ShortcutTrigger::parse_string("<ctrl>o").unwrap(),
            gtk4::ShortcutAction::parse_string("window.open").unwrap(),
        ));
        shortcuts.add_shortcut(gtk4::Shortcut::new(
            gtk4::ShortcutTrigger::parse_string("Left").unwrap(),
            gtk4::ShortcutAction::parse_string("window.seek-backward").unwrap(),
        ));
        shortcuts.add_shortcut(gtk4::Shortcut::new(
            gtk4::ShortcutTrigger::parse_string("Right").unwrap(),
            gtk4::ShortcutAction::parse_string("window.seek-forward").unwrap(),
        ));
        shortcuts.add_shortcut(gtk4::Shortcut::new(
            gtk4::ShortcutTrigger::parse_string("Up").unwrap(),
            gtk4::ShortcutAction::parse_string("window.volume-up").unwrap(),
        ));
        shortcuts.add_shortcut(gtk4::Shortcut::new(
            gtk4::ShortcutTrigger::parse_string("Down").unwrap(),
            gtk4::ShortcutAction::parse_string("window.volume-down").unwrap(),
        ));
        self.add_controller(shortcuts);
    }

    fn play(&self) {
        if let Some(player) = self.imp().player.borrow().as_ref() {
            player.play();
            *self.imp().is_playing.borrow_mut() = true;
            if let Some(mpris) = self.imp().mpris.borrow().as_ref() {
                mpris.playback_status = mpris::PlaybackStatus::Playing;
            }
        }
    }

    fn pause(&self) {
        if let Some(player) = self.imp().player.borrow().as_ref() {
            player.pause();
            *self.imp().is_playing.borrow_mut() = false;
            if let Some(mpris) = self.imp().mpris.borrow().as_ref() {
                mpris.playback_status = mpris::PlaybackStatus::Paused;
            }
        }
    }

    fn stop(&self) {
        if let Some(player) = self.imp().player.borrow().as_ref() {
            player.stop();
            *self.imp().is_playing.borrow_mut() = false;
            if let Some(mpris) = self.imp().mpris.borrow().as_ref() {
                mpris.playback_status = mpris::PlaybackStatus::Stopped;
            }
        }
    }

    fn update_position(&self) {
        let imp = self.imp();
        if let Some(player) = imp.player.borrow().as_ref() {
            if let Ok(position) = player.position() {
                let pos_secs = position.nseconds() as f64 / 1e9;
                if let Some(scale) = imp.progress_scale.borrow().as_ref() {
                    scale.set_value(pos_secs);
                }
                if let Some(label) = imp.current_time.borrow().as_ref() {
                    label.set_text(&format_time(pos_secs));
                }
            }
            if let Ok(duration) = player.duration() {
                let dur_secs = duration.nseconds() as f64 / 1e9;
                if let Some(scale) = imp.progress_scale.borrow().as_ref() {
                    scale.set_range(0.0, dur_secs);
                }
                if let Some(label) = imp.total_time.borrow().as_ref() {
                    label.set_text(&format_time(dur_secs));
                }
                // Update MPRIS
                if let Some(mpris) = imp.mpris.borrow().as_ref() {
                    mpris.position = (pos_secs * 1_000_000.0) as i64;
                    mpris.metadata.length = Some((dur_secs * 1_000_000.0) as i64);
                }
            }
        }
    }

    pub fn add_file(&self, path: PathBuf) {
        let imp = self.imp();
        let mut items = imp.playlist_items.borrow_mut();
        if items.iter().any(|p| p == &path) {
            return; // Avoid duplicates
        }
        items.push(path.clone());

        let row = ListBoxRow::new();
        let label = Label::new(Some(path.file_name().unwrap().to_str().unwrap()));
        label.set_xalign(0.0);
        label.add_css_class("playlist-item");
        row.set_child(Some(&label));
        if let Some(playlist) = imp.playlist.borrow().as_ref() {
            playlist.append(&row);
        }
        self.save_playlist();
    }

    pub fn play_index(&self, index: usize) {
        let imp = self.imp();
        let items = imp.playlist_items.borrow();
        if let Some(path) = items.get(index) {
            *imp.current_index.borrow_mut() = index;
            if let Some(player) = imp.player.borrow().as_ref() {
                let uri = format!("file://{}", path.to_string_lossy());
                let _ = player.set_uri(&uri);
                let _ = player.play();
                *imp.is_playing.borrow_mut() = true;

                // Update metadata
                self.update_metadata(path);

                if let Some(mpris) = imp.mpris.borrow().as_ref() {
                    mpris.playback_status = mpris::PlaybackStatus::Playing;
                }
            }
        }
    }

    fn update_metadata(&self, path: &PathBuf) {
        let imp = self.imp();
        if let Some(label) = imp.track_title.borrow().as_ref() {
            label.set_text(&path.file_stem().unwrap().to_string_lossy());
        }
        // Extract tags via gstreamer
        if let Ok(tags) = gst_tag::TagList::from_file(path.to_str().unwrap_or("")) {
            if let Some(artist) = tags.get::<gst_tag::Artist>() {
                if let Some(label) = imp.track_artist.borrow().as_ref() {
                    label.set_text(artist.get().unwrap().as_str());
                }
            }
        }
    }

    fn clear_playlist(&self) {
        let imp = self.imp();
        imp.playlist_items.borrow_mut().clear();
        if let Some(playlist) = imp.playlist.borrow().as_ref() {
            while let Some(row) = playlist.first_child() {
                playlist.remove(&row);
            }
        }
        self.stop();
        self.save_playlist();
    }

    fn open_file_dialog(&self) {
        let dialog = FileChooserNative::new(
            Some("Add Audio Files"),
            Some(self),
            FileChooserAction::Open,
            Some("Add"),
            Some("Cancel"),
        );
        dialog.set_select_multiple(true);
        let filter = gtk4::FileFilter::new();
        filter.set_name(Some("Audio Files"));
        filter.add_mime_type("audio/mpeg");
        filter.add_mime_type("audio/flac");
        filter.add_mime_type("audio/ogg");
        filter.add_mime_type("audio/wav");
        filter.add_mime_type("audio/x-wav");
        filter.add_mime_type("audio/mp4");
        filter.add_mime_type("audio/x-m4a");
        dialog.add_filter(&filter);

        dialog.connect_response(clone!(@weak self as window => move |dialog, response| {
            if response == gtk4::ResponseType::Accept {
                let files = dialog.files();
                for index in 0..files.n_items() {
                    if let Some(file) = files.item(index).and_then(|item| item.downcast::<gio::File>().ok()) {
                        if let Some(path) = file.path() {
                            if Self::is_audio_file(&path) {
                                window.add_file(path);
                            }
                        }
                    }
                }
            }
            dialog.hide();
        }));
        dialog.show();
    }

    fn is_audio_file(path: &std::path::Path) -> bool {
        matches!(
            path.extension().and_then(|s| s.to_str()).unwrap_or("").to_lowercase().as_str(),
            "mp3" | "flac" | "ogg" | "wav" | "m4a" | "aac" | "opus"
        )
    }

    fn save_playlist(&self) {
        let imp = self.imp();
        let items: Vec<String> = imp.playlist_items.borrow().iter()
            .map(|p| p.to_string_lossy().to_string())
            .collect();
        let data = PlaylistData {
            items,
            current_index: *imp.current_index.borrow(),
        };
        if let Ok(json) = serde_json::to_string(&data) {
            if let Some(dir) = dirs::data_local_dir() {
                let path = dir.join("omnis-audio").join(PLAYLIST_FILE);
                let _ = std::fs::create_dir_all(path.parent().unwrap());
                let _ = std::fs::write(path, json);
            }
        }
    }

    fn load_playlist(&self) {
        if let Some(dir) = dirs::data_local_dir() {
            let path = dir.join("omnis-audio").join(PLAYLIST_FILE);
            if let Ok(json) = std::fs::read_to_string(path) {
                if let Ok(data) = serde_json::from_str::<PlaylistData>(&json) {
                    for item in data.items {
                        let path = PathBuf::from(item);
                        if path.exists() {
                            self.add_file(path);
                        }
                    }
                    if data.current_index < self.imp().playlist_items.borrow().len() {
                        *self.imp().current_index.borrow_mut() = data.current_index;
                    }
                }
            }
        }
    }
}

fn format_time(secs: f64) -> String {
    let mins = (secs / 60.0) as u64;
    let secs = (secs % 60.0) as u64;
    format!("{:02}:{:02}", mins, secs)
}

fn build_ui(application: &Application) -> OmnisAudioWindow {
    let window = OmnisAudioWindow::new(application);
    window.set_title(Some("OMNIS Audio"));
    window.set_default_size(600, 450);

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
        .application_id("org.omnis.audio")
        .build();

    application.connect_activate(|app| {
        let window = build_ui(app);
        window.present();
    });

    application.run();
}