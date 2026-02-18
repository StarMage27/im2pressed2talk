use std::{cell::{RefCell}, rc::Rc, str::FromStr, time::Duration};

use ashpd::{ActivationToken, AppID, WindowIdentifier, desktop::{Session, global_shortcuts::{GlobalShortcuts, NewShortcut}}, register_host_app};
use anyhow::{anyhow};
use futures_lite::{StreamExt};
use gtk4::{Window, glib, prelude::WidgetExt};
use relm4::Sender;

use crate::AppMsg;

const APP_ID: &str = "starmage27.im2pressed2talk";

struct Debouncer {
    source_id: Rc<RefCell<Option<glib::SourceId>>>,
}

impl Debouncer {
    fn new() -> Self {
        Self { source_id: Rc::new(RefCell::new(None)) }
    }

    fn run<F: Fn() + 'static>(&self, timeout: std::time::Duration, f: F) {
        let source = self.source_id.take();
        match source {
            Some(source) => {
                source.remove();
            }
            None => {}
        }

        let source_id = glib::timeout_add_local(timeout, {
            let source = self.source_id.clone();
            move || {
                f();
                source.replace(None);
                glib::ControlFlow::Break
            }
        });

        self.source_id.replace(Some(source_id));
    }
}

#[derive(Debug)]
pub struct ShortcutsState<'a> {
    global_shortcuts: GlobalShortcuts<'a>,
    session: Session<'a, GlobalShortcuts<'a>>,
    identifier: WindowIdentifier,
    activation_token: ActivationToken,
}

impl<'a> ShortcutsState<'a> {
    pub async fn configure(&self) -> Result<(), ashpd::Error> {
        self.global_shortcuts.configure_shortcuts(
            &self.session,
            Some(&self.identifier),
            self.activation_token.clone()
        ).await?;
        
        Ok(())
    }
}

pub async fn setup_global_shortcuts<'a>(window: Window, sender: Sender<AppMsg>) -> Result<ShortcutsState<'a>, anyhow::Error> {
    let app_id = AppID::from_str(APP_ID)?;
    register_host_app(app_id).await?;
    
    let global_shortcuts = GlobalShortcuts::new().await?;
    let session = global_shortcuts.create_session().await?;

    
    let activation_token = ActivationToken::from_window(&window)
        .ok_or(anyhow!("Failed to get activation token"))?;
    let native = window.native().ok_or(anyhow!("Failed to get Native Window"))?;
    let identifier = WindowIdentifier::from_native(&native).await
        .ok_or(anyhow!("Failed to get WindowIdentifier"))?;

    let shortcuts = vec![
        NewShortcut::new("push-to-talk", "Push to Talk")
    ];
    let request = global_shortcuts
        .bind_shortcuts(&session, &shortcuts, Some(&identifier)).await?;

    let _bound_shortcuts = request.response()?;
    // log::debug!("Bound shortcuts: {:?}", bound_shortcuts.shortcuts());
    // log::debug!("Shortcuts registered: {:?}", global_shortcuts.list_shortcuts(&session).await?);
    
    let mut activated_stream = global_shortcuts.receive_activated().await?;
    let mut deactivated_stream = global_shortcuts.receive_deactivated().await?;

    glib::MainContext::default().spawn_local({
        let sender = sender.clone();
        let debouncer = Debouncer::new();
        async move {
            while let Some(_event) = activated_stream.next().await {
                sender.emit(AppMsg::Activate);
                let sender = sender.clone();
                debouncer.run(Duration::from_secs(1), move || {
                    sender.emit(AppMsg::Deactivate);
                });
            }
        }
    });

    glib::MainContext::default().spawn_local({
        let sender = sender.clone();
        async move {
            while let Some(_event) = deactivated_stream.next().await {
                sender.emit(AppMsg::Deactivate);
            }
        }
    });

    Ok(ShortcutsState{
        global_shortcuts: global_shortcuts,
        session: session,
        identifier: identifier,
        activation_token,
    })
}