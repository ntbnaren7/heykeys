//! Puts the built-in switches inside the program: their sounds, squeezed, and a ready-made list of what the window says
//! about them. Starting HeyKeys therefore reads nothing but the switch in use.

#[path = "src/pack.rs"]
#[allow(dead_code)]
mod pack;
#[path = "src/squeeze.rs"]
#[allow(dead_code)]
mod squeeze;

use serde_json::Value;
use std::fmt::Write;
use std::path::PathBuf;
use std::{env, fs};

fn main() {
    let root = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap()).join("..");
    let out = PathBuf::from(env::var("OUT_DIR").unwrap());
    let switches = root.join("tools/switches.json");
    println!("cargo:rerun-if-changed={}", switches.display());
    for source in ["build.rs", "src/pack.rs", "src/squeeze.rs"] {
        println!("cargo:rerun-if-changed={source}");
    }
    let switches: Vec<Value> = serde_json::from_slice(&fs::read(switches).unwrap()).unwrap();

    let mut notices: Vec<String> = Vec::new();
    let mut code = String::new();
    for folder in ["library/modelled", "library/recordings"] {
        let folder = root.join(folder);
        println!("cargo:rerun-if-changed={}", folder.display());
        let mut files: Vec<PathBuf> = fs::read_dir(&folder).unwrap().map(|file| file.unwrap().path())
            .filter(|path| path.extension().is_some_and(|kind| kind == "heykeys")).collect();
        files.sort();
        for path in files {
            let data = fs::read(&path).unwrap();
            let (_, _, clips) = pack::parse(&data).unwrap_or_else(|problem| panic!("{}: {problem}", path.display()));
            let mut pack = pack::built_in(&data, &[]).unwrap();
            if let Some(look) = switches.iter().find(|switch| pack.id == format!("modelled-{}", switch["id"].as_str().unwrap())) {
                pack.color = u32::from_str_radix(look["color"].as_str().unwrap().trim_start_matches('#'), 16).unwrap();
                pack.blurb = look["blurb"].as_str().unwrap().to_string().into();
            }
            let squeezed = squeeze::squeeze(&clips);
            assert!(squeeze::open(&squeezed, clips.len()) == clips, "{} was not squeezed exactly", pack.id);
            let file = out.join(format!("{}.squeezed", pack.id));
            fs::write(&file, squeezed).unwrap();
            // Most packs share one long notice.
            let notice = notices.iter().position(|notice| *notice == pack.notice).unwrap_or_else(|| {
                notices.push(pack.notice.to_string());
                notices.len() - 1
            });
            write!(code, "Pack {{ notice: Borrowed(NOTICES[{notice}]), color: {:#x}, mode: Mode::{:?}, source: Source::BuiltIn(include_bytes!({:?})),", pack.color, pack.mode, file.display().to_string()).unwrap();
            for (name, text) in [
                ("id", &pack.id), ("title", &pack.title), ("label", &pack.label), ("model", &pack.model), ("feel", &pack.feel), ("mechanism", &pack.mechanism),
                ("keycaps", &pack.keycaps), ("mount", &pack.mount), ("plate", &pack.plate), ("case", &pack.case), ("mods", &pack.mods), ("author", &pack.author),
                ("license", &pack.license), ("origin", &pack.origin), ("edits", &pack.edits), ("blurb", &pack.blurb), ("tags", &pack.tags),
            ] {
                write!(code, " {name}: Borrowed({text:?}),").unwrap();
            }
            code.push_str(" },\n");
        }
    }
    let list = format!("use crate::pack::{{Mode, Pack, Source}};\nuse std::borrow::Cow::Borrowed;\nconst NOTICES: &[&str] = &{notices:?};\npub static PACKS: &[Pack] = &[\n{code}];\n");
    fs::write(out.join("assets.rs"), list).unwrap();
}
