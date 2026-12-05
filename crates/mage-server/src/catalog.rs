//! Card catalog search adapter bridging HTTP query parameters to `mage_dsl::CardPool`.

use mage_dsl::{CardPool, CardSearchQuery as DslQuery, CardType, Color};
use mage_protocol::{CardCatalogEntry, CardSearchQuery, CardSearchResponse};

/// Executes a catalog search against `pool` using REST query parameters.
pub fn search_catalog(pool: &CardPool, query: &CardSearchQuery) -> CardSearchResponse {
    let limit = query.limit.unwrap_or(50).clamp(1, 200);
    let offset = query.offset.unwrap_or(0);

    let mut dsl_colors = Vec::new();
    let mut require_colorless = false;
    if let Some(color_str) = &query.color {
        for tok in color_str
            .split([',', ' ', '|'])
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            if tok.eq_ignore_ascii_case("C") || tok.eq_ignore_ascii_case("COLORLESS") {
                require_colorless = true;
            } else if let Some(c) = Color::from_str_loose(tok) {
                dsl_colors.push(c);
            }
        }
    }

    let card_type = query
        .card_type
        .as_deref()
        .and_then(CardType::from_java_enum);

    if require_colorless && dsl_colors.is_empty() {
        // Run unfiltered by color in mage-dsl, then keep only colorless cards.
        let dsl_query = DslQuery {
            text: query.q.clone().filter(|s| !s.trim().is_empty()),
            colors: vec![],
            card_type,
            set_code: query.set.clone().filter(|s| !s.trim().is_empty()),
            cmc_min: query.cmc_min,
            cmc_max: query.cmc_max,
            limit: Some(usize::MAX),
            offset: Some(0),
            ..Default::default()
        };
        let raw = pool.search(&dsl_query);
        let filtered: Vec<_> = raw
            .cards
            .into_iter()
            .filter(|c| c.colors.is_empty())
            .collect();
        let total = filtered.len();
        let cards = filtered
            .into_iter()
            .skip(offset)
            .take(limit)
            .map(CardCatalogEntry::from_card_def)
            .collect();
        return CardSearchResponse { total, cards };
    }

    let dsl_query = DslQuery {
        text: query.q.clone().filter(|s| !s.trim().is_empty()),
        colors: dsl_colors,
        card_type,
        set_code: query.set.clone().filter(|s| !s.trim().is_empty()),
        cmc_min: query.cmc_min,
        cmc_max: query.cmc_max,
        limit: Some(limit),
        offset: Some(offset),
        ..Default::default()
    };

    let result = pool.search(&dsl_query);
    CardSearchResponse {
        total: result.total,
        cards: result
            .cards
            .into_iter()
            .map(CardCatalogEntry::from_card_def)
            .collect(),
    }
}
