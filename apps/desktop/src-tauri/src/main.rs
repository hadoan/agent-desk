#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
#[cfg(windows)]
mod windows;
use contracts::responses::Reply;
use contracts::{Action, CommandRequest, Fault, FaultCode};
use tauri::{
    Manager,
    menu::{Menu, MenuItem},
    tray::TrayIconBuilder,
};

#[tauri::command]
async fn desk(window: tauri::WebviewWindow, ipc: tauri::ipc::Request<'_>) -> Result<Reply, Fault> {
    let url = window.url().map_err(|_| "origin")?;
    if window.label() != "main"
        || !(matches!(
            (url.scheme(), url.host_str()),
            ("http", Some("tauri.localhost")) | ("tauri", Some("localhost"))
        ) || (cfg!(debug_assertions)
            && url.origin().ascii_serialization() == "http://127.0.0.1:1420"))
    {
        return Err("unauthorized".into());
    }
    let tauri::ipc::InvokeBody::Json(body) = ipc.body() else {
        return Err(Fault::new(FaultCode::InvalidBody));
    };
    if !body.is_object() {
        return Err(Fault::new(FaultCode::InvalidBody));
    }
    let raw: contracts::Request =
        serde_json::from_value(body.clone()).map_err(|_| Fault::new(FaultCode::InvalidBody))?;
    let request = CommandRequest::try_from(raw)?;
    let action = request.command.action();
    match action {
        Action::Quit => {
            window.app_handle().exit(0);
            Ok(Reply::Quit(Box::new(())))
        }
        Action::DesktopSettings | Action::DesktopStartup | Action::DesktopShortcut => {
            #[cfg(windows)]
            return windows::handle(&window, &request.command);
            #[cfg(not(windows))]
            return Err("Windows only".into());
        }
        Action::WorkerStart | Action::WorkerStop => Err("use the worker CLI".into()),
        _ => window.state::<engine::Local>().submit(request).await,
    }
}
fn show(app: &tauri::AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.show();
        let _ = w.unminimize();
        let _ = w.set_focus();
    }
}
fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _, _| show(app)))
        .invoke_handler(tauri::generate_handler![desk])
        .setup(|app| {
            let service = tauri::async_runtime::block_on(engine::Local::open())
                .map_err(std::io::Error::other)?;
            app.manage(service.clone());
            #[cfg(windows)]
            windows::initialize(app.handle());
            #[cfg(windows)]
            {
                let device = service.clone();
                let handle = app.handle().clone();
                let exit = handle.clone();
                tauri::async_runtime::spawn(async move {
                    if device
                        .serve_desktop(
                            move |command| {
                                let window = handle
                                    .get_webview_window("main")
                                    .ok_or_else(|| Fault::new(FaultCode::DesktopUnavailable))?;
                                windows::handle(&window, &command)
                            },
                            move || exit.exit(0),
                        )
                        .await
                        .is_err()
                    {
                        eprintln!("Desktop controls unavailable to CLI clients");
                    }
                });
            }
            tauri::async_runtime::spawn(async move {
                loop {
                    service.tick_all().await;
                    tokio::time::sleep(std::time::Duration::from_secs(2)).await;
                }
            });
            let open = MenuItem::with_id(app, "open", "Open Agent Desk", true, None::<&str>)?;
            let quit = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&open, &quit])?;
            TrayIconBuilder::new()
                .icon(app.default_window_icon().unwrap().clone())
                .tooltip("Agent Desk by Corely")
                .menu(&menu)
                .on_menu_event(|app, event| match event.id().as_ref() {
                    "quit" => app.exit(0),
                    "open" => show(app),
                    _ => {}
                })
                .build(app)?;
            Ok(())
        })
        .on_window_event(|w, e| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = e {
                api.prevent_close();
                let _ = w.hide();
            }
        })
        .build(tauri::generate_context!())
        .expect("desktop initialization failed")
        .run(|_app, _event| {
            #[cfg(windows)]
            if matches!(_event, tauri::RunEvent::Exit) {
                windows::release(_app);
            }
        });
}
