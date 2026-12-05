use crate::error::{CoreError, CoreResult};
use bitflags::bitflags;
use serde::{Deserialize, Serialize};
use std::fmt;

bitflags! {
    /// MTG object colors (bitflags for fast union/intersection/matching).
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Default, Serialize, Deserialize)]
    pub struct Color: u8 {
        const WHITE = 0b0000_0001;
        const BLUE  = 0b0000_0010;
        const BLACK = 0b0000_0100;
        const RED   = 0b0000_1000;
        const GREEN = 0b0001_0000;
        const ALL   = Self::WHITE.bits() | Self::BLUE.bits() | Self::BLACK.bits() | Self::RED.bits() | Self::GREEN.bits();
    }
}

impl Color {
    pub const COLORLESS: Color = Color::empty();

    pub fn is_colorless(self) -> bool {
        self.is_empty()
    }

    pub fn is_multicolored(self) -> bool {
        self.bits().count_ones() >= 2
    }

    pub fn color_count(self) -> u32 {
        self.bits().count_ones()
    }

    pub fn from_char(c: char) -> Option<Self> {
        match c.to_ascii_uppercase() {
            'W' => Some(Color::WHITE),
            'U' => Some(Color::BLUE),
            'B' => Some(Color::BLACK),
            'R' => Some(Color::RED),
            'G' => Some(Color::GREEN),
            _ => None,
        }
    }

    pub fn from_mana_color(mc: ManaColor) -> Self {
        match mc {
            ManaColor::White => Color::WHITE,
            ManaColor::Blue => Color::BLUE,
            ManaColor::Black => Color::BLACK,
            ManaColor::Red => Color::RED,
            ManaColor::Green => Color::GREEN,
            ManaColor::Colorless => Color::COLORLESS,
        }
    }

    pub fn to_mana_colors(self) -> Vec<ManaColor> {
        let mut out = Vec::new();
        if self.contains(Color::WHITE) {
            out.push(ManaColor::White);
        }
        if self.contains(Color::BLUE) {
            out.push(ManaColor::Blue);
        }
        if self.contains(Color::BLACK) {
            out.push(ManaColor::Black);
        }
        if self.contains(Color::RED) {
            out.push(ManaColor::Red);
        }
        if self.contains(Color::GREEN) {
            out.push(ManaColor::Green);
        }
        out
    }
}

/// Individual mana colors including colorless (`C`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum ManaColor {
    #[serde(rename = "W")]
    White,
    #[serde(rename = "U")]
    Blue,
    #[serde(rename = "B")]
    Black,
    #[serde(rename = "R")]
    Red,
    #[serde(rename = "G")]
    Green,
    #[serde(rename = "C")]
    Colorless,
}

impl ManaColor {
    pub fn from_char(c: char) -> Option<Self> {
        match c.to_ascii_uppercase() {
            'W' => Some(Self::White),
            'U' => Some(Self::Blue),
            'B' => Some(Self::Black),
            'R' => Some(Self::Red),
            'G' => Some(Self::Green),
            'C' => Some(Self::Colorless),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::White => "W",
            Self::Blue => "U",
            Self::Black => "B",
            Self::Red => "R",
            Self::Green => "G",
            Self::Colorless => "C",
        }
    }
}

impl fmt::Display for ManaColor {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

bitflags! {
    /// MTG card types (mirrors `mage.constants.CardType`).
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Default, Serialize, Deserialize)]
    pub struct CardType: u32 {
        const ARTIFACT     = 1 << 0;
        const BATTLE       = 1 << 1;
        const CONSPIRACY   = 1 << 2;
        const CREATURE     = 1 << 3;
        const DUNGEON      = 1 << 4;
        const ENCHANTMENT  = 1 << 5;
        const INSTANT      = 1 << 6;
        const LAND         = 1 << 7;
        const PHENOMENON   = 1 << 8;
        const PLANE        = 1 << 9;
        const PLANESWALKER = 1 << 10;
        const SCHEME       = 1 << 11;
        const SORCERY      = 1 << 12;
        const KINDRED      = 1 << 13;
        const VANGUARD     = 1 << 14;
    }
}

impl CardType {
    pub const PERMANENT_TYPES: CardType = CardType::ARTIFACT
        .union(CardType::BATTLE)
        .union(CardType::CREATURE)
        .union(CardType::ENCHANTMENT)
        .union(CardType::LAND)
        .union(CardType::PLANESWALKER);

