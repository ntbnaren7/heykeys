//! Reads `.heykeys` packs. The format is shared with tools/recording_pack.py, windows/Recording.cs,
//! macos/Recording.swift, and web/engine.js: change them together.

use crate::squeeze;
use serde_json::{Map, Value};
use std::borrow::Cow;
use std::fs;
use std::path::{Path, PathBuf};

const MAX_FRAMES: usize = 24_000;
const MAX_METADATA: usize = 32_768;
const MAX_CLIPS: usize = 60;
const FIELDS: [&str; 17] = [
    "id", "switchBrand", "switchModel", "switchFeel", "switchMechanism", "board", "mount", "caseMaterial", "plate",
    "keycaps", "stabilizers", "mods", "microphone", "setup", "recordedBy", "recordedOn", "license",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Full,
    TypingDemo,
    SwitchPreview,
    Modelled,
}

impl Mode {
    fn clips(self) -> usize {
        match self {
            Mode::Full => 36,
            Mode::TypingDemo => 3,
            Mode::SwitchPreview => 9,
            Mode::Modelled => MAX_CLIPS,
        }
    }

    pub fn takes(self) -> usize {
        if self == Mode::Modelled { 5 } else { 3 }
    }

    /// Clips have no names in the file, so their order is the contract.
    pub fn clip(self, category: usize, release: bool, take: usize) -> usize {
        match self {
            Mode::TypingDemo => take,
            Mode::SwitchPreview if !release && (1..=3).contains(&category) => 5 + category,
            Mode::SwitchPreview => if release { 3 + take } else { take },
            _ => (if release { 6 } else { 0 } + category) * self.takes() + take,
        }
    }
}

#[derive(Debug)]
pub struct Sound {
    pub mode: Mode,
    pub clips: Vec<Vec<i16>>,
}

/// Where a pack's sound is: squeezed inside the program, or in a file the user added.
#[derive(Debug)]
pub enum Source {
    BuiltIn(&'static [u8]),
    File(PathBuf),
}

pub type Text = Cow<'static, str>;

/// What the window shows about a pack. build.rs writes the built-in ones, so listing them reads nothing.
#[derive(Debug)]
pub struct Pack {
    pub id: Text,
    pub title: Text,
    /// The name on its keycap, which leaves out the brand.
    pub label: Text,
    pub model: Text,
    pub feel: Text,
    pub mechanism: Text,
    pub keycaps: Text,
    pub mount: Text,
    pub plate: Text,
    pub case: Text,
    pub mods: Text,
    pub author: Text,
    pub license: Text,
    pub notice: Text,
    pub origin: Text,
    pub edits: Text,
    pub blurb: Text,
    pub tags: Text,
    pub color: u32,
    pub mode: Mode,
    pub source: Source,
}

pub fn known(value: &str) -> bool {
    !matches!(value, "" | "Unknown" | "None")
}

impl Pack {
    fn new(mode: Mode, metadata: &Map<String, Value>, source: Source) -> Pack {
        let text = |name: &str| metadata.get(name).and_then(Value::as_str).unwrap_or_default().to_string();
        let (model, keycaps) = (text("switchModel"), text("keycaps"));
        let capped = if known(&keycaps) { format!("{model} {keycaps}") } else { model.clone() };
        let (title, label) = match mode {
            Mode::Modelled => (model.clone(), model.clone()),
            Mode::TypingDemo => (text("board"), capped),
            _ => (format!("{} {capped}", text("switchBrand")), capped),
        };
        // Recordings have no colour of their own, so they take one from their name.
        const NAMED: [(&str, u32); 6] = [("Red", 0xd9323b), ("Blue", 0x1f6bd8), ("Brown", 0xffa04d), ("Black", 0x5a4de0), ("Purple", 0x9440e0), ("Oreo", 0x3dd3e8)];
        let color = NAMED.iter().find(|(name, _)| model.contains(name)).map_or(0x5fdb9a, |(_, color)| *color);
        let tags = metadata.get("soundTags").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str).collect::<Vec<_>>().join(" ");
        Pack {
            id: text("id").into(), title: title.into(), label: label.into(), feel: text("switchFeel").into(),
            mechanism: text("switchMechanism").into(), mount: text("mount").into(), plate: text("plate").into(), case: text("caseMaterial").into(),
            mods: text("mods").into(), author: text("recordedBy").into(), license: text("license").into(), notice: text("licenseNotice").into(),
            origin: text("source").into(), edits: text("edits").into(),
            blurb: if mode == Mode::Modelled { "Made from a model of a switch." } else { "Recorded from a real keyboard." }.into(), tags: tags.into(),
            keycaps: keycaps.into(), model: model.into(), color, mode, source,
        }
    }

