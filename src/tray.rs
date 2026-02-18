use relm4::Sender;

use crate::{AppMsg};

#[derive(Debug, Clone)]
pub struct MyTray {
    pub activated: bool,
    pub hidden: bool,
    pub sender: Sender<AppMsg>
}

impl ksni::Tray for MyTray {
    fn id(&self) -> String {
        env!("CARGO_PKG_NAME").into()
    }
    fn icon_name(&self) -> String {
        if self.activated {
            "microphone-sensitivity-high-symbolic".into()
        } else {
            "microphone-sensitivity-muted-symbolic".into()
        }
    }
    
    fn title(&self) -> String {
        if self.activated { "Activated" } else { "Deactivated" }.into()
    }
    fn menu(&self) -> Vec<ksni::MenuItem<Self>> {
        use ksni::menu::*;
        vec![
            if self.hidden {
                StandardItem {
                    label: "Show".into(),
                    activate: Box::new(|tray: &mut MyTray| { tray.sender.emit(AppMsg::ShowWindow) }),
                    ..Default::default()
                }
            } else {
                StandardItem {
                    label: "Hide".into(),
                    activate: Box::new(|tray: &mut MyTray| { tray.sender.emit(AppMsg::HideWindow) }),
                    ..Default::default()
                }
            }.into(),
            StandardItem {
                label: "Exit".into(),
                activate: Box::new(|_| std::process::exit(0)),
                ..Default::default()
            }.into(),
        ]
    }
}