    pub fn is_permanent_type(self) -> bool {
        self.intersects(Self::PERMANENT_TYPES)
    }

    pub fn parse_name(name: &str) -> Option<Self> {
        match name.trim().to_ascii_lowercase().as_str() {
            "artifact" => Some(Self::ARTIFACT),
            "battle" => Some(Self::BATTLE),
            "conspiracy" => Some(Self::CONSPIRACY),
            "creature" => Some(Self::CREATURE),
            "dungeon" => Some(Self::DUNGEON),
            "enchantment" => Some(Self::ENCHANTMENT),
            "instant" => Some(Self::INSTANT),
            "land" => Some(Self::LAND),
            "phenomenon" => Some(Self::PHENOMENON),
            "plane" => Some(Self::PLANE),
            "planeswalker" => Some(Self::PLANESWALKER),
            "scheme" => Some(Self::SCHEME),
            "sorcery" => Some(Self::SORCERY),
            "kindred" | "tribal" => Some(Self::KINDRED),
            "vanguard" => Some(Self::VANGUARD),
            _ => None,
        }
    }

    pub fn to_names(self) -> Vec<&'static str> {
        let table: &[(CardType, &str)] = &[
            (Self::ARTIFACT, "Artifact"),
            (Self::BATTLE, "Battle"),
            (Self::CONSPIRACY, "Conspiracy"),
            (Self::CREATURE, "Creature"),
            (Self::DUNGEON, "Dungeon"),
            (Self::ENCHANTMENT, "Enchantment"),
            (Self::INSTANT, "Instant"),
            (Self::LAND, "Land"),
            (Self::PHENOMENON, "Phenomenon"),
            (Self::PLANE, "Plane"),
            (Self::PLANESWALKER, "Planeswalker"),
            (Self::SCHEME, "Scheme"),
            (Self::SORCERY, "Sorcery"),
            (Self::KINDRED, "Kindred"),
            (Self::VANGUARD, "Vanguard"),
        ];
        table
            .iter()
            .filter_map(|(flag, name)| self.contains(*flag).then_some(*name))
            .collect()
    }
}

bitflags! {
    /// MTG supertypes (mirrors `mage.constants.SuperType`).
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Default, Serialize, Deserialize)]
    pub struct SuperType: u8 {
        const BASIC     = 1 << 0;
        const ELITE     = 1 << 1;
        const LEGENDARY = 1 << 2;
        const ONGOING   = 1 << 3;
        const SNOW      = 1 << 4;
        const WORLD     = 1 << 5;
    }
}

impl SuperType {
    pub fn parse_name(name: &str) -> Option<Self> {
        match name.trim().to_ascii_lowercase().as_str() {
            "basic" => Some(Self::BASIC),
            "elite" => Some(Self::ELITE),
            "legendary" => Some(Self::LEGENDARY),
            "ongoing" => Some(Self::ONGOING),
            "snow" => Some(Self::SNOW),
            "world" => Some(Self::WORLD),
            _ => None,
        }
    }

    pub fn to_names(self) -> Vec<&'static str> {
        let table: &[(SuperType, &str)] = &[
            (Self::BASIC, "Basic"),
            (Self::ELITE, "Elite"),
            (Self::LEGENDARY, "Legendary"),
            (Self::ONGOING, "Ongoing"),
            (Self::SNOW, "Snow"),
            (Self::WORLD, "World"),
        ];
        table
            .iter()
            .filter_map(|(flag, name)| self.contains(*flag).then_some(*name))
            .collect()
    }
}

/// Extensible card subtype (e.g. "Mountain", "Goblin", "Aura", "Equipment").
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct SubType(pub String);

