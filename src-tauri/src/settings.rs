use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::str::FromStr;

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager, Runtime};

/// 状态栏样式。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum TrayStyle {
    #[default]
    Full,
    Compact,
}

impl FromStr for TrayStyle {
    type Err = String;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value {
            "full" => Ok(Self::Full),
            "compact" => Ok(Self::Compact),
            _ => Err(format!("无效的状态栏样式: {value}")),
        }
    }
}

/// 每周的第一天。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum WeekStart {
    #[default]
    Monday,
    Sunday,
}

impl FromStr for WeekStart {
    type Err = String;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value {
            "monday" => Ok(Self::Monday),
            "sunday" => Ok(Self::Sunday),
            _ => Err(format!("无效的每周起始日: {value}")),
        }
    }
}

/// 持久化设置。字段与 JSON 中的 snake_case 名称一致。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Settings {
    pub tray_style: TrayStyle,
    pub week_start: WeekStart,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            tray_style: TrayStyle::Full,
            week_start: WeekStart::Monday,
        }
    }
}

/// 反序列化用的宽容结构：缺失字段取默认值，未知字段（例如旧版的
/// `tray_icon`）会被 serde 自动忽略；已知字段取值非法时仍返回错误。
#[derive(Deserialize)]
struct RawSettings {
    #[serde(default)]
    tray_style: Option<TrayStyle>,
    #[serde(default)]
    week_start: Option<WeekStart>,
}

impl Settings {
    /// 解析设置 JSON。调用方负责在返回 `Err` 时回退到默认值。
    pub fn from_json_str(json: &str) -> Result<Self, serde_json::Error> {
        let raw: RawSettings = serde_json::from_str(json)?;
        Ok(Self {
            tray_style: raw.tray_style.unwrap_or_default(),
            week_start: raw.week_start.unwrap_or_default(),
        })
    }

    /// 读取设置；文件不存在、无法读取或内容非法时静默回退默认值。
    pub fn load_from_path(path: &Path) -> Self {
        fs::read_to_string(path)
            .ok()
            .and_then(|contents| Self::from_json_str(&contents).ok())
            .unwrap_or_default()
    }

    /// 从应用数据目录读取设置。
    pub fn load<R: Runtime>(app: &AppHandle<R>) -> Self {
        settings_path(app)
            .map(|path| Self::load_from_path(&path))
            .unwrap_or_default()
    }

    /// 原子写盘：先写同目录临时文件并同步，再重命名覆盖正式文件。
    pub fn save_to_path(&self, path: &Path) -> Result<(), String> {
        let directory = path
            .parent()
            .ok_or_else(|| "设置文件路径无效".to_string())?;
        fs::create_dir_all(directory).map_err(|error| format!("创建设置目录失败: {error}"))?;

        let json =
            serde_json::to_vec(self).map_err(|error| format!("序列化设置失败: {error}"))?;
        let temporary = path.with_extension("json.tmp");

        let write_result = (|| -> std::io::Result<()> {
            let mut file = fs::File::create(&temporary)?;
            file.write_all(&json)?;
            file.sync_all()?;
            fs::rename(&temporary, path)
        })();

        if let Err(error) = write_result {
            let _ = fs::remove_file(&temporary);
            return Err(format!("写入设置失败: {error}"));
        }

        Ok(())
    }

    /// 保存到应用数据目录。
    pub fn save<R: Runtime>(&self, app: &AppHandle<R>) -> Result<(), String> {
        let path = settings_path(app).ok_or_else(|| "无法定位应用数据目录".to_string())?;
        self.save_to_path(&path)
    }
}

fn settings_path<R: Runtime>(app: &AppHandle<R>) -> Option<PathBuf> {
    app.path()
        .app_data_dir()
        .ok()
        .map(|directory| directory.join("settings.json"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_and_serialization_match_contract() {
        let defaults = Settings::default();
        assert_eq!(defaults.tray_style, TrayStyle::Full);
        assert_eq!(defaults.week_start, WeekStart::Monday);

        let custom = Settings {
            tray_style: TrayStyle::Compact,
            week_start: WeekStart::Sunday,
        };
        assert_eq!(
            serde_json::to_string(&custom).unwrap(),
            r#"{"tray_style":"compact","week_start":"sunday"}"#
        );
    }

    #[test]
    fn partial_and_unknown_fields_are_tolerated() {
        let empty = Settings::from_json_str("{}").unwrap();
        assert_eq!(empty, Settings::default());

        let sunday = Settings::from_json_str(r#"{"week_start":"sunday"}"#).unwrap();
        assert_eq!(sunday.tray_style, TrayStyle::Full);
        assert_eq!(sunday.week_start, WeekStart::Sunday);

        let compact =
            Settings::from_json_str(r#"{"future":1,"tray_style":"compact"}"#).unwrap();
        assert_eq!(compact.tray_style, TrayStyle::Compact);
        assert_eq!(compact.week_start, WeekStart::Monday);
    }

    #[test]
    fn invalid_known_values_are_rejected() {
        assert!(Settings::from_json_str(r#"{"tray_style":"dog"}"#).is_err());
        assert!(Settings::from_json_str(r#"{"week_start":"friday"}"#).is_err());
        assert!(Settings::from_json_str("not json").is_err());
    }

    #[test]
    fn legacy_unknown_field_is_ignored() {
        let settings =
            Settings::from_json_str(r#"{"tray_icon":"date","week_start":"sunday"}"#).unwrap();
        assert_eq!(settings.tray_style, TrayStyle::Full);
        assert_eq!(settings.week_start, WeekStart::Sunday);
    }
}
