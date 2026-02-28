use std::{cell::Cell, fmt::Display, io::{BufReader, Cursor}, process::Command, thread, time::Duration};

use ksni::{Handle, TrayMethods};
use relm4::{AsyncComponentSender, RelmApp, RelmWidgetExt, loading_widgets::LoadingWidgets, prelude::{AsyncComponent, AsyncComponentParts}, view};
use gtk4::{self as gtk, glib::Propagation, prelude::{BoxExt, ButtonExt, CheckButtonExt, GtkWindowExt, OrientableExt, WidgetExt}};
use rodio::{OutputStream};

use crate::{global_shortcuts::{ShortcutsState, setup_global_shortcuts}, tray::MyTray, unwrap_log_errors::OkOrLog};
mod unwrap_log_errors;
mod global_shortcuts;
mod tray;

#[derive(Debug, PartialEq, Clone)]
enum AppMsg {
    Activate,
    Deactivate,
    ChangeShortcut,
    ShortcutChangeIsUnsupported,
    HideWindow,
    ShowWindow,
    ToggleSound,
}

impl Display for AppMsg {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "({})", self)
    }
}

struct AppModel<'a> {
    activated: Cell<bool>,
    shortcut_change_is_supported: Cell<bool>,
    sound_enabled: Cell<bool>,
    shortcut_state: Option<ShortcutsState<'a>>,
    tray: Option<Handle<MyTray>>,
    output_stream: Option<OutputStream>
}

