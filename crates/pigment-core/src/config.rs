// cnofi
use std::fs;
use std::path::{Path, PathBuf};

use serde::Serialize as _;
use serde_json::Value;

/// Suffix appended to the config path for the pre-overwrite backup.
const BACKUP_SUFFIX: &str = ".pigment.bak";

/// one shot copy of sobers config from b4 pigment ever wrote it. never overwritten
const ORIGINAL_SUFFIX: &str = ".pigment.orig";

/// Errors from loading, editing, or saving the Sober config.
#[derive(Debug, thiserror::Error)]
pub enum ConfigError {
    #[error("reading config at {path}: {source}")]
    Read {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },

    #[error("writing config at {path}: {source}")]
    Write {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },

    #[error("config is not valid JSONC: {0}")]
    Parse(String),

    /// The top-level JSON value was not an object (`{ ... }`).
    #[error("config root is not a JSON object")]
    NotAnObject,

    /// A serialized document failed to re-parse — refused to write it.
    /// This is the guard against ever handing Sober a corrupt file.
    #[error("internal: refusing to write config that does not re-parse: {0}")]
    WouldCorrupt(String),

    #[error("no backup found at {0}")]
    NoBackup(PathBuf),
}

impl ConfigError {
    /// Whether the configuration file does not exist.
    pub fn is_missing(&self) -> bool {
        matches!(self, Self::Read { source, .. } if source.kind() == std::io::ErrorKind::NotFound)
    }
}

// All in memmory
#[derive(Debug, Clone)]
pub struct Config {
    preamble: String,
    root: Value,
}

impl Config {
    pub fn parse(text: &str) -> Result<Self, ConfigError> {
        let preamble = extract_preamble(text);

        // jsonc parser understands strings
        let root = jsonc_parser::parse_to_serde_value::<Value>(text, &Default::default())
            .map_err(|e| ConfigError::Parse(e.to_string()))?;

        if !root.is_object() {
            return Err(ConfigError::NotAnObject);
        }
        Ok(Self { preamble, root })
    }
    pub fn load(path: impl AsRef<Path>) -> Result<Self, ConfigError> {
        let path = path.as_ref();
        let text = fs::read_to_string(path).map_err(|source| ConfigError::Read {
            path: path.to_path_buf(),
            source,
        })?;
        Self::parse(&text)
    }

    fn object(&self) -> &serde_json::Map<String, Value> {
        // Invariant established in `parse`.
        self.root.as_object().expect("root is always an object")
    }

    fn object_mut(&mut self) -> &mut serde_json::Map<String, Value> {
        self.root.as_object_mut().expect("root is always an object")
    }

    pub fn get(&self, key: &str) -> Option<&Value> {
        self.object().get(key)
    }

    pub fn set(&mut self, key: impl Into<String>, value: impl Into<Value>) {
        self.object_mut().insert(key.into(), value.into());
    }

    pub fn remove(&mut self, key: &str) -> Option<Value> {
        self.object_mut().remove(key)
    }

    pub fn get_bool(&self, key: &str) -> Option<bool> {
        self.get(key).and_then(Value::as_bool)
    }

    pub fn set_bool(&mut self, key: impl Into<String>, value: bool) {
        self.set(key, value);
    }

    /// Replace the entire `fflags` map.
    pub fn set_fflags(&mut self, flags: serde_json::Map<String, Value>) {
        self.set("fflags", Value::Object(flags));
    }

    pub fn fflags(&self) -> Option<&serde_json::Map<String, Value>> {
        self.get("fflags").and_then(Value::as_object)
    }

    pub fn keys(&self) -> impl Iterator<Item = &str> {
        self.object().keys().map(String::as_str)
    }

    ///preserved comment header, then the object pretty-printed with 4-space indent and sorted keys, then a trailing newline.
    pub fn to_pretty_string(&self) -> String {
        let mut buf = Vec::new();
        // 4 space indent matches Sober; serde_json default is 2.
        let formatter = serde_json::ser::PrettyFormatter::with_indent(b"    ");
        let mut ser = serde_json::Serializer::with_formatter(&mut buf, formatter);
        self.root
            .serialize(&mut ser)
            .expect("serializing a Value to a Vec cannot fail");
        let body = String::from_utf8(buf).expect("serde_json emits valid UTF-8");

        let mut out = String::new();
        if !self.preamble.is_empty() {
            out.push_str(&self.preamble);
            out.push('\n');
        }
        out.push_str(&body);
        out.push('\n');
        out
    }