impl SubType {
    pub fn new(name: impl Into<String>) -> Self {
        Self(name.into())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    pub fn eq_ignore_case(&self, other: &str) -> bool {
        self.0.eq_ignore_ascii_case(other)
    }

    pub fn plains() -> Self {
        Self("Plains".into())
    }
    pub fn island() -> Self {
        Self("Island".into())
    }
    pub fn swamp() -> Self {
        Self("Swamp".into())
    }
    pub fn mountain() -> Self {
        Self("Mountain".into())
    }
    pub fn forest() -> Self {
        Self("Forest".into())
    }
    pub fn aura() -> Self {
        Self("Aura".into())
    }
    pub fn equipment() -> Self {
        Self("Equipment".into())
    }
}

impl From<&str> for SubType {
    fn from(s: &str) -> Self {
        Self(s.to_string())
    }
}

impl fmt::Display for SubType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// Core keyword abilities recognized directly by the rules engine.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Keyword {
    Flying,
    FirstStrike,
    DoubleStrike,
    Deathtouch,
    Haste,
    Hexproof,
    Indestructible,
    Lifelink,
    Menace,
    Reach,
    Trample,
    Vigilance,
    Defender,
    Flash,
    Shroud,
    Prowess,
    Ward(u32),
    ProtectionFrom(Color),
    Custom(String),
}

impl Keyword {
    pub fn from_name(name: &str) -> Self {
        let lower = name.trim().to_ascii_lowercase();
        match lower.as_str() {
            "flying" => Self::Flying,
            "first strike" | "first_strike" | "firststrike" => Self::FirstStrike,
            "double strike" | "double_strike" | "doublestrike" => Self::DoubleStrike,
            "deathtouch" => Self::Deathtouch,
            "haste" => Self::Haste,
            "hexproof" => Self::Hexproof,
            "indestructible" => Self::Indestructible,
            "lifelink" => Self::Lifelink,
            "menace" => Self::Menace,
            "reach" => Self::Reach,
            "trample" => Self::Trample,
            "vigilance" => Self::Vigilance,
            "defender" => Self::Defender,
            "flash" => Self::Flash,
            "shroud" => Self::Shroud,
            "prowess" => Self::Prowess,
            _ => Self::Custom(name.trim().to_string()),
        }
    }

    pub fn display_name(&self) -> String {
        match self {
            Self::Flying => "Flying".into(),
            Self::FirstStrike => "First strike".into(),
            Self::DoubleStrike => "Double strike".into(),
            Self::Deathtouch => "Deathtouch".into(),
            Self::Haste => "Haste".into(),
            Self::Hexproof => "Hexproof".into(),
            Self::Indestructible => "Indestructible".into(),
            Self::Lifelink => "Lifelink".into(),
            Self::Menace => "Menace".into(),
            Self::Reach => "Reach".into(),
            Self::Trample => "Trample".into(),
            Self::Vigilance => "Vigilance".into(),
            Self::Defender => "Defender".into(),
            Self::Flash => "Flash".into(),
            Self::Shroud => "Shroud".into(),
            Self::Prowess => "Prowess".into(),
            Self::Ward(n) => format!("Ward {{{n}}}"),
            Self::ProtectionFrom(c) => format!("Protection from {c:?}"),
            Self::Custom(s) => s.clone(),
        }
    }
}

/// MTG game zones (mirrors `mage.constants.Zone`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Zone {
    Library,
    Hand,
    Battlefield,
    Graveyard,
    Stack,
    Exile,
    Command,
    Outside,
}

impl Zone {
    pub fn is_public(self) -> bool {
        matches!(
            self,
            Zone::Battlefield | Zone::Graveyard | Zone::Stack | Zone::Exile | Zone::Command
        )
    }
}

/// Turn phases (mirrors `mage.constants.TurnPhase`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Phase {
    Beginning,
    PrecombatMain,
    Combat,
    PostcombatMain,
    End,
}

impl Phase {
    pub fn is_main(self) -> bool {
        matches!(self, Phase::PrecombatMain | Phase::PostcombatMain)
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Beginning => "Beginning",
            Self::PrecombatMain => "Precombat Main",
            Self::Combat => "Combat",
            Self::PostcombatMain => "Postcombat Main",
            Self::End => "End",
        }
    }
}