#[relm4::component(async)]
impl AsyncComponent for AppModel<'static> {
    type Init = ();
    type Input = AppMsg;
    type Output = ();
    type CommandOutput = ();

    view! {
        gtk::Window {
            set_title: Some("2 Pressed 2 Talk"),
            set_default_width: 300,
            set_default_height: 100,

            gtk::Box {
                set_orientation: gtk::Orientation::Vertical,
                set_spacing: 5,
                set_margin_all: 5,
                if model.activated.get() {
                    gtk::Label {
                        set_label: "Microphone is Activated",
                        set_margin_all: 5,
                    }
                } else {
                    gtk::Label {
                        set_label: "Microphone is Deactivated",
                        set_margin_all: 5,
                    }
                },
                
                gtk::CheckButton {
                    set_label: Some("Play notification sound"),
                    set_active: model.sound_enabled.get(),
                    connect_toggled => AppMsg::ToggleSound,
                },
                
                if model.shortcut_change_is_supported.get() {
                    gtk::Button {
                        #[watch]
                        set_label: "Change shortcut",
                        connect_clicked => AppMsg::ChangeShortcut,
                    }
                } else {
                    gtk::Button {
                        #[watch]
                        set_label: "Unsupported",
                        set_sensitive: false,
                        connect_clicked => AppMsg::ChangeShortcut,
                    }
                },
                
                gtk::Button {
                    set_label: "Hide",
                    connect_clicked => AppMsg::HideWindow
                }
            }
        }
    }
    
    fn init_loading_widgets(root: Self::Root) -> Option<LoadingWidgets> {
        view! {
            #[local]
            root {
                set_title: Some("2 Pressed 2 Talk"),
                set_default_size: (300, 100),

                #[name(spinner)]
                gtk::Spinner {
                    start: (),
                    set_halign: gtk::Align::Center,
                }
            }
        }
        Some(LoadingWidgets::new(root, spinner))
    }

    async fn init(
        _init: Self::Init,
        window: Self::Root,
        sender: AsyncComponentSender<Self>,
    ) -> AsyncComponentParts<Self> {
        let stream_handle = match rodio::OutputStreamBuilder::open_default_stream() {
            Ok(stream_handle) => { Some(stream_handle) }
            Err(err) => { 
                log::error!("{}", err);
                None
            }
        };
            
        let shortcut_state =
            setup_global_shortcuts(window.clone(), sender.input_sender().clone()).await.ok_or_log();
        
        let tray = MyTray {
            activated: false,
            hidden: false,
            sender: sender.input_sender().clone()
        }.spawn().await.ok_or_log();
        
        let model = AppModel {
            activated: Cell::new(false),
            shortcut_change_is_supported: Cell::new(true),
            sound_enabled: Cell::new(false),
            shortcut_state: shortcut_state,
            tray: tray,
            output_stream: stream_handle
        };
        
        window.connect_close_request({
            let sender = sender.clone();
            move |_| {
                sender.input(AppMsg::Activate);
                Propagation::Proceed
            }
        });

        let widgets = view_output!();

        AsyncComponentParts { model, widgets }
    }

    async fn update(&mut self, msg: Self::Input, _sender: AsyncComponentSender<Self>, window: &Self::Root) {
        let mixer = match &self.output_stream {
            Some(stream) => { Some(stream.mixer()) }
            None => { None }
        };
        
        match msg {
            AppMsg::Activate => {
                if self.activated.get() { return; }
                self.activated.set(true);
                
                let exit_status = Command::new("wpctl")
                    .args(["set-volume", "@DEFAULT_AUDIO_SOURCE@", "1.0"])
                    .status();
                
                match exit_status {
                    Ok(_exit_status) => { }
                    Err(error) => { log::error!("Error: {}", error); }
                }
                
                if let Some(tray) = &self.tray {
                    tray.update(|tray: &mut MyTray| { tray.activated = true }).await;
                }
                
                if !self.sound_enabled.get() { return; }
                let mixer = some_or_return!(mixer);
                let on_sound_bytes = include_bytes!("../sounds/on.ogg");
                thread::spawn({
                    let mixer = mixer.clone();
                    move || {
                        let beep = rodio::play(&mixer, BufReader::new(Cursor::new(on_sound_bytes)));
                        match beep {
                            Ok(beep) => {
                                beep.set_volume(0.2);
                                thread::sleep(Duration::from_millis(250));
                                drop(beep);
                            }
                            Err(err) => {
                                log::error!("Error playing sound: {}", err);
                            }
                        }
                    }
                });
            }
            AppMsg::Deactivate => {
                if !self.activated.get() { return; }
                self.activated.set(false);
                
                let exit_status = Command::new("wpctl")
                    .args(["set-volume", "@DEFAULT_AUDIO_SOURCE@", "0.0"])
                    .status();
                
                match exit_status {
                    Ok(_exit_status) => { }
                    Err(error) => { log::error!("Error: {}", error); }
                }
                
                if let Some(tray) = &self.tray {
                    tray.update(|tray: &mut MyTray| { tray.activated = false }).await;
                }
                
                if !self.sound_enabled.get() { return; }
                let mixer = some_or_return!(mixer);
                let off_sound_bytes = include_bytes!("../sounds/off.ogg");
                thread::spawn({
                    let mixer = mixer.clone();
                    move || {
                        let beep = rodio::play(&mixer, BufReader::new(Cursor::new(off_sound_bytes)));
                        match beep {
                            Ok(beep) => {
                                beep.set_volume(0.2);
                                thread::sleep(Duration::from_millis(250));
                                drop(beep);
                            }
                            Err(err) => {
                                log::error!("Error playing sound: {}", err);
                            }
                        }
                    }
                });
            }
            AppMsg::ChangeShortcut => {
                let shortcut_state = some_or_return!(&self.shortcut_state);
                let result = shortcut_state.configure().await;
                if result.is_err() {
                    _sender.input(AppMsg::ShortcutChangeIsUnsupported);
                }
            }
            AppMsg::ShortcutChangeIsUnsupported => {
                self.shortcut_change_is_supported.set(false);
            }
            AppMsg::ToggleSound => {
                self.sound_enabled.set(!self.sound_enabled.get());
            }
            AppMsg::HideWindow => {
                window.hide();
                let tray = some_or_return!(&self.tray);
                tray.update(|tray: &mut MyTray| { tray.hidden = true; }).await;
            }
            AppMsg::ShowWindow => {
                window.show();
                let tray = some_or_return!(&self.tray);
                tray.update(|tray: &mut MyTray| { tray.hidden = false; }).await;
            }
        }
    }
}

fn main() {
    env_logger::builder()
        .filter_level(log::LevelFilter::Warn)
        .init();
    
    let app = RelmApp::new("starmage27.im2pressed2talk");
    app.run_async::<AppModel>(());
}