    /// Atomically write the config to path, backing up any existing file first.
    /// Sequence, chosen so no failure can leave Sober with an unlaunchable file:
    /// 1. Serialize, then reparse the result. If it isn't valid JSON, abort
    ///    before touching disk ([`ConfigError::WouldCorrupt`]).
    /// 2. Snapshot the existing file to <path>.pigment.bak
    /// 3. Write to a temp file in the same directory, fsync it, then rename
    ///    it over the target — an atomic replace on a single filesystem.
    pub fn save(&self, path: impl AsRef<Path>) -> Result<(), ConfigError> {
        let path = path.as_ref();
        let rendered = self.to_pretty_string();

        if let Err(e) = serde_json::from_str::<Value>(strip_preamble(&rendered)) {
            return Err(ConfigError::WouldCorrupt(e.to_string()));
        }

        let dir = path.parent().unwrap_or_else(|| Path::new("."));
        fs::create_dir_all(dir).map_err(|source| ConfigError::Write {
            path: dir.to_path_buf(),
            source,
        })?;

        if path.exists() {
            //the .bak only ever holds the previous write, so keep a forever copy of the og too
            let original = original_path(path);
            if !original.exists() {
                fs::copy(path, &original).map_err(|source| ConfigError::Write {
                    path: original,
                    source,
                })?;
            }
            let backup = backup_path(path);
            fs::copy(path, &backup).map_err(|source| ConfigError::Write {
                path: backup,
                source,
            })?;
        }

        crate::util::write_atomic(path, rendered.as_bytes()).map_err(|source| ConfigError::Write {
            path: path.to_path_buf(),
            source,
        })
    }

    pub fn restore_backup(path: impl AsRef<Path>) -> Result<(), ConfigError> {
        let path = path.as_ref();
        let backup = backup_path(path);
        if !backup.exists() {
            return Err(ConfigError::NoBackup(backup));
        }
        fs::copy(&backup, path).map_err(|source| ConfigError::Write {
            path: path.to_path_buf(),
            source,
        })?;
        Ok(())
    }
}

impl Config {
    /// put back sobers config exactly as it was b4 pigment first touched it
    pub fn restore_original(path: impl AsRef<Path>) -> Result<(), ConfigError> {
        let path = path.as_ref();
        let original = original_path(path);
        if !original.exists() {
            return Err(ConfigError::NoBackup(original));
        }
        //validate first, restoring a corrupt file would brick sober (sober#1519)
        let text = fs::read_to_string(&original).map_err(|source| ConfigError::Read {
            path: original.clone(),
            source,
        })?;
        Config::parse(&text)?;
        crate::util::write_atomic(path, text.as_bytes()).map_err(|source| ConfigError::Write {
            path: path.to_path_buf(),
            source,
        })
    }

    /// whether theres an og copy to restore
    pub fn has_original(path: impl AsRef<Path>) -> bool {
        original_path(path.as_ref()).exists()
    }
}

fn original_path(path: &Path) -> PathBuf {
    let mut s = path.as_os_str().to_os_string();
    s.push(ORIGINAL_SUFFIX);
    PathBuf::from(s)
}

/// path of the backup file for a given config path.
fn backup_path(path: &Path) -> PathBuf {
    let mut s = path.as_os_str().to_os_string();
    s.push(BACKUP_SUFFIX);
    PathBuf::from(s)
}

fn extract_preamble(text: &str) -> String {
    let mut lines = Vec::new();
    for line in text.lines() {
        let trimmed = line.trim_start();
        if trimmed.starts_with("//") || trimmed.is_empty() {
            lines.push(line);
        } else {
            break;
        }
    }
    // drop trailing blank lines from the captured block so we control spacing.
    while lines.last().map(|l| l.trim().is_empty()).unwrap_or(false) {
        lines.pop();
    }
    lines.join("\n")
}

