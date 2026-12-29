use crate::{
    event::{Event, Sender},
    platform::{self, Desktop},
    study,
    tray::Tray,
    ui::{Popup, SettingsView},
};
use anyhow::Result;
use async_channel::Receiver;
use chrono::{Local, NaiveDate};
use futures_util::future::{Either, select};
use gpui::{
    AnyWindowHandle, AppContext, AsyncApp, Bounds, TitlebarOptions, WindowBounds, WindowHandle,
    WindowOptions, px, size,
};
use mohp::{
    config::{self, Appearance, Settings, Timing},
    maimemo::{Current, Progress, Study, StudyError, StudyEvent},
    scheduler::{Phase, Schedule},
};
use std::{
    path::PathBuf,
    time::{Duration, Instant},
};
use tokio::runtime::Handle;
use tracing::{debug, error, info, warn};

pub struct Controller {
    desktop: Desktop,
    tx: Sender,
    runtime: Handle,
    config_path: Option<PathBuf>,
    settings: Settings,
    schedule: Schedule,
    popup: Option<WindowHandle<Popup>>,
    editor: Option<WindowHandle<SettingsView>>,
    study: Option<Study>,
    tray: Option<Tray>,
    day: NaiveDate,
    last_progress: Option<Progress>,
    notice: Option<String>,
    paused: bool,
    done: bool,
    preview: Option<Appearance>,
    blocked: Option<StudyError>,
    failures: u32,
    quitting: bool,
}

impl Controller {
    pub fn new(desktop: Desktop, runtime: Handle, tx: Sender, demo: bool) -> Result<Self> {
        let config_path = if demo { None } else { Some(config::path()?) };
        let mut notice = None;
        let settings = match config_path
            .as_ref()
            .map(|path| Settings::load(path))
            .transpose()
        {
            Ok(Some(value)) => value,
            Ok(None) => Settings {
                timing: Timing {
                    interval_secs: 8,
                    hide_secs: 10,
                },
                ..Settings::default()
            },
            Err(err) => {
                warn!(错误 = %err, "加载设置失败");
                notice = Some(err.to_string());
                Settings::default()
            }
        };
        Ok(Self {
            desktop,
            runtime,
            tx,
            config_path,
            schedule: Schedule::new(settings.timing, Instant::now()),
            settings,
            notice,
            popup: None,
            editor: None,
            study: None,
            tray: None,
            day: Local::now().date_naive(),
            last_progress: None,
            paused: false,
            done: false,
            preview: None,
            blocked: None,
            failures: 0,
            quitting: false,
        })
    }

    fn demo(&self) -> bool {
        self.config_path.is_none()
    }

    fn auto_show(&self) -> bool {
        !self.paused
            && !self.done
            && self.blocked.is_none()
            && self.editor.is_none()
            && (self.demo() || self.settings.sid.is_some())
    }

    fn status(&self) -> String {
        if self.quitting {
            return "正在完成提交…".into();
        }
        if self.schedule.phase() == Phase::Submitting {
            return "正在提交反馈…".into();
        }
        if let Some(notice) = &self.notice {
            return notice.clone();
        }
        if self.demo() {
            return "离线演示 · 不提交反馈".into();
        }
        if self.settings.sid.is_none() {
            return "请在设置中登录".into();
        }
        if self.done {
            return "今日学习已完成".into();
        }
        if self.schedule.phase() == Phase::Loading {
            return "正在同步学习进度…".into();
        }
        match self.last_progress {
            Some(p) => format!("今日进度   {} / {}", p.finished, p.total),
            None => "等待下次提醒".into(),
        }
    }

