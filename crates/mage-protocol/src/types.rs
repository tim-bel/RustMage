//! Shared scalar enums, deck types, format descriptors, and REST API payloads.

use serde::{Deserialize, Serialize};

/// Five Magic mana colors plus colorless.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ManaColor {
    W,
    U,
    B,
    R,
    G,
    C,
}

impl ManaColor {
    pub fn as_str(&self) -> &'static str {
        match self {
            ManaColor::W => "W",
            ManaColor::U => "U",
            ManaColor::B => "B",
            ManaColor::R => "R",
            ManaColor::G => "G",
            ManaColor::C => "C",
        }
    }

    pub fn from_char(c: char) -> Option<Self> {
        match c.to_ascii_uppercase() {
            'W' => Some(ManaColor::W),
            'U' => Some(ManaColor::U),
            'B' => Some(ManaColor::B),
            'R' => Some(ManaColor::R),
            'G' => Some(ManaColor::G),
            'C' => Some(ManaColor::C),
            _ => None,
        }
    }
}

/// Supported deck construction and match formats.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DeckFormat {
    Standard,
    Modern,
    Commander,
    Limited,
    Freeform,
}

impl DeckFormat {
    pub fn info(&self) -> FormatInfo {
        match self {
            DeckFormat::Standard => FormatInfo {
                id: DeckFormat::Standard,
                name: "Standard".to_string(),
                min_deck_size: 60,
                max_copies: 4,
                singleton: false,
                starting_life: 20,
            },
            DeckFormat::Modern => FormatInfo {
                id: DeckFormat::Modern,
                name: "Modern".to_string(),
                min_deck_size: 60,
                max_copies: 4,
                singleton: false,
                starting_life: 20,
            },
            DeckFormat::Commander => FormatInfo {
                id: DeckFormat::Commander,
                name: "Commander".to_string(),
                min_deck_size: 100,
                max_copies: 1,
                singleton: true,
                starting_life: 40,
            },
            DeckFormat::Limited => FormatInfo {
                id: DeckFormat::Limited,
                name: "Limited".to_string(),
                min_deck_size: 40,
                max_copies: 99,
                singleton: false,
                starting_life: 20,
            },
            DeckFormat::Freeform => FormatInfo {
                id: DeckFormat::Freeform,
                name: "Freeform".to_string(),
                min_deck_size: 1,
                max_copies: 99,
                singleton: false,
                starting_life: 20,
            },
        }
    }

    pub fn all() -> Vec<FormatInfo> {
        vec![
            DeckFormat::Standard.info(),
            DeckFormat::Modern.info(),
            DeckFormat::Commander.info(),
            DeckFormat::Limited.info(),
            DeckFormat::Freeform.info(),
        ]
    }
}

/// AI opponent difficulty level.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum AiDifficulty {
    Easy,
    #[default]
    Medium,
    Hard,
}

/// Lifecycle state of a lobby table.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TableStatus {
    Waiting,
    Ready,
    InProgress,
    Finished,
}

/// Metadata describing a supported Magic format.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FormatInfo {
    pub id: DeckFormat,
    pub name: String,
    pub min_deck_size: u32,
    pub max_copies: u32,
    pub singleton: bool,
    pub starting_life: i32,
}

/// Single line entry in a decklist.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeckCardEntry {
    pub name: String,
    pub quantity: u32,
    #[serde(default)]
    pub set_code: Option<String>,
}

/// Complete decklist submitted for validation or play.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeckList {
    pub name: String,
    pub format: DeckFormat,
    #[serde(default)]
    pub mainboard: Vec<DeckCardEntry>,
    #[serde(default)]
    pub sideboard: Vec<DeckCardEntry>,
    #[serde(default)]
    pub commander: Option<String>,
}

impl DeckList {
    pub fn mainboard_count(&self) -> u32 {
        self.mainboard.iter().map(|e| e.quantity).sum()
    }

    pub fn sideboard_count(&self) -> u32 {
        self.sideboard.iter().map(|e| e.quantity).sum()
    }

    /// Expands mainboard entries into a flat list of card names.
    pub fn expand_mainboard(&self) -> Vec<String> {
        let mut cards = Vec::with_capacity(self.mainboard_count() as usize);
        for entry in &self.mainboard {
            for _ in 0..entry.quantity {
                cards.push(entry.name.clone());
            }
        }
        cards
    }
}

/// A single deck legality issue returned by format validation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeckValidationError {
    pub kind: String,
    #[serde(default)]
    pub card_name: Option<String>,
    pub message: String,
}

/// Result of validating a deck against a format's rules.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeckValidationResult {
    pub valid: bool,
    pub format: DeckFormat,
    pub mainboard_count: u32,
    pub sideboard_count: u32,
    pub errors: Vec<DeckValidationError>,
}

/// Card metadata served by the deckbuilder catalog endpoints.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CardCatalogEntry {
    pub id: String,
    pub name: String,
    pub set_code: String,
    pub collector_number: String,
    pub mana_cost: String,
    pub cmc: u32,
    pub colors: Vec<ManaColor>,
    pub card_types: Vec<String>,
    pub subtypes: Vec<String>,
    pub supertypes: Vec<String>,
    pub rules_text: String,
    pub keywords: Vec<String>,
    #[serde(default)]
    pub power: Option<String>,
    #[serde(default)]
    pub toughness: Option<String>,
    #[serde(default)]
    pub loyalty: Option<String>,
    pub rarity: String,
    pub tier: u8,
}

// --- REST Payloads ---

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HealthResponse {
    pub status: String,
    pub version: String,
    pub card_count: usize,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct CardSearchQuery {
    pub q: Option<String>,
    pub color: Option<String>,
    pub card_type: Option<String>,
    pub set: Option<String>,
    pub cmc_min: Option<u32>,
    pub cmc_max: Option<u32>,
    pub limit: Option<usize>,
    pub offset: Option<usize>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CardSearchResponse {
    pub total: usize,
    pub cards: Vec<CardCatalogEntry>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FormatsResponse {
    pub formats: Vec<FormatInfo>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PresetDecksResponse {
    pub decks: Vec<DeckList>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ValidateDeckRequest {
    pub format: DeckFormat,
    pub deck: DeckList,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ImportDeckRequest {
    pub text: String,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub format: Option<DeckFormat>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ImportDeckResponse {
    pub deck: DeckList,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReplayResponse {
    pub game_id: String,
    pub entries: Vec<crate::views::GameLogEntry>,
}
