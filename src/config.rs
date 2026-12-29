use crate::maimemo::Sid;
use anyhow::{Context, Result, ensure};
use directories::ProjectDirs;
use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
    time::Duration,
};
use tempfile::NamedTempFile;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub struct Timing {
    pub interval_secs: u32,
    pub hide_secs: u32,
}

impl Default for Timing {
    fn default() -> Self {
        Self {
            interval_secs: 120,
            hide_secs: 10,
        }
    }
}

impl Timing {
    pub fn validate(self) -> Result<Self> {
        ensure!(
            self.interval_secs > 0 && self.hide_secs > 0,
            "两个时间都需要大于 0 秒"
        );
        Ok(self)
    }

    pub fn interval(self) -> Duration {
        Duration::from_secs(self.interval_secs.into())
    }

    pub fn hide(self) -> Duration {
        Duration::from_secs(self.hide_secs.into())
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Transparency(u32);

impl Transparency {
    pub const MAX: u32 = 90;

    pub fn new(percent: u32) -> Result<Self> {
        ensure!(percent <= Self::MAX, "浮窗透明度应为 0% 到 {}%", Self::MAX);
        Ok(Self(percent))
    }

    pub fn percent(self) -> u32 {
        self.0
    }

    pub fn opacity(self) -> f32 {
        (100 - self.0) as f32 / 100.
    }
}

fn default_title() -> String {
    "MOHP".into()
}

pub fn single_line_title(text: &str) -> String {
    text.replace("\r\n", " ")
        .replace(['\n', '\r', '\t', '\u{2028}', '\u{2029}'], " ")
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Appearance {
    pub transparency: Transparency,
    pub dark_mode: bool,
    pub custom_title: String,
}

impl Default for Appearance {
    fn default() -> Self {
        Self {
            transparency: Transparency::default(),
            dark_mode: false,
            custom_title: default_title(),
        }
    }
}

#[derive(Clone, Default, PartialEq, Eq)]
pub struct Settings {
    pub sid: Option<Sid>,
    pub timing: Timing,
    pub appearance: Appearance,
}

#[derive(Serialize, Deserialize)]
struct FileSettings {
    #[serde(flatten)]
    timing: Timing,
    #[serde(default)]
    transparency_percent: u32,
    #[serde(default)]
    dark_mode: bool,
    #[serde(default = "default_title")]
    custom_title: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    sid: Option<String>,
}

pub fn path() -> Result<PathBuf> {
    let dirs = ProjectDirs::from("app", "mohp", "mohp").context("找不到用户配置目录")?;
    Ok(dirs.config_dir().join("settings.toml"))
}

pub fn ensure_directory(path: &Path) -> Result<()> {
    let directory = path.parent().context("配置文件路径无效")?;
    let mut builder = fs::DirBuilder::new();
    builder.recursive(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        builder.mode(0o700);
    }
    builder.create(directory).context("无法创建配置目录")
}

impl Settings {
    pub fn load(path: &Path) -> Result<Self> {
        let text = match fs::read_to_string(path) {
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                return Ok(Self::default());
            }
            other => other.context("读取配置文件失败")?,
        };
        let settings: FileSettings =
            toml::from_str(&text).map_err(|_| anyhow::anyhow!("配置文件格式错误，请重新设置"))?;
        Ok(Self {
            sid: settings.sid.map(decode_sid).transpose()?,
            timing: settings.timing.validate()?,
            appearance: Appearance {
                transparency: Transparency::new(settings.transparency_percent)?,
                dark_mode: settings.dark_mode,
                custom_title: single_line_title(&settings.custom_title),
            },
        })
    }

    pub fn save(&self, path: &Path) -> Result<()> {
        let settings = FileSettings {
            timing: self.timing.validate()?,
            transparency_percent: self.appearance.transparency.percent(),
            dark_mode: self.appearance.dark_mode,
            custom_title: single_line_title(&self.appearance.custom_title),
            sid: self.sid.as_ref().map(encode_sid).transpose()?,
        };
        ensure_directory(path)?;
        let mut file = NamedTempFile::new_in(path.parent().context("配置目录无效")?)
            .context("无法创建临时配置文件")?;
        let text = toml::to_string(&settings).map_err(|_| anyhow::anyhow!("配置格式无效"))?;
        file.write_all(text.as_bytes()).context("写入配置失败")?;
        file.as_file().sync_all().context("配置未成功写入磁盘")?;
        file.persist(path).context("更新配置文件失败")?;
        Ok(())
    }
}

#[cfg(not(windows))]
fn encode_sid(sid: &Sid) -> Result<String> {
    Ok(sid.expose().into())
}

#[cfg(not(windows))]
fn decode_sid(value: String) -> Result<Sid> {
    Ok(Sid::parse(&value)?)
}

#[cfg(windows)]
fn encode_sid(sid: &Sid) -> Result<String> {
    Ok(hex::encode(protect(
        sid.expose().as_bytes().to_vec(),
        true,
    )?))
}

#[cfg(windows)]
fn decode_sid(value: String) -> Result<Sid> {
    let sid = protect(hex::decode(value).context("SID 格式无效")?, false)?;
    Ok(Sid::parse(
        std::str::from_utf8(&sid).context("SID 编码无效")?,
    )?)
}

#[cfg(windows)]
fn protect(mut bytes: Vec<u8>, encode: bool) -> Result<Vec<u8>> {
    use std::ptr::{null, null_mut};
    use windows_sys::Win32::{Foundation::LocalFree, Security::Cryptography::*};
    let input = CRYPT_INTEGER_BLOB {
        cbData: u32::try_from(bytes.len())?,
        pbData: bytes.as_mut_ptr(),
    };
    let mut out = CRYPT_INTEGER_BLOB::default();
    unsafe {
        let success = if encode {
            CryptProtectData(
                &input,
                null(),
                null(),
                null(),
                null(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut out,
            )
        } else {
            CryptUnprotectData(
                &input,
                null_mut(),
                null(),
                null(),
                null(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut out,
            )
        };
        ensure!(
            success != 0 && !out.pbData.is_null(),
            "Windows 凭据保护操作失败"
        );
        let value = std::slice::from_raw_parts(out.pbData, out.cbData as usize).to_vec();
        LocalFree(out.pbData.cast());
        Ok(value)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn custom_title_defaults_for_old_settings_and_preserves_empty_and_long_titles() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("settings.toml");
        fs::write(&path, "interval_secs = 60\nhide_secs = 8\n").unwrap();
        let mut prefs = Settings::load(&path).unwrap();
        assert_eq!(prefs.appearance.custom_title, "MOHP");
        for title in [String::new(), "每天复习 📚".repeat(30)] {
            prefs.appearance.custom_title = title.clone();
            prefs.save(&path).unwrap();
            assert_eq!(
                Settings::load(&path).unwrap().appearance.custom_title,
                title
            );
        }
        assert_eq!(single_line_title("早安\r\n复习\t加油"), "早安 复习 加油");
    }

    #[test]
    fn transparency_defaults_to_opaque_and_survives_an_upgrade() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("settings.toml");
        fs::write(&path, "interval_secs = 60\nhide_secs = 8\n").unwrap();
        let mut prefs = Settings::load(&path).unwrap();
        assert_eq!(prefs.appearance.transparency.opacity(), 1.);
        prefs.appearance.transparency = Transparency::new(35).unwrap();
        prefs.save(&path).unwrap();
        let saved = Settings::load(&path).unwrap();
        assert_eq!(saved.timing, prefs.timing);
        assert_eq!(saved.appearance.transparency.opacity(), 0.65);
    }

    #[test]
    fn dark_mode_is_opt_in_and_preserves_existing_settings() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("settings.toml");
        fs::write(
            &path,
            "interval_secs = 73\nhide_secs = 12\ntransparency_percent = 31\n",
        )
        .unwrap();
        let mut prefs = Settings::load(&path).unwrap();
        assert!(!prefs.appearance.dark_mode);
        prefs.sid = Some(Sid::parse("t3st-sid").unwrap());
        for dark in [true, false] {
            prefs.appearance.dark_mode = dark;
            prefs.save(&path).unwrap();
            let saved = Settings::load(&path).unwrap();
            assert!(saved == prefs);
            assert_eq!(saved.appearance.transparency.percent(), 31);
        }
    }

    #[test]
    fn transparency_cannot_make_the_card_invisible() {
        assert_eq!(Transparency::new(90).unwrap().opacity(), 0.1);
        assert!(Transparency::new(91).is_err());
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("settings.toml");
        fs::write(
            &path,
            "interval_secs = 60\nhide_secs = 8\ntransparency_percent = 100\n",
        )
        .unwrap();
        assert!(Settings::load(&path).is_err());
    }

    #[test]
    fn replace_and_clear_settings() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("mohp/settings.toml");
        let mut prefs = Settings::load(&path).unwrap();
        assert_eq!(prefs.timing.interval_secs, 120);
        prefs.sid = Some(Sid::parse("t3st-sid").unwrap());
        prefs.timing.hide_secs = 4;
        prefs.save(&path).unwrap();
        assert!(Settings::load(&path).unwrap() == prefs);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(
                fs::metadata(&path).unwrap().permissions().mode() & 0o777,
                0o600
            );
        }
        prefs.sid = None;
        prefs.save(&path).unwrap();
        assert!(Settings::load(&path).unwrap() == prefs);
        assert!(!fs::read_to_string(path).unwrap().contains("t3st-sid"));
    }

    #[test]
    fn errors_do_not_print_credentials_or_clobber_preferences() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("settings.toml");
        fs::write(&path, "sid = \"secret").unwrap();
        let error = Settings::load(&path).err().unwrap();
        assert!(!format!("{error:?}").contains("secret"));
        let mut config = Settings::default();
        config.timing.interval_secs = 0;
        assert!(config.save(&path).is_err());
        assert_eq!(fs::read_to_string(path).unwrap(), "sid = \"secret");
    }
}