    pub async fn run(mut self, open_settings: bool, rx: Receiver<Event>, cx: &mut AsyncApp) {
        match Tray::new(self.tx.clone()) {
            Ok(tray) => self.tray = Some(tray),
            Err(err) => warn!(错误 = %err, "无法创建系统托盘，将保留设置入口"),
        }
        if open_settings || (!self.demo() && (self.settings.sid.is_none() || self.tray.is_none())) {
            self.open_settings(cx).await;
        }
        let mut last_status = None;
        loop {
            if self.quitting && self.schedule.phase() != Phase::Submitting {
                self.close_popup(cx);
                if let Some(study) = self.study.take() {
                    study.shutdown().await;
                }
                info!("退出单词浮窗");
                cx.update(|cx| cx.quit());
                return;
            }
            let today = Local::now().date_naive();
            if today != self.day && self.schedule.phase() != Phase::Submitting {
                self.day = today;
                self.study = None;
                self.dismiss(cx);
                self.done = false;
                self.last_progress = None;
                self.schedule.defer(Instant::now(), Duration::ZERO);
                info!("日期已变化，重新获取学习计划");
            }

            let state = (self.status(), self.paused);
            if last_status.as_ref() != Some(&state) {
                if let Some(tray) = &self.tray {
                    tray.update(&state.0, state.1);
                }
                last_status = Some(state);
            }
            let now = Instant::now();
            let deadline = self.schedule.deadline(self.auto_show());
            let wait = deadline.map_or(Duration::from_secs(30), |time| {
                time.saturating_duration_since(now)
                    .min(Duration::from_secs(30))
            });
            let timeout = cx.background_executor().timer(wait);
            let receive = std::pin::pin!(rx.recv());
            match select(receive, std::pin::pin!(timeout)).await {
                Either::Left((Ok(event), _)) => self.handle(event, cx).await,
                Either::Left((Err(_), _)) => return,
                Either::Right(_) => {
                    if deadline.is_some_and(|d| Instant::now() >= d) {
                        match self.schedule.phase() {
                            Phase::Idle => self.fetch(None),
                            Phase::Visible => {
                                debug!("鼠标未停留，浮窗超时关闭");
                                self.dismiss(cx);
                            }
                            _ => {}
                        }
                    }
                }
            }
        }
    }

    fn fetch(&mut self, preview: Option<Appearance>) {
        let Some(ticket) = self.schedule.begin() else {
            return;
        };
        self.preview = preview.or_else(|| self.demo().then(|| self.settings.appearance.clone()));
        if self.preview.is_some() {
            let _ = self.tx.try_send(Event::Study(StudyEvent::Loaded(
                ticket,
                Ok(study::preview()),
            )));
        } else if let Some(sid) = &self.settings.sid {
            self.notice = None;
            let worker = self.study.get_or_insert_with(|| {
                let tx = self.tx.clone();
                Study::start(&self.runtime, sid.clone(), move |event| {
                    let _ = tx.try_send(Event::Study(event));
                })
            });
            if !worker.show(ticket) {
                self.schedule.dismiss(Instant::now());
                self.problem(StudyError::Offline, false);
            }
        } else {
            self.schedule.dismiss(Instant::now());
        }
    }

    fn close_popup(&mut self, cx: &mut AsyncApp) {
        if let Some(handle) = self.popup.take() {
            let _ = handle.update(cx, |_, window, _| window.remove_window());
        }
    }

    fn dismiss(&mut self, cx: &mut AsyncApp) {
        self.close_popup(cx);
        if self.preview.is_none()
            && self.schedule.phase() == Phase::Visible
            && let Some(study) = &self.study
        {
            study.hide(self.schedule.ticket());
        }
        if self.schedule.phase() != Phase::Submitting
            && (self.paused || self.done || self.editor.is_some())
        {
            self.study = None;
        }
        self.schedule.timing = self.settings.timing;
        self.schedule.dismiss(Instant::now());
        self.preview = None;
    }

    fn problem(&mut self, err: StudyError, uncertain: bool) {
        self.study = None;
        warn!(错误 = %err, 提交待核实 = uncertain, "学习会话已停止");
        self.notice = Some(if uncertain {
            "提交未确认，将重新同步进度".into()
        } else {
            err.to_string()
        });
        self.blocked = matches!(
            err,
            StudyError::BadSid | StudyError::Unauthorized | StudyError::Forbidden
        )
        .then_some(err);
        self.failures = (self.failures + 1).min(6);
        let delay = if err == StudyError::RateLimited {
            120
        } else {
            5_u64 << self.failures
        };
        self.schedule.defer(
            Instant::now(),
            self.settings
                .timing
                .interval()
                .max(Duration::from_secs(delay)),
        );
    }

    fn sync_progress(&mut self, current: &Current) {
        self.failures = 0;
        self.notice = None;
        self.blocked = None;
        self.last_progress = current.progress;
        self.done = current.card.is_none();
        if self.done {
            self.study = None;
            info!("今日学习已完成，暂停自动提醒");
        }
    }