    pub fn modelled(&self) -> bool {
        self.mode == Mode::Modelled
    }

    /// Whether this is one of HeyKeys' own models. One that the user added has an author and a license to name.
    pub fn ours(&self) -> bool {
        self.modelled() && matches!(self.source, Source::BuiltIn(_))
    }
}

fn text(value: Option<&Value>, limit: usize) -> bool {
    value.and_then(Value::as_str).is_some_and(|text| !text.trim().is_empty() && text.encode_utf16().count() <= limit)
}

fn valid_id(id: &str) -> bool {
    let plain = |c: u8| c.is_ascii_lowercase() || c.is_ascii_digit();
    (1..=80).contains(&id.len()) && plain(id.as_bytes()[0]) && id.bytes().all(|c| plain(c) || c == b'-')
}

fn check(metadata: &Map<String, Value>) -> Result<Mode, String> {
    if let Some(field) = FIELDS.iter().find(|field| !text(metadata.get(**field), 300)) {
        return Err(format!("The recording has a missing or invalid field: {field}."));
    }
    let license = metadata["license"].as_str().unwrap_or_default();
    if !valid_id(metadata["id"].as_str().unwrap_or_default()) || !["CC0-1.0", "CC-BY-4.0", "MIT"].contains(&license) {
        return Err("The recording’s ID or license is invalid.".into());
    }
    for field in ["source", "edits"] {
        let absent = !metadata.contains_key(field);
        if !(absent && license == "CC0-1.0") && !text(metadata.get(field), 1000) {
            return Err(format!("The recording has a missing or invalid field: {field}."));
        }
    }
    if (license == "MIT" || metadata.contains_key("licenseNotice")) && !text(metadata.get("licenseNotice"), 6000) {
        return Err("The full license notice is missing or invalid.".into());
    }
    if let Some(tags) = metadata.get("soundTags")
        && !tags.as_array().is_some_and(|tags| tags.len() <= 12 && tags.iter().all(|tag| text(Some(tag), 40))) {
        return Err("The recording’s sound tags are invalid.".into());
    }
    match metadata.get("mode").map(Value::as_str) {
        None => Ok(Mode::Full),
        Some(Some("typing-demo")) => Ok(Mode::TypingDemo),
        Some(Some("switch-preview")) => Ok(Mode::SwitchPreview),
        Some(Some("modelled")) => Ok(Mode::Modelled),
        _ => Err("This version of HeyKeys doesn’t know this kind of recording.".into()),
    }
}

type Parsed = (Mode, Map<String, Value>, Vec<Vec<i16>>);

