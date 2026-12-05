//! Bulk card loader, normalized index, and catalog search API.

use crate::schema::{CardBundle, CardDefinition, CardType, Color, MigrationTier, Rarity, SuperType};
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeSet, HashMap};
use std::fs;
use std::path::{Path, PathBuf};
use thiserror::Error;
use walkdir::WalkDir;

#[derive(Debug, Error)]
pub enum DslError {
    #[error("I/O error reading {path}: {source}")]
    Io {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("TOML parse error in {path}: {source}")]
    TomlParse {
        path: PathBuf,
        #[source]
        source: Box<toml::de::Error>,
    },
    #[error("JSON parse error in {path}: {source}")]
    JsonParse {
        path: PathBuf,
        #[source]
        source: serde_json::Error,
    },
}

/// Flexible filter parameters for searching the card catalog.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CardSearchQuery {
    pub text: Option<String>,
    pub colors: Vec<Color>,
    pub card_type: Option<CardType>,
    pub subtype: Option<String>,
    pub supertype: Option<SuperType>,
    pub set_code: Option<String>,
    pub rarity: Option<Rarity>,
    pub cmc_min: Option<u32>,
    pub cmc_max: Option<u32>,
    pub tier: Option<MigrationTier>,
    pub limit: Option<usize>,
    pub offset: Option<usize>,
}

/// Paginated search result returned by `CardPool::search`.
#[derive(Debug, Clone)]
pub struct CardSearchResult<'a> {
    pub total: usize,
    pub cards: Vec<&'a CardDefinition>,
}

/// Indexed, in-memory pool of `CardDefinition`s loaded from TOML/JSON files.
#[derive(Debug, Clone, Default)]
pub struct CardPool {
    cards: Vec<CardDefinition>,
    by_id: HashMap<String, usize>,
    by_name: HashMap<String, usize>,
    by_set: HashMap<String, Vec<usize>>,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum CardFilePayload {
    Bundle(CardBundle),
    List(Vec<CardDefinition>),
    Single(Box<CardDefinition>),
}

impl CardPool {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn from_cards(cards: Vec<CardDefinition>) -> Self {
        let mut pool = Self::new();
        for card in cards {
            pool.insert_or_replace(card);
        }
        pool
    }

    /// Recursively load all `.toml` and `.json` card definition files from a directory in parallel.
    /// Files named `migration_report.json` or `sets_index.json` are skipped automatically.
    /// Curated bundles (`curated = true` or inside a `curated/` folder) take precedence over
    /// auto-migrated definitions with the same card name.
    pub fn load_from_dir(dir: impl AsRef<Path>) -> Result<Self, DslError> {
        let root = dir.as_ref();
        if !root.exists() {
            return Ok(Self::new());
        }

        let mut files: Vec<PathBuf> = WalkDir::new(root)
            .into_iter()
            .filter_map(Result::ok)
            .filter(|e| e.file_type().is_file())
            .map(|e| e.into_path())
            .filter(|p| {
                let ext = p
                    .extension()
                    .and_then(|s| s.to_str())
                    .map(|s| s.to_ascii_lowercase());
                if !matches!(ext.as_deref(), Some("toml" | "json")) {
                    return false;
                }
                let fname = p
                    .file_name()
                    .and_then(|s| s.to_str())
                    .unwrap_or_default()
                    .to_ascii_lowercase();
                !matches!(
                    fname.as_str(),
                    "migration_report.json" | "sets_index.json" | "sets_metadata.json"
                )
            })
            .collect();

        // Deterministic load order: non-curated first, curated last so curated overrides cleanly.
        files.sort_by(|a, b| {
            let a_curated = is_curated_path(a);
            let b_curated = is_curated_path(b);
            a_curated.cmp(&b_curated).then_with(|| a.cmp(b))
        });

        let loaded: Vec<Result<(bool, Vec<CardDefinition>), DslError>> = files
            .par_iter()
            .map(|path| {
                let (bundle_curated, cards) = Self::load_file_with_flag(path)?;
                Ok((bundle_curated || is_curated_path(path), cards))
            })
            .collect();

        let mut regular_cards = Vec::new();
        let mut curated_cards = Vec::new();

        for item in loaded {
            let (is_curated, cards) = item?;
            if is_curated {
                curated_cards.extend(cards);
            } else {
                regular_cards.extend(cards);
            }
        }

        let mut pool = Self::new();
        pool.cards.reserve(regular_cards.len() + curated_cards.len());
        for card in regular_cards {
            pool.insert_or_replace(card);
        }
        for card in curated_cards {
            pool.insert_or_replace(card);
        }
        Ok(pool)
    }

