//! Parallel parser for `Mage.Sets/src/mage/sets/*.java` expansion set definitions.
//! Extracts canonical card display names, set metadata, collector numbers, and rarities.

use mage_dsl::{PrintingInfo, Rarity, SetMetadata};
use rayon::prelude::*;
use regex::Regex;
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use walkdir::WalkDir;

#[derive(Debug, Clone)]
pub struct CardClassPrintings {
    pub display_name: String,
    pub printings: Vec<PrintingInfo>,
}

#[derive(Debug, Default)]
pub struct SetsIndex {
    pub sets: Vec<SetMetadata>,
    /// Maps fully qualified Java class name (e.g. `mage.cards.l.LightningBolt`
    /// or `mage.cards.basiclands.Mountain`) to its canonical name and printings.
    pub by_class: HashMap<String, CardClassPrintings>,
    pub total_printings: usize,
}

fn re_set_super() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(
            r#"super\s*\(\s*"([^"]+)"\s*,\s*"([^"]+)"\s*,\s*ExpansionSet\.buildDate\s*\(\s*(\d+)\s*,\s*(\d+)\s*,\s*(\d+)\s*\)\s*,\s*SetType\.([A-Z0-9_]+)"#,
        )
        .unwrap()
    })
}

fn re_set_card_info() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(
            r#"new\s+SetCardInfo\s*\(\s*"((?:[^"\\]|\\.)*)"\s*,\s*(?:"([^"]+)"|(\d+))\s*,\s*Rarity\.([A-Z_]+)\s*,\s*([a-zA-Z0-9_.]+)\.class"#,
        )
        .unwrap()
    })
}

struct ParsedSetFile {
    meta: SetMetadata,
    entries: Vec<(String, String, PrintingInfo)>, // (class_name, display_name, printing)
}

fn parse_single_set(path: &Path) -> Option<ParsedSetFile> {
    let text = fs::read_to_string(path).ok()?;
    let caps = re_set_super().captures(&text)?;

    let set_name = caps.get(1)?.as_str().to_string();
    let set_code = caps.get(2)?.as_str().to_string();
    let year = caps.get(3)?.as_str();
    let month: u32 = caps.get(4)?.as_str().parse().unwrap_or(1);
    let day: u32 = caps.get(5)?.as_str().parse().unwrap_or(1);
    let set_type = caps.get(6)?.as_str().to_ascii_lowercase();
    let release_date = format!("{year}-{month:02}-{day:02}");

    let mut entries = Vec::new();
    for m in re_set_card_info().captures_iter(&text) {
        let raw_name = m.get(1).map(|g| g.as_str()).unwrap_or_default();
        let display_name = raw_name.replace("\\\"", "\"").replace("\\\\", "\\");
        let collector_number = m
            .get(2)
            .or_else(|| m.get(3))
            .map(|g| g.as_str().to_string())
            .unwrap_or_default();
        let rarity = m
            .get(4)
            .map(|g| Rarity::from_java_enum(g.as_str()))
            .unwrap_or(Rarity::Common);
        let class_name = m.get(5).map(|g| g.as_str().to_string()).unwrap_or_default();

        if !class_name.is_empty() && !display_name.is_empty() {
            entries.push((
                class_name,
                display_name,
                PrintingInfo {
                    set_code: set_code.clone(),
                    collector_number,
                    rarity,
                },
            ));
        }
    }

    let meta = SetMetadata {
        code: set_code,
        name: set_name,
        release_date: Some(release_date),
        set_type: Some(set_type),
        card_count: entries.len(),
    };

    Some(ParsedSetFile { meta, entries })
}

/// Parse all expansion set Java files under `sets_dir` in parallel.
pub fn parse_sets_directory(sets_dir: &Path) -> SetsIndex {
    if !sets_dir.exists() {
        return SetsIndex::default();
    }

    let mut files: Vec<PathBuf> = WalkDir::new(sets_dir)
        .into_iter()
        .filter_map(Result::ok)
        .filter(|e| {
            e.file_type().is_file()
                && e.path()
                    .extension()
                    .and_then(|s| s.to_str())
                    .map(|s| s.eq_ignore_ascii_case("java"))
                    .unwrap_or(false)
        })
        .map(|e| e.into_path())
        .collect();
    files.sort();

    let parsed: Vec<ParsedSetFile> = files
        .par_iter()
        .filter_map(|p| parse_single_set(p))
        .collect();

    let mut index = SetsIndex::default();
    for set_file in parsed {
        index.sets.push(set_file.meta);
        for (class_name, display_name, printing) in set_file.entries {
            index.total_printings += 1;
            let entry = index
                .by_class
                .entry(class_name)
                .or_insert_with(|| CardClassPrintings {
                    display_name: display_name.clone(),
                    printings: Vec::new(),
                });
            // Keep deduplicated printings per set+collector_number
            if !entry.printings.iter().any(|p| {
                p.set_code == printing.set_code && p.collector_number == printing.collector_number
            }) {
                entry.printings.push(printing);
            }
        }
    }

    // Deterministic ordering: sort sets by release_date then code, printings by set_code.
    index
        .sets
        .sort_by(|a, b| a.release_date.cmp(&b.release_date).then_with(|| a.code.cmp(&b.code)));

    index
}