pub fn parse(data: &[u8]) -> Result<Parsed, String> {
    let damaged = || "The recording is damaged or incomplete.".to_string();
    let body = data.strip_prefix(b"HEYKEY01").ok_or("This file isn’t a HeyKeys recording.")?;
    let length = |bytes: &[u8]| bytes.first_chunk::<4>().map(|bytes| u32::from_le_bytes(*bytes) as usize);
    let size = length(body).filter(|size| (1..=MAX_METADATA).contains(size)).ok_or_else(damaged)?;
    let json = body.get(4..4 + size).ok_or_else(damaged)?;
    let metadata: Map<String, Value> = serde_json::from_slice(json).map_err(|_| damaged())?;
    let mode = check(&metadata)?;
    let mut rest = &body[4 + size..];
    let mut clips = Vec::with_capacity(mode.clips());
    for _ in 0..mode.clips() {
        let frames = length(rest).filter(|frames| (1..=MAX_FRAMES).contains(frames)).ok_or_else(damaged)?;
        let clip = rest.get(4..4 + frames * 2).ok_or_else(damaged)?;
        clips.push(clip.as_chunks::<2>().0.iter().map(|pair| i16::from_le_bytes(*pair)).collect());
        rest = &rest[4 + frames * 2..];
    }
    if rest.is_empty() { Ok((mode, metadata, clips)) } else { Err(damaged()) }
}

fn read(path: &Path) -> Result<Vec<u8>, String> {
    let failed = |error: std::io::Error| format!("The recording could not be read: {error}.");
    let limit = 12 + MAX_METADATA + MAX_CLIPS * (4 + MAX_FRAMES * 2);
    let file = fs::metadata(path).map_err(failed)?;
    if !file.is_file() {
        return Err("This isn’t a file.".into()); // Reading a pipe would wait forever.
    }
    if file.len() > limit as u64 {
        return Err("The recording is too large.".into());
    }
    fs::read(path).map_err(failed)
}

pub fn describe(path: &Path) -> Result<Pack, String> {
    let (mode, metadata, _) = parse(&read(path)?)?;
    Ok(Pack::new(mode, &metadata, Source::File(path.into())))
}

#[allow(dead_code)] // Only build.rs calls this.
pub fn built_in(data: &[u8], source: &'static [u8]) -> Result<Pack, String> {
    let (mode, metadata, _) = parse(data)?;
    Ok(Pack::new(mode, &metadata, Source::BuiltIn(source)))
}

pub fn load(pack: &Pack) -> Result<Sound, String> {
    match &pack.source {
        Source::BuiltIn(data) => Ok(Sound { mode: pack.mode, clips: squeeze::open(data, pack.mode.clips()) }),
        Source::File(path) => {
            // The file may have been replaced since it was listed, by one with fewer clips.
            let (mode, _, clips) = parse(&read(path)?)?;
            Ok(Sound { mode, clips })
        }
    }
}

/// Adds the packs in the user's folder to `packs`. Damaged packs are skipped, and the first pack with an ID wins.
pub fn discover(packs: &mut Vec<&'static Pack>, folder: &Path) {
    let mut paths: Vec<_> = fs::read_dir(folder).into_iter().flatten().flatten().map(|file| file.path())
        .filter(|path| path.extension().is_some_and(|kind| kind.eq_ignore_ascii_case("heykeys"))).collect();
    paths.sort();
    for pack in paths.iter().filter_map(|path| describe(path).ok()) {
        if packs.iter().all(|other| other.id != pack.id) {
            packs.push(Box::leak(Box::new(pack)));
        }
    }
}