    /// Load cards from a single `.toml` or `.json` file (supports single card, array, or `CardBundle`).
    pub fn load_file(path: impl AsRef<Path>) -> Result<Vec<CardDefinition>, DslError> {
        let (_, cards) = Self::load_file_with_flag(path.as_ref())?;
        Ok(cards)
    }

    fn load_file_with_flag(path: &Path) -> Result<(bool, Vec<CardDefinition>), DslError> {
        let content = fs::read_to_string(path).map_err(|source| DslError::Io {
            path: path.to_path_buf(),
            source,
        })?;
        let ext = path
            .extension()
            .and_then(|s| s.to_str())
            .unwrap_or_default()
            .to_ascii_lowercase();

        let payload: CardFilePayload = if ext == "toml" {
            toml::from_str(&content).map_err(|source| DslError::TomlParse {
                path: path.to_path_buf(),
                source: Box::new(source),
            })?
        } else {
            serde_json::from_str(&content).map_err(|source| DslError::JsonParse {
                path: path.to_path_buf(),
                source,
            })?
        };

        match payload {
            CardFilePayload::Bundle(b) => Ok((b.curated, b.cards)),
            CardFilePayload::List(v) => Ok((false, v)),
            CardFilePayload::Single(c) => Ok((false, vec![*c])),
        }
    }

    pub fn parse_toml_str(content: &str) -> Result<Vec<CardDefinition>, DslError> {
        let payload: CardFilePayload =
            toml::from_str(content).map_err(|source| DslError::TomlParse {
                path: PathBuf::from("<inline.toml>"),
                source: Box::new(source),
            })?;
        Ok(match payload {
            CardFilePayload::Bundle(b) => b.cards,
            CardFilePayload::List(v) => v,
            CardFilePayload::Single(c) => vec![*c],
        })
    }

    pub fn parse_json_str(content: &str) -> Result<Vec<CardDefinition>, DslError> {
        let payload: CardFilePayload =
            serde_json::from_str(content).map_err(|source| DslError::JsonParse {
                path: PathBuf::from("<inline.json>"),
                source,
            })?;
        Ok(match payload {
            CardFilePayload::Bundle(b) => b.cards,
            CardFilePayload::List(v) => v,
            CardFilePayload::Single(c) => vec![*c],
        })
    }

    /// Insert a card definition, replacing any existing entry with the same normalized name or id.
    pub fn insert_or_replace(&mut self, mut card: CardDefinition) {
        let name_key = normalize_name(&card.name);
        let id_key = card.id.clone();

        if let Some(&existing_idx) = self.by_name.get(&name_key).or_else(|| self.by_id.get(&id_key)) {
            // Preserve printings discovered from auto-migrated sets when a curated card overrides it.
            let existing = &self.cards[existing_idx];
            if card.printings.is_empty() && !existing.printings.is_empty() {
                card.printings = existing.printings.clone();
            }
            if card.java_class.is_none() {
                card.java_class = existing.java_class.clone();
            }
            let old_id = existing.id.clone();
            self.by_id.remove(&old_id);
            self.cards[existing_idx] = card;
            self.by_id.insert(id_key, existing_idx);
            self.by_name.insert(name_key, existing_idx);
            let set_code = self.cards[existing_idx].set_code.to_ascii_uppercase();
            if !set_code.is_empty() {
                let entry = self.by_set.entry(set_code).or_default();
                if !entry.contains(&existing_idx) {
                    entry.push(existing_idx);
                }
            }
            return;
        }

        let idx = self.cards.len();
        let set_code = card.set_code.to_ascii_uppercase();
        let mut set_codes: BTreeSet<String> = BTreeSet::new();
        if !set_code.is_empty() {
            set_codes.insert(set_code);
        }
        for p in &card.printings {
            if !p.set_code.is_empty() {
                set_codes.insert(p.set_code.to_ascii_uppercase());
            }
        }
        for sc in set_codes {
            self.by_set.entry(sc).or_default().push(idx);
        }

        self.by_id.insert(id_key, idx);
        self.by_name.insert(name_key, idx);
        self.cards.push(card);
    }