    async fn loaded(&mut self, ticket: u64, current: Current, cx: &mut AsyncApp) {
        if self.preview.is_none() {
            self.sync_progress(&current);
        }
        let Some(word) = current.card else {
            self.dismiss(cx);
            return;
        };
        let options = cx.update(|cx| self.desktop.popup_options(cx, Popup::dimensions()));
        let tx = self.tx.clone();
        let preview = self.preview.is_some();
        let appearance = self
            .preview
            .as_ref()
            .unwrap_or(&self.settings.appearance)
            .clone();
        let transparency = appearance.transparency.percent();
        let dark_mode = appearance.dark_mode;
        let result = cx
            .open_window(options, move |window, cx| {
                platform::prepare_popup(window);
                cx.new(|_| Popup::new(ticket, tx, word, current.progress, preview, appearance))
            })
            .await;
        match result {
            Ok(handle) => {
                self.popup = Some(handle);
                self.schedule.shown(ticket, Instant::now());
                info!(
                    预览 = preview,
                    透明度百分比 = transparency,
                    深色模式 = dark_mode,
                    "已显示单词浮窗"
                );
            }
            Err(err) => {
                error!(错误 = %err, "无法显示浮窗");
                self.dismiss(cx);
                self.notice = Some("无法显示浮窗，请检查桌面环境".into());
            }
        }
    }

    async fn open_settings(&mut self, cx: &mut AsyncApp) {
        if let Some(handle) = self.editor
            && handle
                .update(cx, |_, window, _| window.activate_window())
                .is_ok()
        {
            return;
        }
        self.dismiss(cx);
        if self.schedule.phase() != Phase::Submitting {
            self.study = None;
        }
        let demo = self.demo();
        let dimensions = size(px(462.), SettingsView::height(demo));
        let bounds = cx.update(|cx| Bounds::centered(None, dimensions, cx));
        let options = WindowOptions {
            app_id: Some("mohp.settings".into()),
            #[cfg(target_os = "linux")]
            icon: image::RgbaImage::from_raw(48, 48, crate::ui::ICON_RGBA.to_vec())
                .map(std::sync::Arc::new),
            titlebar: Some(TitlebarOptions {
                title: Some("MOHP · 设置".into()),
                ..Default::default()
            }),
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            window_min_size: Some(dimensions),
            is_resizable: false,
            ..Default::default()
        };
        let tx = self.tx.clone();
        let handle = self.runtime.clone();
        let settings = self.settings.clone();
        let notice = self.notice.clone();
        match cx
            .open_window(options, move |window, cx| {
                cx.new(|cx| {
                    let mut editor = SettingsView::new(&settings, tx, handle, demo, window, cx);
                    if let Some(notice) = notice {
                        editor.error(notice, cx);
                    }
                    editor
                })
            })
            .await
        {
            Ok(window) => {
                self.editor = Some(window);
                cx.update(|cx| cx.activate(true));
                debug!("已打开设置");
            }
            Err(err) => {
                error!(错误 = %err, "无法打开设置");
                if self.tray.is_none() {
                    self.quitting = true;
                }
            }
        }
    }

    fn save(&mut self, settings: Settings, cx: &mut AsyncApp) {
        let Some(handle) = self.editor else {
            return;
        };
        if self.schedule.phase() == Phase::Submitting {
            let _ = handle.update(cx, |view, _, cx| {
                view.error("反馈提交中，请稍后保存".into(), cx)
            });
            return;
        }
        if let Some(path) = &self.config_path
            && let Err(error) = settings.save(path)
        {
            error!(错误 = %error, "保存设置失败");
            let _ = handle.update(cx, |view, _, cx| view.error(error.to_string(), cx));
            return;
        }
        let changed = self.settings.sid != settings.sid;
        if changed {
            self.study = None;
            self.last_progress = None;
            self.done = false;
        }
        info!(
            间隔秒 = settings.timing.interval_secs,
            隐藏秒 = settings.timing.hide_secs,
            透明度百分比 = settings.appearance.transparency.percent(),
            深色模式 = settings.appearance.dark_mode,
            "设置已更新"
        );
        self.settings = settings;
        self.notice = None;
        let retry = self.blocked.take().is_some();
        self.failures = 0;
        self.dismiss(cx);
        if changed || retry {
            self.schedule.defer(Instant::now(), Duration::ZERO);
        }
        let _ = handle.update(cx, |_, window, _| window.remove_window());
        self.editor = None;
    }