/// Copies a pack into the user's folder. It is read once, so what was checked is what is kept.
pub fn import(path: &Path, folder: &Path, others: &[&'static Pack]) -> Result<Pack, String> {
    let data = read(path)?;
    let (mode, metadata, _) = parse(&data)?;
    // An ID can be a name that Windows keeps for itself, such as "con", so it never stands alone.
    let target = folder.join(format!("pack-{}.heykeys", metadata["id"].as_str().unwrap_or_default()));
    let staging = target.with_extension("tmp");
    let pack = Pack::new(mode, &metadata, Source::File(target.clone()));
    if others.iter().any(|other| other.id == pack.id) {
        return Err("A recording with this ID is already in your library.".into());
    }
    let failed = |error: std::io::Error| format!("The recording could not be copied: {error}.");
    fs::create_dir_all(folder).map_err(failed)?;
    fs::write(&staging, &data).and_then(|()| fs::rename(&staging, &target)).map_err(|error| {
        let _ = fs::remove_file(&staging);
        failed(error)
    })?;
    Ok(pack)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn library(name: &str) -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../library").join(name)
    }

    #[test]
    fn every_built_in_pack_is_the_file_it_came_from() {
        let mut count = 0;
        for (name, mode) in [("modelled", Mode::Modelled), ("recordings", Mode::SwitchPreview)] {
            for file in fs::read_dir(library(name)).unwrap().flatten().filter(|file| file.path().extension().is_some_and(|kind| kind == "heykeys")) {
                let (_, metadata, clips) = parse(&read(&file.path()).unwrap()).unwrap();
                let pack = crate::assets::PACKS.iter().find(|pack| pack.id == metadata["id"].as_str().unwrap()).unwrap();
                assert_eq!(pack.mode, mode);
                assert_eq!(pack.notice, metadata["licenseNotice"].as_str().unwrap_or_default());
                assert!(load(pack).unwrap().clips == clips, "{} changed", pack.id);
                count += 1;
            }
        }
        assert_eq!(crate::assets::PACKS.len(), count);
    }

    #[test]
    fn added_packs_are_listed_once() {
        let mut packs: Vec<&'static Pack> = crate::assets::PACKS.iter().collect();
        let count = packs.len();
        discover(&mut packs, &library("recordings"));
        assert_eq!(packs.len(), count);
        discover(&mut packs, &library("retired"));
        assert!(packs.len() > count && packs[count..].iter().all(|pack| load(pack).unwrap().clips.len() == 3));
    }

    #[test]
    fn clip_order_matches_the_other_readers() {
        assert_eq!(Mode::Modelled.clip(0, false, 4), 4);
        assert_eq!(Mode::Modelled.clip(5, true, 4), 59);
        assert_eq!(Mode::Full.clip(5, true, 2), 35);
        assert_eq!(Mode::SwitchPreview.clip(3, false, 0), 8);
        assert_eq!(Mode::SwitchPreview.clip(3, true, 2), 5);
        assert_eq!(Mode::TypingDemo.clip(4, false, 1), 1);
    }

    #[test]
    fn damaged_packs_are_refused() {
        let good = read(&library("recordings/mechvibes-eg-oreo.heykeys")).unwrap();
        assert!(parse(&good).is_ok());
        assert!(parse(&good[..good.len() - 1]).is_err());
        assert!(parse(&[&good[..], &[0]].concat()).is_err());
        assert!(parse(b"HEYKEY01").is_err());
        assert!(parse(&[b"HEYKEY01".as_slice(), &u32::MAX.to_le_bytes()].concat()).is_err());
        assert!(parse(b"RIFF").is_err());
        let mut other = good.clone();
        other[12] = b'[';
        assert!(parse(&other).is_err());
    }

    /// A recording with any one byte changed, or cut short anywhere, is refused or still makes sense.
    #[test]
    fn no_file_can_break_the_reader() {
        let good = read(&library("recordings/mechvibes-eg-oreo.heykeys")).unwrap();
        let size = u32::from_le_bytes(*good[8..].first_chunk().unwrap()) as usize;
        let mut seed = 1u64;
        for round in 0..1500 {
            let mut any = |below: usize| {
                seed ^= seed << 13;
                seed ^= seed >> 7;
                seed ^= seed << 17;
                (seed >> 24) as usize % below
            };
            let mut bad = good.clone();
            match round % 3 {
                0 => bad.truncate(any(good.len())),
                1 => bad[any(12 + size + 8)] = any(256) as u8,
                _ => { let at = any(good.len() - 4); bad[at..at + 4].copy_from_slice(&[u32::MAX, 0, 24_001, 1][any(4)].to_le_bytes()); }
            }
            if let Ok((mode, metadata, clips)) = parse(&bad) {
                assert_eq!(clips.len(), mode.clips());
                assert!(clips.iter().all(|clip| (1..=MAX_FRAMES).contains(&clip.len())) && valid_id(metadata["id"].as_str().unwrap()));
            }
        }
    }

    #[test]
    fn odd_things_in_the_folder_are_skipped() {
        let folder = std::env::temp_dir().join(format!("heykeys-odd-{}", std::process::id()));
        fs::create_dir_all(folder.join("folder.heykeys")).unwrap();
        fs::write(folder.join("empty.heykeys"), "").unwrap();
        fs::write(folder.join("large.heykeys"), vec![0; 4_000_000]).unwrap();
        fs::copy(library("recordings/mechvibes-eg-oreo.heykeys"), folder.join("ünïcode 名.HEYKEYS")).unwrap();
        fs::copy(library("recordings/mechvibes-eg-oreo.heykeys"), folder.join("again.heykeys")).unwrap();
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(folder.join("nowhere"), folder.join("lost.heykeys")).unwrap();
            assert!(std::process::Command::new("mkfifo").arg(folder.join("pipe.heykeys")).status().unwrap().success());
        }
        let mut packs = Vec::new();
        discover(&mut packs, &folder);
        assert_eq!(packs.iter().map(|pack| &*pack.id).collect::<Vec<_>>(), ["mechvibes-eg-oreo"]);
        assert!(import(&folder.join("folder.heykeys"), &folder, &[]).is_err() && import(&folder.join("empty.heykeys"), &folder, &[]).is_err());
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn imports_copy_once() {
        let folder = std::env::temp_dir().join(format!("heykeys-import-{}", std::process::id()));
        let source = library("recordings/mechvibes-eg-oreo.heykeys");
        let entry = import(&source, &folder, &[]).unwrap();
        assert!(matches!(&entry.source, Source::File(path) if path.starts_with(&folder)));
        assert!(import(&source, &folder, &[Box::leak(Box::new(entry))]).is_err());
        assert_eq!(fs::read_dir(&folder).unwrap().count(), 1);
        fs::remove_dir_all(folder).unwrap();
    }

    /// The same recording with another ID, of any length.
    fn renamed(data: &[u8], id: &str) -> Vec<u8> {
        let size = u32::from_le_bytes(*data[8..].first_chunk().unwrap()) as usize;
        let mut metadata: Map<String, Value> = serde_json::from_slice(&data[12..12 + size]).unwrap();
        metadata.insert("id".into(), id.into());
        let json = serde_json::to_vec(&metadata).unwrap();
        [b"HEYKEY01".as_slice(), &(json.len() as u32).to_le_bytes(), &json, &data[12 + size..]].concat()
    }

    #[test]
    fn names_that_windows_keeps_can_be_added() {
        let folder = std::env::temp_dir().join(format!("heykeys-names-{}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        let good = read(&library("recordings/mechvibes-eg-oreo.heykeys")).unwrap();
        for id in ["con", "nul", "aux", "com1"] {
            fs::write(folder.join("new.heykeys"), renamed(&good, id)).unwrap();
            let pack = import(&folder.join("new.heykeys"), &folder.join("kept"), &[]).unwrap();
            assert_eq!(pack.id, id);
            assert_eq!(load(&pack).unwrap().clips.len(), 9);
        }
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn a_file_that_was_replaced_still_plays() {
        use crate::mixer::{Mixer, Settings};
        let folder = std::env::temp_dir().join(format!("heykeys-replaced-{}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        let file = folder.join("pack.heykeys");
        fs::copy(library("modelled/modelled-butterscotch.heykeys"), &file).unwrap();
        let pack = describe(&file).unwrap();
        fs::copy(library("recordings/mechvibes-eg-oreo.heykeys"), &file).unwrap();
        let mut mixer = Mixer::new(Settings { volume: 1.0, tone: 0.0, release: true, stereo: false, muted: false });
        drop(mixer.load(Some(std::sync::Arc::new(load(&pack).unwrap()))));
        for key in 0..=255 {
            mixer.play(key, false);
            mixer.play(key, true);
            mixer.fill(&mut [0.0; 64], 48_000.0);
        }
        fs::remove_dir_all(folder).unwrap();
    }
}