/// skip the leading `//` + blank lines. used to cut at the first `{` which broke the
/// second sober put a brace in its comment header
fn strip_preamble(text: &str) -> &str {
    let mut rest = text;
    loop {
        let trimmed = rest.trim_start_matches([' ', '\t', '\r', '\n']);
        if trimmed.starts_with("//") {
            rest = match trimmed.find('\n') {
                Some(i) => &trimmed[i + 1..],
                None => "",
            };
        } else {
            return trimmed;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_not_found_is_a_missing_config() {
        let error = |kind| ConfigError::Read {
            path: "config.json".into(),
            source: std::io::Error::from(kind),
        };
        assert!(error(std::io::ErrorKind::NotFound).is_missing());
        assert!(!error(std::io::ErrorKind::PermissionDenied).is_missing());
        assert!(!ConfigError::Parse("invalid JSON".into()).is_missing());
        assert!(!ConfigError::NotAnObject.is_missing());
    }

    const LIVE_SAMPLE: &str = r#"// !!! STOP !!!
// This file is not meant to be edited by hand unless you know what you're doing.
// -------------------------------------------
{
    "allow_gamepad_permission": false,
    "close_on_leave": false,
    "discord_rpc_enabled": true,
    "enable_mobile_home_screen": false,
    "fflags": {
        "FFlagExample": true
    },
    "touch_mode": "fake_off",
    "use_opengl": false
}
"#;

    #[test]
    fn parses_jsonc_with_comment_header() {
        let cfg = Config::parse(LIVE_SAMPLE).expect("should parse JSONC");
        assert_eq!(cfg.get_bool("discord_rpc_enabled"), Some(true));
        assert_eq!(cfg.get_bool("use_opengl"), Some(false));
        assert!(cfg.preamble.starts_with("// !!! STOP !!!"));
    }

    #[test]
    fn preserves_comment_header_across_round_trip() {
        let cfg = Config::parse(LIVE_SAMPLE).unwrap();
        let out = cfg.to_pretty_string();
        assert!(out.starts_with("// !!! STOP !!!"), "header lost:\n{out}");
        assert!(out.contains("// ----"), "header body lost");
    }

    #[test]
    fn preserves_unknown_future_keys() {
        let src = r#"{ "a_future_sober_key": 42, "use_opengl": true }"#;
        let mut cfg = Config::parse(src).unwrap();
        cfg.set_bool("use_opengl", false); // edit an unrelated key - plc
        let out = cfg.to_pretty_string();
        let reparsed = Config::parse(&out).unwrap();
        assert_eq!(
            reparsed.get("a_future_sober_key").and_then(Value::as_i64),
            Some(42),
            "unknown key was dropped:\n{out}"
        );
        assert_eq!(reparsed.get_bool("use_opengl"), Some(false));
    }

    #[test]
    fn output_is_sorted_and_four_space_indented() {
        let cfg = Config::parse(r#"{ "zeta": 1, "alpha": 2 }"#).unwrap();
        let out = cfg.to_pretty_string();
        let alpha = out.find("alpha").unwrap();
        let zeta = out.find("zeta").unwrap();
        assert!(alpha < zeta, "keys not alphabetized:\n{out}");
        assert!(
            out.contains("\n    \"alpha\""),
            "not 4-space indented:\n{out}"
        );
    }

    #[test]
    fn serialized_output_always_reparses() {
        let cfg = Config::parse(LIVE_SAMPLE).unwrap();
        let out = cfg.to_pretty_string();
        serde_json::from_str::<Value>(strip_preamble(&out))
            .expect("rendered config must be valid JSON");
    }

    #[test]
    fn save_then_load_round_trips_and_backs_up() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config.json");

        let cfg = Config::parse(LIVE_SAMPLE).unwrap();
        cfg.save(&path).unwrap();
        assert!(path.exists());
        assert!(
            !backup_path(&path).exists(),
            "no backup expected on first write"
        );

        let mut cfg2 = Config::load(&path).unwrap();
        cfg2.set_bool("use_opengl", true);
        cfg2.save(&path).unwrap();

        let reloaded = Config::load(&path).unwrap();
        assert_eq!(reloaded.get_bool("use_opengl"), Some(true));

        assert!(backup_path(&path).exists());
        let backup = Config::load(backup_path(&path)).unwrap();
        assert_eq!(backup.get_bool("use_opengl"), Some(false));
    }

    #[test]
    fn restore_backup_reverts_to_previous() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config.json");

        Config::parse(LIVE_SAMPLE).unwrap().save(&path).unwrap();
        let mut edited = Config::load(&path).unwrap();
        edited.set_bool("use_opengl", true);
        edited.save(&path).unwrap();

        Config::restore_backup(&path).unwrap();
        let restored = Config::load(&path).unwrap();
        assert_eq!(
            restored.get_bool("use_opengl"),
            Some(false),
            "restore should revert to pre-edit state"
        );
    }

    #[test]
    fn string_value_with_double_slash_is_not_a_comment() {
        let src = r#"{ "some_url": "https://roblox.com/x" }"#;
        let cfg = Config::parse(src).unwrap();
        assert_eq!(
            cfg.get("some_url").and_then(Value::as_str),
            Some("https://roblox.com/x")
        );
        let out = cfg.to_pretty_string();
        assert!(
            out.contains("https://roblox.com/x"),
            "URL corrupted:\n{out}"
        );
    }

    #[test]
    fn brace_in_comment_header_doesnt_break_save() {
        let src = "// see {docs} for keys\n// {\n{ \"use_opengl\": true }\n";
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config.json");
        Config::parse(src).unwrap().save(&path).unwrap();
        let back = Config::load(&path).unwrap();
        assert_eq!(back.get_bool("use_opengl"), Some(true));
        assert!(fs::read_to_string(&path)
            .unwrap()
            .starts_with("// see {docs}"));
    }

    #[test]
    fn original_is_written_once_and_restorable() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config.json");
        fs::write(&path, LIVE_SAMPLE).unwrap();
        for v in [true, false, true] {
            let mut c = Config::load(&path).unwrap();
            c.set_bool("use_opengl", v);
            c.save(&path).unwrap();
        }
        assert!(Config::has_original(&path));
        Config::restore_original(&path).unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), LIVE_SAMPLE);
    }

    /// byte for byte what sober 1.8.0 (build 2026-12-16_e7f98eb) writes on a fresh install.
    /// 1.9.0 (build 2026-12-30_8be941d) writes the exact same file
    const SOBER_1_8_FRESH: &str = r#"// !!! STOP !!!