impl fmt::Display for Phase {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Turn steps (mirrors `mage.constants.PhaseStep`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Step {
    Untap,
    Upkeep,
    Draw,
    PrecombatMain,
    BeginCombat,
    DeclareAttackers,
    DeclareBlockers,
    FirstStrikeCombatDamage,
    CombatDamage,
    EndOfCombat,
    PostcombatMain,
    EndStep,
    Cleanup,
}

impl Step {
    pub fn phase(self) -> Phase {
        match self {
            Self::Untap | Self::Upkeep | Self::Draw => Phase::Beginning,
            Self::PrecombatMain => Phase::PrecombatMain,
            Self::BeginCombat
            | Self::DeclareAttackers
            | Self::DeclareBlockers
            | Self::FirstStrikeCombatDamage
            | Self::CombatDamage
            | Self::EndOfCombat => Phase::Combat,
            Self::PostcombatMain => Phase::PostcombatMain,
            Self::EndStep | Self::Cleanup => Phase::End,
        }
    }

    pub fn has_priority(self) -> bool {
        !matches!(self, Self::Untap | Self::Cleanup)
    }

    pub fn next(self) -> Option<Step> {
        match self {
            Self::Untap => Some(Self::Upkeep),
            Self::Upkeep => Some(Self::Draw),
            Self::Draw => Some(Self::PrecombatMain),
            Self::PrecombatMain => Some(Self::BeginCombat),
            Self::BeginCombat => Some(Self::DeclareAttackers),
            Self::DeclareAttackers => Some(Self::DeclareBlockers),
            Self::DeclareBlockers => Some(Self::FirstStrikeCombatDamage),
            Self::FirstStrikeCombatDamage => Some(Self::CombatDamage),
            Self::CombatDamage => Some(Self::EndOfCombat),
            Self::EndOfCombat => Some(Self::PostcombatMain),
            Self::PostcombatMain => Some(Self::EndStep),
            Self::EndStep => Some(Self::Cleanup),
            Self::Cleanup => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Untap => "Untap",
            Self::Upkeep => "Upkeep",
            Self::Draw => "Draw",
            Self::PrecombatMain => "Precombat Main",
            Self::BeginCombat => "Begin Combat",
            Self::DeclareAttackers => "Declare Attackers",
            Self::DeclareBlockers => "Declare Blockers",
            Self::FirstStrikeCombatDamage => "First Strike Combat Damage",
            Self::CombatDamage => "Combat Damage",
            Self::EndOfCombat => "End of Combat",
            Self::PostcombatMain => "Postcombat Main",
            Self::EndStep => "End Step",
            Self::Cleanup => "Cleanup",
        }
    }
}

impl fmt::Display for Step {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Counter types placed on permanents or players.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum CounterType {
    PlusOnePlusOne,
    MinusOneMinusOne,
    Loyalty,
    Poison,
    Charge,
    Energy,
    Time,
    Shield,
    Stun,
    Finality,
    Keyword(Keyword),
    Custom(String),
}

impl CounterType {
    pub fn name(&self) -> String {
        match self {
            Self::PlusOnePlusOne => "+1/+1".into(),
            Self::MinusOneMinusOne => "-1/-1".into(),
            Self::Loyalty => "loyalty".into(),
            Self::Poison => "poison".into(),
            Self::Charge => "charge".into(),
            Self::Energy => "energy".into(),
            Self::Time => "time".into(),
            Self::Shield => "shield".into(),
            Self::Stun => "stun".into(),
            Self::Finality => "finality".into(),
            Self::Keyword(k) => k.display_name().to_ascii_lowercase(),
            Self::Custom(s) => s.clone(),
        }
    }
}

/// Duration for continuous and replacement effects (mirrors `mage.constants.Duration`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Duration {
    OneUse,
    UntilEndOfTurn,
    UntilEndOfCombat,
    WhileOnBattlefield,
    UntilSourceLeavesBattlefield,
    UntilYourNextTurn,
    EndOfGame,
}

/// MTG 7-layer continuous effect ordering (Rule 613 + XMage `Layer`/`SubLayer`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Layer {
    Copy1a = 0,
    FaceDown1b = 1,
    Control2 = 2,
    Text3 = 3,
    Type4 = 4,
    Color5 = 5,
    Ability6 = 6,
    PtCda7a = 7,
    PtSet7b = 8,
    PtModify7c = 9,
    PtCounters7d = 10,
    PtSwitch7e = 11,
}

impl Layer {
    pub const ALL_ORDERED: [Layer; 12] = [
        Layer::Copy1a,
        Layer::FaceDown1b,
        Layer::Control2,
        Layer::Text3,
        Layer::Type4,
        Layer::Color5,
        Layer::Ability6,
        Layer::PtCda7a,
        Layer::PtSet7b,
        Layer::PtModify7c,
        Layer::PtCounters7d,
        Layer::PtSwitch7e,
    ];
}

/// A single symbol within a [`ManaCost`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ManaSymbol {
    Generic(u32),
    White,
    Blue,
    Black,
    Red,
    Green,
    Colorless,
    X,
    Hybrid(ManaColor, ManaColor),
    Phyrexian(ManaColor),
    Snow,
}