    async fn handle(&mut self, event: Event, cx: &mut AsyncApp) {
        let now = Instant::now();
        match event {
            Event::Quit => self.quitting = true,
            Event::Settings => self.open_settings(cx).await,
            Event::Saved(settings) => self.save(settings, cx),
            Event::Preview(timing, appearance) if self.schedule.phase() != Phase::Submitting => {
                self.dismiss(cx);
                self.schedule.timing = timing;
                self.fetch(Some(appearance));
            }
            Event::PreviewAppearance(value) if self.preview.is_some() => {
                self.preview = Some(value.clone());
                if let Some(handle) = self.popup {
                    let _ = handle.update(cx, |popup, _, cx| popup.set_appearance(value, cx));
                }
            }
            Event::Show => {
                let login_required = matches!(
                    self.blocked,
                    Some(StudyError::BadSid | StudyError::Unauthorized)
                );
                if !self.demo() && (self.settings.sid.is_none() || login_required) {
                    self.open_settings(cx).await;
                } else if self.editor.is_none() {
                    self.fetch(None);
                }
            }
            Event::TogglePause => {
                self.paused = !self.paused;
                self.dismiss(cx);
                info!(暂停 = self.paused, "已调整自动提醒状态");
            }
            Event::Closed(id) => {
                if self
                    .popup
                    .is_some_and(|h| AnyWindowHandle::from(h).window_id() == id)
                {
                    self.popup = None;
                    self.dismiss(cx);
                }
                if self
                    .editor
                    .is_some_and(|h| AnyWindowHandle::from(h).window_id() == id)
                {
                    self.editor = None;
                    self.dismiss(cx);
                    if self.tray.is_none() {
                        self.quitting = true;
                    }
                }
            }
            Event::Study(StudyEvent::Loaded(id, result))
                if self.schedule.matches(id, Phase::Loading) =>
            {
                match result {
                    Ok(current) => self.loaded(id, current, cx).await,
                    Err(error) => {
                        self.dismiss(cx);
                        self.problem(error, false);
                    }
                }
            }
            Event::Study(StudyEvent::Lost(id, err))
                if self.schedule.ticket() == id && self.study.is_some() =>
            {
                if self.schedule.phase() == Phase::Visible || self.schedule.acknowledge(id) {
                    self.dismiss(cx);
                }
                self.last_progress = None;
                if err.connection_lost() || err == StudyError::Changed {
                    warn!(错误 = %err, "学习连接或当前词已失效，将重新同步");
                    self.notice = Some(format!("{err}，等待重新同步"));
                } else {
                    self.problem(err, false);
                }
            }
            Event::Study(StudyEvent::Synced(id, current))
                if self.schedule.matches(id, Phase::Idle) && self.study.is_some() =>
            {
                self.sync_progress(&current);
            }
            Event::Hover(id, inside) => self.schedule.hover(id, inside, now),
            Event::Reveal(id) => self.schedule.reveal(id, now),
            Event::Dismiss(id) if self.schedule.matches(id, Phase::Visible) => self.dismiss(cx),
            Event::Rate(id, rating) => {
                if self.day != Local::now().date_naive() {
                    return;
                }
                let Some(answer) = self.schedule.answer(id, rating, now) else {
                    return;
                };
                self.close_popup(cx);
                if self.preview.take().is_some() {
                    self.schedule.acknowledge(id);
                    self.schedule.timing = self.settings.timing;
                    info!(反馈 = rating.label(), "预览已关闭，未提交学习记录");
                } else if !self
                    .study
                    .as_ref()
                    .is_some_and(|study| study.submit(id, answer))
                {
                    self.schedule.acknowledge(id);
                    self.problem(StudyError::Offline, false);
                }
            }
            Event::Study(StudyEvent::Submitted(id, result)) if self.schedule.acknowledge(id) => {
                if self.paused || self.editor.is_some() {
                    self.study = None;
                }
                match result {
                    Ok(Some(next)) => self.sync_progress(&next),
                    Ok(None) => self.last_progress = None,
                    Err(err) => {
                        self.problem(err, err.connection_lost() || err == StudyError::Protocol)
                    }
                }
            }
            _ => {}
        }
    }
}
