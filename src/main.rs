#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod app;
mod event;
mod instance;
mod platform;
mod study;
mod tray;
mod ui;

use anyhow::Result;
use event::Event;
use gpui::{ActivationPolicy, App, QuitMode};
use platform::Desktop;
use std::time::Duration;
use tracing::info;
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};

fn main() -> Result<()> {
    let mut demo = false;
    let mut open_settings = false;
    for arg in std::env::args().skip(1) {
        match arg.as_str() {
            "--demo" => demo = true,
            "--settings" => open_settings = true,
            "-h" | "--help" => {
                println!(
                    "MOHP · 单词浮窗\n\n  mohp               启动托盘提醒\n  mohp --settings    打开设置页\n  mohp --demo        离线预览，不读写账号或配置"
                );
                return Ok(());
            }
            _ if cfg!(target_os = "macos") && arg.starts_with("-psn_") => {}
            _ => anyhow::bail!("不支持的参数，请使用 mohp --help 查看用法"),
        }
    }
    tracing_subscriber::registry()
        .with(tracing_subscriber::filter::filter_fn(|metadata| {
            metadata.target() == "mohp" || metadata.target().starts_with("mohp::")
        }))
        .with(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "mohp=info".into()),
        )
        .with(tracing_subscriber::fmt::layer().with_target(false))
        .init();

    let (tx, rx) = async_channel::unbounded();
    let _instance = if demo {
        None
    } else {
        let Some(instance) = instance::Instance::acquire(&mohp::config::path()?, tx.clone())?
        else {
            return Ok(());
        };
        Some(instance)
    };
    let (desktop, application) = Desktop::init()?;
    info!(桌面 = ?desktop, 演示模式 = demo, "启动单词浮窗");
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .thread_name("mohp-io")
        .build()?;
    let controller = app::Controller::new(desktop, runtime.handle().clone(), tx.clone(), demo)?;
    let application = application.with_quit_mode(QuitMode::Explicit);
    let reopen = tx.clone();
    application.on_reopen(move |_| {
        let _ = reopen.try_send(Event::Settings);
    });
    application.run(move |cx: &mut App| {
        cx.set_activation_policy(ActivationPolicy::Accessory);
        #[cfg(target_os = "linux")]
        ui::font::init(cx);
        cx.on_window_closed(move |_, id| {
            let _ = tx.try_send(Event::Closed(id));
        })
        .detach();
        cx.spawn(async move |cx| controller.run(open_settings, rx, cx).await)
            .detach();
    });
    runtime.shutdown_timeout(Duration::from_secs(2));
    Ok(())
}