impl ManaSymbol {
    pub fn cmc(self) -> u32 {
        match self {
            Self::Generic(n) => n,
            Self::X => 0,
            Self::White
            | Self::Blue
            | Self::Black
            | Self::Red
            | Self::Green
            | Self::Colorless
            | Self::Hybrid(_, _)
            | Self::Phyrexian(_)
            | Self::Snow => 1,
        }
    }

    pub fn color(self) -> Color {
        match self {
            Self::White => Color::WHITE,
            Self::Blue => Color::BLUE,
            Self::Black => Color::BLACK,
            Self::Red => Color::RED,
            Self::Green => Color::GREEN,
            Self::Hybrid(a, b) => Color::from_mana_color(a) | Color::from_mana_color(b),
            Self::Phyrexian(c) => Color::from_mana_color(c),
            Self::Generic(_) | Self::Colorless | Self::X | Self::Snow => Color::COLORLESS,
        }
    }
}

impl fmt::Display for ManaSymbol {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Generic(n) => write!(f, "{{{n}}}"),
            Self::White => f.write_str("{W}"),
            Self::Blue => f.write_str("{U}"),
            Self::Black => f.write_str("{B}"),
            Self::Red => f.write_str("{R}"),
            Self::Green => f.write_str("{G}"),
            Self::Colorless => f.write_str("{C}"),
            Self::X => f.write_str("{X}"),
            Self::Hybrid(a, b) => write!(f, "{{{a}/{b}}}"),
            Self::Phyrexian(c) => write!(f, "{{{c}/P}}"),
            Self::Snow => f.write_str("{S}"),
        }
    }
}

/// Structured mana cost parsed from MTG brace notation like `"{2}{R}{R}"`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub struct ManaCost {
    pub symbols: Vec<ManaSymbol>,
}

impl ManaCost {
    pub fn zero() -> Self {
        Self {
            symbols: Vec::new(),
        }
    }

    pub fn from_symbols(symbols: Vec<ManaSymbol>) -> Self {
        Self { symbols }
    }

    /// Parse standard MTG mana cost strings such as `"{2}{U}{U}"`, `"{X}{R}"`, `"{W/U}"`, `"{B/P}"`, or `""`.
    pub fn parse(input: &str) -> CoreResult<Self> {
        let trimmed = input.trim();
        if trimmed.is_empty() {
            return Ok(Self::zero());
        }
        let mut symbols = Vec::new();
        let mut chars = trimmed.chars().peekable();
        while let Some(ch) = chars.next() {
            if ch.is_whitespace() {
                continue;
            }
            if ch == '{' {
                let mut token = String::new();
                let mut closed = false;
                for inner in chars.by_ref() {
                    if inner == '}' {
                        closed = true;
                        break;
                    }
                    token.push(inner);
                }
                if !closed || token.is_empty() {
                    return Err(CoreError::InvalidManaCost(input.to_string()));
                }
                symbols.push(Self::parse_token(&token, input)?);
            } else {
                // Support compact notation like "2RR" as a convenience fallback.
                if ch.is_ascii_digit() {
                    let mut num = String::from(ch);
                    while let Some(&next) = chars.peek() {
                        if next.is_ascii_digit() {
                            num.push(chars.next().unwrap());
                        } else {
                            break;
                        }
                    }
                    let n: u32 = num
                        .parse()
                        .map_err(|_| CoreError::InvalidManaCost(input.to_string()))?;
                    symbols.push(ManaSymbol::Generic(n));
                } else {
                    symbols.push(Self::parse_token(&ch.to_string(), input)?);
                }
            }
        }
        Ok(Self { symbols })
    }

