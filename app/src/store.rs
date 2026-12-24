//! What HeyKeys remembers: sound settings, favourites, typing records, and where it lives on the screen.
//! Typing itself is never stored.

use crate::mixer::Settings;
use serde_json::{Map, Value, json};
use std::fs;
use std::path::PathBuf;

pub const DEFAULT_SWITCH: &str = "modelled-butterscotch";
pub const LOOKS: [&str; 4] = ["now", "keys", "tester", "bar"];

pub struct Store {
    path: PathBuf,
    data: Map<String, Value>,
}

impl Store {
    pub fn open(path: PathBuf) -> Self {
        let mut data = json!({
            "settings": { "volume": 0.8, "tone": 0, "release": true, "stereo": false, "muted": false },
            "favourites": [], "best": {}, "switch": DEFAULT_SWITCH, "look": "now", "on": true, "grow": true,
            "place": [], "told": false, "welcomed": false,
        });
        let saved = fs::read(&path).ok().and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok());
        // Keep a saved value only if it is the kind of value expected, so a damaged file can't break the app.
        if let (Some(Value::Object(saved)), Some(data)) = (saved, data.as_object_mut()) {
            for (name, value) in saved {
                if let Some(slot) = data.get_mut(&name).filter(|slot| same_kind(slot, &value)) {
                    *slot = value;
                }
            }
        }
        let Value::Object(data) = data else { unreachable!() };
        Store { path, data }
    }

    pub fn get(&self, name: &str) -> &Value {
        self.data.get(name).unwrap_or(&Value::Null)
    }

    pub fn flag(&self, name: &str) -> bool {
        self.get(name).as_bool().unwrap_or(false)
    }

    pub fn text(&self, name: &str) -> &str {
        self.get(name).as_str().unwrap_or_default()
    }

    /// Returns whether this changed anything. Unknown names and values of the wrong kind are ignored.
    pub fn set(&mut self, name: &str, value: Value) -> bool {
        if name == "look" && !value.as_str().is_some_and(|look| LOOKS.contains(&look)) {
            return false;
        }
        match self.data.get_mut(name) {
            Some(slot) if same_kind(slot, &value) && *slot != value => *slot = value,
            _ => return false,
        }
        true
    }

    pub fn save(&self) {
        let staging = self.path.with_extension("tmp");
        let saved = self.path.parent().map_or(Ok(()), fs::create_dir_all)
            .and_then(|()| fs::write(&staging, serde_json::to_vec_pretty(&self.data).unwrap_or_default()))
            .and_then(|()| fs::rename(&staging, &self.path));
        if let Err(error) = saved {
            eprintln!("HeyKeys could not save its settings: {error}");
        }
    }

    pub fn sound(&self) -> Settings {
        let settings = self.get("settings");
        let number = |name: &str, default: f64| settings[name].as_f64().unwrap_or(default) as f32;
        let flag = |name: &str, default| settings[name].as_bool().unwrap_or(default);
        Settings {
            volume: number("volume", 0.8).clamp(0.0, 1.0), tone: number("tone", 0.0).clamp(-1.0, 1.0),
            release: flag("release", true), stereo: flag("stereo", false), muted: flag("muted", false),
        }
    }

    pub fn keep_sound(&mut self, sound: Settings) -> bool {
        // Two decimals keep the file readable.
        let volume = (f64::from(sound.volume) * 100.0).round() / 100.0;
        self.set("settings", json!({ "volume": volume, "tone": sound.tone, "release": sound.release, "stereo": sound.stereo, "muted": sound.muted }))
    }
}

fn same_kind(a: &Value, b: &Value) -> bool {
    std::mem::discriminant(a) == std::mem::discriminant(b)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_survive_a_restart_and_reject_nonsense() {
        let path = std::env::temp_dir().join(format!("heykeys-store-{}/settings.json", std::process::id()));
        let mut store = Store::open(path.clone());
        assert_eq!(store.text("switch"), DEFAULT_SWITCH);
        assert!(store.set("look", "keys".into()));
        assert!(!store.set("look", "keys".into()));
        assert!(!store.set("look", "elsewhere".into()));
        assert!(!store.set("on", "yes".into()));
        assert!(!store.set("unknown", true.into()));
        assert!(store.set("settings", json!({ "volume": 7, "tone": "x" })));
        store.save();
        let store = Store::open(path.clone());
        assert_eq!(store.text("look"), "keys");
        assert_eq!(store.sound(), Settings { volume: 1.0, tone: 0.0, release: true, stereo: false, muted: false });
        fs::write(&path, "{ not json").unwrap();
        assert_eq!(Store::open(path.clone()).text("look"), "now");
        fs::remove_dir_all(path.parent().unwrap()).unwrap();
    }

    #[test]
    fn any_settings_file_opens() {
        let folder = std::env::temp_dir().join(format!("heykeys-any-{}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        let path = folder.join("settings.json");
        let odd = ["null", "1e999", "\"x\"", "[]", "{}", "-1", "[[[[]]]]", "{\"volume\":1e300,\"tone\":-1e300,\"release\":0}", "{\"volume\":null}", "true", "\"\\ud800\"", "[1e300,-1e300]", "[null]", "{\"30\":-5}", "{\"15\":99999999999}"];
        for name in ["settings", "favourites", "best", "switch", "look", "on", "grow", "place", "welcomed", "unknown"] {
            for value in odd {
                fs::write(&path, format!("{{\"{name}\":{value}}}")).unwrap();
                let store = Store::open(path.clone());
                let sound = store.sound();
                assert!((0.0..=1.0).contains(&sound.volume) && (-1.0..=1.0).contains(&sound.tone), "{name}: {value}");
                store.save();
                assert_eq!(Store::open(path.clone()).data, store.data, "{name}: {value}");
            }
        }
        for bytes in [&b""[..], b"\0\0\0", b"{\"on\":false", b"\xff\xfe", &[b'['; 100_000]] {
            fs::write(&path, bytes).unwrap();
            assert!(Store::open(path.clone()).flag("on"));
        }
        // A folder where the file should be can be neither read nor replaced, and that is no reason to stop.
        fs::remove_file(&path).unwrap();
        fs::create_dir(&path).unwrap();
        Store::open(path).save();
        fs::remove_dir_all(folder).unwrap();
    }
}
