//! Mana cost parsing, mana value (CMC) calculation, and color derivation.

use crate::schema::Color;
use thiserror::Error;

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum ManaParseError {
    #[error("unclosed '{{' in mana cost: {0}")]
    UnclosedBrace(String),
    #[error("unexpected '}}' in mana cost: {0}")]
    UnexpectedCloseBrace(String),
    #[error("empty mana symbol '{{}}' in mana cost: {0}")]
    EmptySymbol(String),
    #[error("invalid mana symbol '{{{symbol}}}' in mana cost: {cost}")]
    InvalidSymbol { symbol: String, cost: String },
    #[error("stray characters outside braces in mana cost: {0}")]
    StrayCharacters(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ManaSymbol {
    Generic(u32),
    White,
    Blue,
    Black,
    Red,
    Green,
    Colorless,
    Snow,
    Variable(char), // X, Y, Z
    Hybrid(Vec<Color>),
    TwoGenericHybrid(Color),
    Phyrexian(Color),
    PhyrexianHybrid(Color, Color),
    ColorlessHybrid(Color),
    HalfColor(Color),
}

impl ManaSymbol {
    pub fn cmc_value(&self) -> u32 {
        match self {
            ManaSymbol::Generic(n) => *n,
            ManaSymbol::Variable(_) => 0,
            ManaSymbol::TwoGenericHybrid(_) => 2,
            ManaSymbol::White
            | ManaSymbol::Blue
            | ManaSymbol::Black
            | ManaSymbol::Red
            | ManaSymbol::Green
            | ManaSymbol::Colorless
            | ManaSymbol::Snow
            | ManaSymbol::Hybrid(_)
            | ManaSymbol::Phyrexian(_)
            | ManaSymbol::PhyrexianHybrid(_, _)
            | ManaSymbol::ColorlessHybrid(_)
            | ManaSymbol::HalfColor(_) => 1,
        }
    }

    pub fn colors(&self) -> Vec<Color> {
        match self {
            ManaSymbol::White => vec![Color::W],
            ManaSymbol::Blue => vec![Color::U],
            ManaSymbol::Black => vec![Color::B],
            ManaSymbol::Red => vec![Color::R],
            ManaSymbol::Green => vec![Color::G],
            ManaSymbol::Hybrid(cs) => cs.clone(),
            ManaSymbol::TwoGenericHybrid(c)
            | ManaSymbol::Phyrexian(c)
            | ManaSymbol::ColorlessHybrid(c)
            | ManaSymbol::HalfColor(c) => vec![*c],
            ManaSymbol::PhyrexianHybrid(a, b) => vec![*a, *b],
            ManaSymbol::Generic(_)
            | ManaSymbol::Colorless
            | ManaSymbol::Snow
            | ManaSymbol::Variable(_) => vec![],
        }
    }
}

fn parse_color_char(s: &str) -> Option<Color> {
    match s {
        "W" => Some(Color::W),
        "U" => Some(Color::U),
        "B" => Some(Color::B),
        "R" => Some(Color::R),
        "G" => Some(Color::G),
        _ => None,
    }
}

/// Parse an MTG mana cost string such as `"{2}{U}{U}"`, `"{X}{R}"`, `"{W/P}"`, or `""`.
/// Split/double-faced costs separated by `" // "` are also accepted by summing/parsing tokens.
pub fn parse_mana_cost(cost: &str) -> Result<Vec<ManaSymbol>, ManaParseError> {
    let trimmed = cost.trim();
    if trimmed.is_empty() {
        return Ok(Vec::new());
    }

    let mut symbols = Vec::new();
    let mut chars = trimmed.chars().peekable();

    while let Some(ch) = chars.next() {
        if ch.is_whitespace() || ch == '/' {
            continue;
        }
        if ch == '}' {
            return Err(ManaParseError::UnexpectedCloseBrace(cost.to_string()));
        }
        if ch != '{' {
            return Err(ManaParseError::StrayCharacters(cost.to_string()));
        }

        let mut token = String::new();
        let mut closed = false;
        for c in chars.by_ref() {
            if c == '}' {
                closed = true;
                break;
            }
            token.push(c);
        }
        if !closed {
            return Err(ManaParseError::UnclosedBrace(cost.to_string()));
        }
        if token.is_empty() {
            return Err(ManaParseError::EmptySymbol(cost.to_string()));
        }

        symbols.push(parse_symbol(&token, cost)?);
    }

    Ok(symbols)
}

fn parse_symbol(token: &str, full_cost: &str) -> Result<ManaSymbol, ManaParseError> {
    let upper = token.to_ascii_uppercase();

    if let Ok(n) = upper.parse::<u32>() {
        return Ok(ManaSymbol::Generic(n));
    }

    match upper.as_str() {
        "W" => return Ok(ManaSymbol::White),
        "U" => return Ok(ManaSymbol::Blue),
        "B" => return Ok(ManaSymbol::Black),
        "R" => return Ok(ManaSymbol::Red),
        "G" => return Ok(ManaSymbol::Green),
        "C" => return Ok(ManaSymbol::Colorless),
        "S" => return Ok(ManaSymbol::Snow),
        "X" => return Ok(ManaSymbol::Variable('X')),
        "Y" => return Ok(ManaSymbol::Variable('Y')),
        "Z" => return Ok(ManaSymbol::Variable('Z')),
        "HW" => return Ok(ManaSymbol::HalfColor(Color::W)),
        "HU" => return Ok(ManaSymbol::HalfColor(Color::U)),
        "HB" => return Ok(ManaSymbol::HalfColor(Color::B)),
        "HR" => return Ok(ManaSymbol::HalfColor(Color::R)),
        "HG" => return Ok(ManaSymbol::HalfColor(Color::G)),
        _ => {}
    }

    if upper.contains('/') {
        let parts: Vec<&str> = upper.split('/').collect();
        match parts.as_slice() {
            ["2", c] => {
                if let Some(col) = parse_color_char(c) {
                    return Ok(ManaSymbol::TwoGenericHybrid(col));
                }
            }
            ["C", c] | [c, "C"] => {
                if let Some(col) = parse_color_char(c) {
                    return Ok(ManaSymbol::ColorlessHybrid(col));
                }
            }
            [c, "P"] | ["P", c] => {
                if let Some(col) = parse_color_char(c) {
                    return Ok(ManaSymbol::Phyrexian(col));
                }
            }
            [a, b] => {
                if let (Some(ca), Some(cb)) = (parse_color_char(a), parse_color_char(b)) {
                    return Ok(ManaSymbol::Hybrid(vec![ca, cb]));
                }
            }
            [a, b, "P"] => {
                if let (Some(ca), Some(cb)) = (parse_color_char(a), parse_color_char(b)) {
                    return Ok(ManaSymbol::PhyrexianHybrid(ca, cb));
                }
            }
            _ => {}
        }
    }

    Err(ManaParseError::InvalidSymbol {
        symbol: token.to_string(),
        cost: full_cost.to_string(),
    })
}

/// Compute converted mana cost (mana value) from a mana cost string.
/// Returns 0 on empty string or invalid cost (use `parse_mana_cost` for strict validation).
pub fn compute_cmc(cost: &str) -> u32 {
    parse_mana_cost(cost)
        .map(|syms| syms.iter().map(ManaSymbol::cmc_value).sum())
        .unwrap_or(0)
}

/// Derive canonical WUBRG-ordered colors from a mana cost string.
pub fn derive_colors_from_mana_cost(cost: &str) -> Vec<Color> {
    let Ok(syms) = parse_mana_cost(cost) else {
        return Vec::new();
    };
    let mut flags = [false; 5];
    for sym in syms {
        for c in sym.colors() {
            flags[c.wubrg_index()] = true;
        }
    }
    let mut out = Vec::new();
    for (idx, present) in flags.into_iter().enumerate() {
        if present {
            out.push(Color::from_wubrg_index(idx));
        }
    }
    out
}

/// Merge and deduplicate colors in canonical WUBRG order.
pub fn normalize_colors(colors: impl IntoIterator<Item = Color>) -> Vec<Color> {
    let mut flags = [false; 5];
    for c in colors {
        flags[c.wubrg_index()] = true;
    }
    let mut out = Vec::new();
    for (idx, present) in flags.into_iter().enumerate() {
        if present {
            out.push(Color::from_wubrg_index(idx));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_standard_and_hybrid_costs() {
        assert_eq!(compute_cmc(""), 0);
        assert_eq!(compute_cmc("{R}"), 1);
        assert_eq!(compute_cmc("{3}{W}{W}"), 5);
        assert_eq!(compute_cmc("{X}{R}{R}"), 2);
        assert_eq!(compute_cmc("{2/W}{U/B}{G/P}{B/G/P}"), 5);
        assert_eq!(compute_cmc("{C}{C}{S}"), 3);

        assert_eq!(
            derive_colors_from_mana_cost("{2}{G}{W}{U}"),
            vec![Color::W, Color::U, Color::G]
        );
        assert_eq!(derive_colors_from_mana_cost("{1}{C}"), vec![]);
    }

    #[test]
    fn rejects_malformed_costs() {
        assert!(parse_mana_cost("{R").is_err());
        assert!(parse_mana_cost("R}").is_err());
        assert!(parse_mana_cost("{}").is_err());
        assert!(parse_mana_cost("{Q}").is_err());
    }
}