    fn parse_token(token: &str, full: &str) -> CoreResult<ManaSymbol> {
        let up = token.trim().to_ascii_uppercase();
        if let Ok(n) = up.parse::<u32>() {
            return Ok(ManaSymbol::Generic(n));
        }
        match up.as_str() {
            "W" => Ok(ManaSymbol::White),
            "U" => Ok(ManaSymbol::Blue),
            "B" => Ok(ManaSymbol::Black),
            "R" => Ok(ManaSymbol::Red),
            "G" => Ok(ManaSymbol::Green),
            "C" => Ok(ManaSymbol::Colorless),
            "X" => Ok(ManaSymbol::X),
            "S" => Ok(ManaSymbol::Snow),
            _ => {
                if let Some((a, b)) = up.split_once('/') {
                    if b == "P" {
                        let mc = a
                            .chars()
                            .next()
                            .and_then(ManaColor::from_char)
                            .ok_or_else(|| CoreError::InvalidManaCost(full.to_string()))?;
                        return Ok(ManaSymbol::Phyrexian(mc));
                    }
                    if a == "2" {
                        // Twobrid {2/W} treated as generic/color hybrid; approximate as color hybrid with colorless
                        let mc = b
                            .chars()
                            .next()
                            .and_then(ManaColor::from_char)
                            .ok_or_else(|| CoreError::InvalidManaCost(full.to_string()))?;
                        return Ok(ManaSymbol::Hybrid(ManaColor::Colorless, mc));
                    }
                    let ca = a
                        .chars()
                        .next()
                        .and_then(ManaColor::from_char)
                        .ok_or_else(|| CoreError::InvalidManaCost(full.to_string()))?;
                    let cb = b
                        .chars()
                        .next()
                        .and_then(ManaColor::from_char)
                        .ok_or_else(|| CoreError::InvalidManaCost(full.to_string()))?;
                    Ok(ManaSymbol::Hybrid(ca, cb))
                } else {
                    Err(CoreError::InvalidManaCost(full.to_string()))
                }
            }
        }
    }

    pub fn cmc(&self) -> u32 {
        self.symbols.iter().map(|s| s.cmc()).sum()
    }

    pub fn cmc_with_x(&self, x_value: u32) -> u32 {
        self.symbols
            .iter()
            .map(|s| match s {
                ManaSymbol::X => x_value,
                other => other.cmc(),
            })
            .sum()
    }

    pub fn colors(&self) -> Color {
        self.symbols
            .iter()
            .fold(Color::COLORLESS, |acc, s| acc | s.color())
    }

    pub fn has_x(&self) -> bool {
        self.symbols.iter().any(|s| matches!(s, ManaSymbol::X))
    }

    pub fn is_empty(&self) -> bool {
        self.symbols.is_empty()
    }
}

impl fmt::Display for ManaCost {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for sym in &self.symbols {
            write!(f, "{sym}")?;
        }
        Ok(())
    }
}

/// A player's floating mana pool.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct ManaPool {
    pub white: u32,
    pub blue: u32,
    pub black: u32,
    pub red: u32,
    pub green: u32,
    pub colorless: u32,
}

impl ManaPool {
    pub fn empty() -> Self {
        Self::default()
    }

    pub fn single(color: ManaColor, amount: u32) -> Self {
        let mut pool = Self::default();
        pool.add(color, amount);
        pool
    }

    pub fn add(&mut self, color: ManaColor, amount: u32) {
        let slot = self.slot_mut(color);
        *slot = slot.saturating_add(amount);
    }

    pub fn add_pool(&mut self, other: &ManaPool) {
        self.white = self.white.saturating_add(other.white);
        self.blue = self.blue.saturating_add(other.blue);
        self.black = self.black.saturating_add(other.black);
        self.red = self.red.saturating_add(other.red);
        self.green = self.green.saturating_add(other.green);
        self.colorless = self.colorless.saturating_add(other.colorless);
    }

    pub fn get(&self, color: ManaColor) -> u32 {
        match color {
            ManaColor::White => self.white,
            ManaColor::Blue => self.blue,
            ManaColor::Black => self.black,
            ManaColor::Red => self.red,
            ManaColor::Green => self.green,
            ManaColor::Colorless => self.colorless,
        }
    }

    fn slot_mut(&mut self, color: ManaColor) -> &mut u32 {
        match color {
            ManaColor::White => &mut self.white,
            ManaColor::Blue => &mut self.blue,
            ManaColor::Black => &mut self.black,
            ManaColor::Red => &mut self.red,
            ManaColor::Green => &mut self.green,
            ManaColor::Colorless => &mut self.colorless,
        }
    }