    pub fn len(&self) -> usize {
        self.cards.len()
    }

    pub fn is_empty(&self) -> bool {
        self.cards.is_empty()
    }

    pub fn all(&self) -> &[CardDefinition] {
        &self.cards
    }

    pub fn get_by_id(&self, id: &str) -> Option<&CardDefinition> {
        self.by_id.get(id).map(|&idx| &self.cards[idx])
    }

    pub fn get_by_name(&self, name: &str) -> Option<&CardDefinition> {
        self.by_name
            .get(&normalize_name(name))
            .map(|&idx| &self.cards[idx])
    }

    pub fn sets(&self) -> Vec<&str> {
        let mut out: Vec<&str> = self.by_set.keys().map(String::as_str).collect();
        out.sort_unstable();
        out
    }

    pub fn cards_in_set(&self, set_code: &str) -> Vec<&CardDefinition> {
        self.by_set
            .get(&set_code.to_ascii_uppercase())
            .map(|idxs| idxs.iter().map(|&i| &self.cards[i]).collect())
            .unwrap_or_default()
    }

    /// Search the catalog with composable filters and pagination.
    pub fn search(&self, query: &CardSearchQuery) -> CardSearchResult<'_> {
        let text_lower = query
            .text
            .as_deref()
            .map(|s| s.trim().to_ascii_lowercase())
            .filter(|s| !s.is_empty());
        let subtype_lower = query
            .subtype
            .as_deref()
            .map(|s| s.trim().to_ascii_lowercase())
            .filter(|s| !s.is_empty());
        let set_upper = query
            .set_code
            .as_deref()
            .map(|s| s.trim().to_ascii_uppercase())
            .filter(|s| !s.is_empty());

        let mut matches: Vec<&CardDefinition> = self
            .cards
            .iter()
            .filter(|card| {
                if let Some(ref q) = text_lower {
                    let hit = card.name.to_ascii_lowercase().contains(q)
                        || card.rules_text.to_ascii_lowercase().contains(q)
                        || card
                            .subtypes
                            .iter()
                            .any(|st| st.to_ascii_lowercase().contains(q))
                        || card
                            .keywords
                            .iter()
                            .any(|kw| kw.to_ascii_lowercase().contains(q));
                    if !hit {
                        return false;
                    }
                }
                if !query.colors.is_empty()
                    && !query.colors.iter().all(|c| card.colors.contains(c))
                {
                    return false;
                }
                if let Some(ct) = query.card_type {
                    if !card.card_types.contains(&ct) {
                        return false;
                    }
                }
                if let Some(st) = query.supertype {
                    if !card.supertypes.contains(&st) {
                        return false;
                    }
                }
                if let Some(ref sub) = subtype_lower {
                    if !card
                        .subtypes
                        .iter()
                        .any(|s| s.to_ascii_lowercase() == *sub)
                    {
                        return false;
                    }
                }
                if let Some(ref sc) = set_upper {
                    let in_primary = card.set_code.eq_ignore_ascii_case(sc);
                    let in_printings = card
                        .printings
                        .iter()
                        .any(|p| p.set_code.eq_ignore_ascii_case(sc));
                    if !in_primary && !in_printings {
                        return false;
                    }
                }
                if let Some(r) = query.rarity {
                    if card.rarity != r {
                        return false;
                    }
                }
                if let Some(min) = query.cmc_min {
                    if card.cmc < min {
                        return false;
                    }
                }
                if let Some(max) = query.cmc_max {
                    if card.cmc > max {
                        return false;
                    }
                }
                if let Some(t) = query.tier {
                    if card.tier != t {
                        return false;
                    }
                }
                true
            })
            .collect();

        matches.sort_by(|a, b| a.name.cmp(&b.name));
        let total = matches.len();
        let offset = query.offset.unwrap_or(0);
        let limit = query.limit.unwrap_or(total);

        let paged = matches.into_iter().skip(offset).take(limit).collect();
        CardSearchResult {
            total,
            cards: paged,
        }
    }
}

fn is_curated_path(path: &Path) -> bool {
    path.components().any(|c| {
        c.as_os_str()
            .to_str()
            .map(|s| s.eq_ignore_ascii_case("curated"))
            .unwrap_or(false)
    })
}

pub fn normalize_name(name: &str) -> String {
    name.trim().to_ascii_lowercase()
}