// This file is not meant to be edited by hand unless you know what you're doing. You are encouraged to use the settings menu instead (Right click Sober in your apps menu, then hit "Settings")
// You can prevent Sober from launching by improperly formatting this file's JSON, or possibly mess up the Roblox engine by toggling certain flags intended for Roblox engineers.
// Incase you mess up, you can reset this file by deleting it. It will be recreated the next time you launch Sober.
// -------------------------------------------
// Documentation is available at https://vinegarhq.org/Sober/Configuration/index.html - We encourage you to read it before toggling anything.
{
    "allow_gamepad_permission": false,
    "close_on_leave": false,
    "discord_rpc_enabled": false,
    "discord_rpc_show_join_button": false,
    "enable_gamemode": true,
    "enable_hidpi": false,
    "enable_mobile_home_screen": false,
    "fflags": {
        "FFlagExample": true
    },
    "graphics_optimization_mode": "balanced",
    "server_location_indicator_enabled": false,
    "touch_mode": "off",
    "use_console_experience": false,
    "use_libsecret": false,
    "use_opengl": false
}
"#;

    #[test]
    fn sober_1_8_fresh_config_round_trips_byte_for_byte() {
        let cfg = Config::parse(SOBER_1_8_FRESH).unwrap();
        //saving an untouched config has to hand sober back its own file, header n all
        assert_eq!(cfg.to_pretty_string(), SOBER_1_8_FRESH);
        //n the keys sober writes (minus fflags) r exactly the ones pigment manages
        let mut keys: Vec<&str> = cfg.keys().filter(|k| *k != "fflags").collect();
        keys.sort_unstable();
        let mut managed = crate::MANAGED_SETTINGS.to_vec();
        managed.sort_unstable();
        assert_eq!(keys, managed);
    }

    #[test]
    fn rejects_non_object_root() {
        assert!(matches!(
            Config::parse("[1, 2, 3]"),
            Err(ConfigError::NotAnObject)
        ));
    }
}