    pub fn total(&self) -> u32 {
        self.white
            .saturating_add(self.blue)
            .saturating_add(self.black)
            .saturating_add(self.red)
            .saturating_add(self.green)
            .saturating_add(self.colorless)
    }

    pub fn clear(&mut self) {
        *self = Self::default();
    }

    /// Check whether this pool can pay `cost` (with `X = x_value`).
    pub fn can_pay(&self, cost: &ManaCost, x_value: u32) -> bool {
        let mut copy = *self;
        copy.pay(cost, x_value).is_ok()
    }

    /// Deduct `cost` (with `X = x_value`) from this pool atomically.
    pub fn pay(&mut self, cost: &ManaCost, x_value: u32) -> CoreResult<()> {
        let mut working = *self;
        let mut generic_needed: u32 = 0;
        let mut hybrids: Vec<(ManaColor, ManaColor)> = Vec::new();

        // Step 1: pay strict colored & colorless symbols first.
        for sym in &cost.symbols {
            match *sym {
                ManaSymbol::White | ManaSymbol::Phyrexian(ManaColor::White) => {
                    if working.white == 0 {
                        return Err(CoreError::InsufficientMana);
                    }
                    working.white -= 1;
                }
                ManaSymbol::Blue | ManaSymbol::Phyrexian(ManaColor::Blue) => {
                    if working.blue == 0 {
                        return Err(CoreError::InsufficientMana);
                    }
                    working.blue -= 1;
                }
                ManaSymbol::Black | ManaSymbol::Phyrexian(ManaColor::Black) => {
                    if working.black == 0 {
                        return Err(CoreError::InsufficientMana);
                    }
                    working.black -= 1;
                }
                ManaSymbol::Red | ManaSymbol::Phyrexian(ManaColor::Red) => {
                    if working.red == 0 {
                        return Err(CoreError::InsufficientMana);
                    }
                    working.red -= 1;
                }
                ManaSymbol::Green | ManaSymbol::Phyrexian(ManaColor::Green) => {
                    if working.green == 0 {
                        return Err(CoreError::InsufficientMana);
                    }
                    working.green -= 1;
                }
                ManaSymbol::Colorless | ManaSymbol::Phyrexian(ManaColor::Colorless) => {
                    if working.colorless == 0 {
                        return Err(CoreError::InsufficientMana);
                    }
                    working.colorless -= 1;
                }
                ManaSymbol::Generic(n) => {
                    generic_needed = generic_needed.saturating_add(n);
                }
                ManaSymbol::X => {
                    generic_needed = generic_needed.saturating_add(x_value);
                }
                ManaSymbol::Snow => {
                    generic_needed = generic_needed.saturating_add(1);
                }
                ManaSymbol::Hybrid(a, b) => {
                    hybrids.push((a, b));
                }
            }
        }

        // Step 2: pay hybrid symbols using backtracking so optimal allocation succeeds.
        if !Self::pay_hybrids(&mut working, &hybrids) {
            return Err(CoreError::InsufficientMana);
        }

        // Step 3: pay generic mana (prefer colorless first, then abundant colors).
        if working.total() < generic_needed {
            return Err(CoreError::InsufficientMana);
        }
        let mut rem = generic_needed;
        for color in [
            ManaColor::Colorless,
            ManaColor::White,
            ManaColor::Blue,
            ManaColor::Black,
            ManaColor::Red,
            ManaColor::Green,
        ] {
            if rem == 0 {
                break;
            }
            let avail = working.get(color);
            let spend = avail.min(rem);
            *working.slot_mut(color) -= spend;
            rem -= spend;
        }

        *self = working;
        Ok(())
    }

    fn pay_hybrids(pool: &mut ManaPool, hybrids: &[(ManaColor, ManaColor)]) -> bool {
        let Some((&(a, b), rest)) = hybrids.split_first() else {
            return true;
        };
        for choice in [a, b] {
            if pool.get(choice) > 0 {
                *pool.slot_mut(choice) -= 1;
                if Self::pay_hybrids(pool, rest) {
                    return true;
                }
                *pool.slot_mut(choice) += 1;
            }
        }
        false
    }
}
