use crate::event::{Event, Sender};
use anyhow::{Context, Result};
use mohp::config;
use notify::{RecommendedWatcher, RecursiveMode, Watcher};
use std::{
    fs::{File, TryLockError},
    path::Path,
};
use tracing::info;

pub struct Instance {
    _lock: File,
    _watch: RecommendedWatcher,
}

impl Instance {
    pub fn acquire(path: &Path, tx: Sender) -> Result<Option<Self>> {
        config::ensure_directory(path)?;
        let dir = path.parent().context("配置目录无效")?.canonicalize()?;
        let lock = File::options()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(dir.join("mohp.lock"))
            .context("无法打开进程锁")?;
        let mut watch =
            notify::recommended_watcher(move |result: notify::Result<notify::Event>| {
                if let Ok(event) = result
                    && event.kind.is_create()
                    && event.paths.iter().any(|path| {
                        path.file_name().is_some_and(|name| {
                            name.to_string_lossy().starts_with("show-settings-")
                        })
                    })
                {
                    let _ = tx.try_send(Event::Settings);
                }
            })?;
        watch.watch(&dir, RecursiveMode::NonRecursive)?;
        match lock.try_lock() {
            Ok(()) => Ok(Some(Self {
                _lock: lock,
                _watch: watch,
            })),
            Err(TryLockError::WouldBlock) => {
                drop(watch);
                let _signal = tempfile::Builder::new()
                    .prefix("show-settings-")
                    .tempfile_in(dir)?;
                info!("检测到已有实例，已请求打开设置");
                Ok(None)
            }
            Err(err) => Err(err.into()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[tokio::test]
    async fn another_launch_opens_existing_settings_and_lock_is_released() {
        let root = tempfile::tempdir().unwrap();
        let config = root.path().join("settings.toml");
        let (tx, rx) = async_channel::unbounded();
        let first = Instance::acquire(&config, tx.clone()).unwrap().unwrap();
        assert!(Instance::acquire(&config, tx.clone()).unwrap().is_none());
        let event = tokio::time::timeout(Duration::from_secs(3), rx.recv())
            .await
            .unwrap()
            .unwrap();
        assert!(matches!(event, Event::Settings));
        drop(first);
        assert!(Instance::acquire(&config, tx).unwrap().is_some());
    }
}
