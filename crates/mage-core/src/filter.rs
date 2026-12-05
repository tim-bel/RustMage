use crate::ids::{ObjectId, PlayerId, TargetId};
use crate::state::GameState;
use crate::types::{CardType, Color, Keyword, SubType, SuperType, Zone};
use serde::{Deserialize, Serialize};

/// Relative controller predicate for filters.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum ControllerFilter {
    #[default]
    Any,
    You,
    Opponent,
    Player(PlayerId),
}

/// Numeric comparison predicate (e.g. power <= 3, CMC >= 4).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Comparison {
    Equal(i32),
    AtLeast(i32),
    AtMost(i32),
    LessThan(i32),
    GreaterThan(i32),
}

impl Comparison {
    pub fn matches(self, value: i32) -> bool {
        match self {
            Self::Equal(v) => value == v,
            Self::AtLeast(v) => value >= v,
            Self::AtMost(v) => value <= v,
            Self::LessThan(v) => value < v,
            Self::GreaterThan(v) => value > v,
        }
    }
}

/// Composable data-driven predicate matching [`GameObject`](crate::GameObject)s.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct ObjectFilter {
    pub zone: Option<Zone>,
    pub card_types: CardType,
    pub any_card_types: CardType,
    pub excluded_card_types: CardType,
    pub supertypes: SuperType,
    pub excluded_supertypes: SuperType,
    pub subtypes: Vec<SubType>,
    pub colors: Color,
    pub excluded_colors: Color,
    pub controller: ControllerFilter,
    pub tapped: Option<bool>,
    pub attacking: Option<bool>,
    pub blocking: Option<bool>,
    pub is_token: Option<bool>,
    pub has_keyword: Option<Keyword>,
    pub power: Option<Comparison>,
    pub toughness: Option<Comparison>,
    pub cmc: Option<Comparison>,
    pub name: Option<String>,
    pub exclude_source: bool,
    pub not: Vec<ObjectFilter>,
    pub or: Vec<ObjectFilter>,
}

impl ObjectFilter {
    pub fn any() -> Self {
        Self::default()
    }

    pub fn permanent() -> Self {
        Self {
            zone: Some(Zone::Battlefield),
            ..Self::default()
        }
    }

    pub fn nonland_permanent() -> Self {
        Self {
            zone: Some(Zone::Battlefield),
            excluded_card_types: CardType::LAND,
            ..Self::default()
        }
    }

    pub fn creature() -> Self {
        Self {
            zone: Some(Zone::Battlefield),
            card_types: CardType::CREATURE,
            ..Self::default()
        }
    }

    pub fn land() -> Self {
        Self {
            zone: Some(Zone::Battlefield),
            card_types: CardType::LAND,
            ..Self::default()
        }
    }

    pub fn artifact() -> Self {
        Self {
            zone: Some(Zone::Battlefield),
            card_types: CardType::ARTIFACT,
            ..Self::default()
        }
    }

    pub fn enchantment() -> Self {
        Self {
            zone: Some(Zone::Battlefield),
            card_types: CardType::ENCHANTMENT,
            ..Self::default()
        }
    }

    pub fn planeswalker() -> Self {
        Self {
            zone: Some(Zone::Battlefield),
            card_types: CardType::PLANESWALKER,
            ..Self::default()
        }
    }

    pub fn spell() -> Self {
        Self {
            zone: Some(Zone::Stack),
            ..Self::default()
        }
    }

    pub fn card_in_zone(zone: Zone) -> Self {
        Self {
            zone: Some(zone),
            ..Self::default()
        }
    }

    pub fn with_zone(mut self, zone: Zone) -> Self {
        self.zone = Some(zone);
        self
    }

    pub fn with_card_type(mut self, ct: CardType) -> Self {
        self.card_types |= ct;
        self
    }

    pub fn excluding_card_type(mut self, ct: CardType) -> Self {
        self.excluded_card_types |= ct;
        self
    }

    pub fn with_supertype(mut self, st: SuperType) -> Self {
        self.supertypes |= st;
        self
    }

    pub fn with_subtype(mut self, sub: impl Into<SubType>) -> Self {
        self.subtypes.push(sub.into());
        self
    }

    pub fn with_color(mut self, c: Color) -> Self {
        self.colors |= c;
        self
    }

    pub fn excluding_color(mut self, c: Color) -> Self {
        self.excluded_colors |= c;
        self
    }

    pub fn with_controller(mut self, controller: ControllerFilter) -> Self {
        self.controller = controller;
        self
    }

    pub fn tapped(mut self, tapped: bool) -> Self {
        self.tapped = Some(tapped);
        self
    }

    pub fn attacking(mut self, attacking: bool) -> Self {
        self.attacking = Some(attacking);
        self
    }

    pub fn blocking(mut self, blocking: bool) -> Self {
        self.blocking = Some(blocking);
        self
    }

    pub fn with_keyword(mut self, kw: Keyword) -> Self {
        self.has_keyword = Some(kw);
        self
    }

    pub fn with_power(mut self, cmp: Comparison) -> Self {
        self.power = Some(cmp);
        self
    }

    pub fn with_toughness(mut self, cmp: Comparison) -> Self {
        self.toughness = Some(cmp);
        self
    }

    pub fn with_cmc(mut self, cmp: Comparison) -> Self {
        self.cmc = Some(cmp);
        self
    }

    pub fn excluding_source(mut self) -> Self {
        self.exclude_source = true;
        self
    }

    pub fn and_not(mut self, sub: ObjectFilter) -> Self {
        self.not.push(sub);
        self
    }

    pub fn or_match(mut self, sub: ObjectFilter) -> Self {
        self.or.push(sub);
        self
    }
}

/// What kind of entities a target specification can point to.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum TargetFilter {
    Object(ObjectFilter),
    Player(ControllerFilter),
    /// Any creature, planeswalker, or player ("any target").
    AnyTarget,
    /// Any creature or player.
    CreatureOrPlayer,
    /// Any spell on the stack matching the filter.
    Spell(ObjectFilter),
}

/// Complete specification for one target slot of a spell or ability.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TargetSpec {
    pub filter: TargetFilter,
    pub min: usize,
    pub max: usize,
    pub prompt: String,
}

impl TargetSpec {
    pub fn any_target() -> Self {
        Self {
            filter: TargetFilter::AnyTarget,
            min: 1,
            max: 1,
            prompt: "Choose any target".into(),
        }
    }

    pub fn creature() -> Self {
        Self {
            filter: TargetFilter::Object(ObjectFilter::creature()),
            min: 1,
            max: 1,
            prompt: "Choose target creature".into(),
        }
    }

    pub fn creature_you_control() -> Self {
        Self {
            filter: TargetFilter::Object(
                ObjectFilter::creature().with_controller(ControllerFilter::You),
            ),
            min: 1,
            max: 1,
            prompt: "Choose target creature you control".into(),
        }
    }

    pub fn permanent(filter: ObjectFilter, prompt: impl Into<String>) -> Self {
        Self {
            filter: TargetFilter::Object(filter),
            min: 1,
            max: 1,
            prompt: prompt.into(),
        }
    }

    pub fn player() -> Self {
        Self {
            filter: TargetFilter::Player(ControllerFilter::Any),
            min: 1,
            max: 1,
            prompt: "Choose target player".into(),
        }
    }

    pub fn opponent() -> Self {
        Self {
            filter: TargetFilter::Player(ControllerFilter::Opponent),
            min: 1,
            max: 1,
            prompt: "Choose target opponent".into(),
        }
    }

    pub fn spell() -> Self {
        Self {
            filter: TargetFilter::Spell(ObjectFilter::spell()),
            min: 1,
            max: 1,
            prompt: "Choose target spell".into(),
        }
    }
}

/// Evaluate whether `object_id` satisfies `filter` from the perspective of `source_controller`.
pub fn matches_object(
    state: &GameState,
    object_id: ObjectId,
    source_controller: PlayerId,
    source_id: Option<ObjectId>,
    filter: &ObjectFilter,
) -> bool {
    let Some(obj) = state.objects.get(object_id) else {
        return false;
    };

    if filter.exclude_source && source_id == Some(object_id) {
        return false;
    }

    if let Some(zone) = filter.zone {
        if obj.zone != zone {
            return false;
        }
    }

    let eff = &obj.effective;

    if !filter.card_types.is_empty() && !eff.card_types.contains(filter.card_types) {
        return false;
    }
    if !filter.any_card_types.is_empty() && !eff.card_types.intersects(filter.any_card_types) {
        return false;
    }
    if !filter.excluded_card_types.is_empty()
        && eff.card_types.intersects(filter.excluded_card_types)
    {
        return false;
    }
    if !filter.supertypes.is_empty() && !eff.supertypes.contains(filter.supertypes) {
        return false;
    }
    if !filter.excluded_supertypes.is_empty()
        && eff.supertypes.intersects(filter.excluded_supertypes)
    {
        return false;
    }
    if !filter.subtypes.is_empty()
        && !filter.subtypes.iter().any(|req| {
            eff.subtypes
                .iter()
                .any(|sub| sub.eq_ignore_case(req.as_str()))
        })
    {
        return false;
    }
    if !filter.colors.is_empty() && !eff.colors.intersects(filter.colors) {
        return false;
    }
    if !filter.excluded_colors.is_empty() && eff.colors.intersects(filter.excluded_colors) {
        return false;
    }

    let controller_ok = match filter.controller {
        ControllerFilter::Any => true,
        ControllerFilter::You => eff.controller_id == source_controller,
        ControllerFilter::Opponent => eff.controller_id != source_controller,
        ControllerFilter::Player(pid) => eff.controller_id == pid,
    };
    if !controller_ok {
        return false;
    }

    if let Some(tapped) = filter.tapped {
        if obj.tapped != tapped {
            return false;
        }
    }
    if let Some(attacking) = filter.attacking {
        if state.combat.is_attacking(object_id) != attacking {
            return false;
        }
    }
    if let Some(blocking) = filter.blocking {
        if state.combat.is_blocking(object_id) != blocking {
            return false;
        }
    }
    if let Some(is_token) = filter.is_token {
        if obj.is_token != is_token {
            return false;
        }
    }
    if let Some(ref kw) = filter.has_keyword {
        if !eff.keywords.contains(kw) {
            return false;
        }
    }
    if let Some(cmp) = filter.power {
        let Some(p) = eff.power else {
            return false;
        };
        if !cmp.matches(p) {
            return false;
        }
    }
    if let Some(cmp) = filter.toughness {
        let Some(t) = eff.toughness else {
            return false;
        };
        if !cmp.matches(t) {
            return false;
        }
    }
    if let Some(cmp) = filter.cmc {
        if !cmp.matches(obj.mana_cost.cmc() as i32) {
            return false;
        }
    }
    if let Some(ref name) = filter.name {
        if !eff.name.eq_ignore_ascii_case(name) {
            return false;
        }
    }

    for neg in &filter.not {
        if matches_object(state, object_id, source_controller, source_id, neg) {
            return false;
        }
    }

    filter.or.is_empty()
        || filter
            .or
            .iter()
            .any(|alt| matches_object(state, object_id, source_controller, source_id, alt))
}

/// Evaluate whether `target` is a legal target for `spec` (including Hexproof/Shroud checks).
pub fn matches_target(
    state: &GameState,
    target: TargetId,
    source_controller: PlayerId,
    source_id: Option<ObjectId>,
    spec: &TargetSpec,
) -> bool {
    match target {
        TargetId::Player(pid) => {
            let Some(player) = state.players.get(pid) else {
                return false;
            };
            if player.has_lost {
                return false;
            }
            match &spec.filter {
                TargetFilter::Player(cf) => match *cf {
                    ControllerFilter::Any => true,
                    ControllerFilter::You => pid == source_controller,
                    ControllerFilter::Opponent => pid != source_controller,
                    ControllerFilter::Player(req) => pid == req,
                },
                TargetFilter::AnyTarget | TargetFilter::CreatureOrPlayer => true,
                TargetFilter::Object(_) | TargetFilter::Spell(_) => false,
            }
        }
        TargetId::Object(oid) => {
            let Some(obj) = state.objects.get(oid) else {
                return false;
            };
            // Check Shroud & Hexproof on battlefield permanents.
            if obj.zone == Zone::Battlefield {
                if obj.effective.keywords.contains(&Keyword::Shroud) {
                    return false;
                }
                if obj.effective.keywords.contains(&Keyword::Hexproof)
                    && obj.effective.controller_id != source_controller
                {
                    return false;
                }
            }
            match &spec.filter {
                TargetFilter::Object(of) => {
                    matches_object(state, oid, source_controller, source_id, of)
                }
                TargetFilter::Spell(of) => {
                    obj.zone == Zone::Stack
                        && state
                            .stack
                            .iter()
                            .any(|e| e.id == oid && e.is_spell())
                        && matches_object(state, oid, source_controller, source_id, of)
                }
                TargetFilter::AnyTarget => {
                    obj.zone == Zone::Battlefield
                        && obj
                            .effective
                            .card_types
                            .intersects(CardType::CREATURE | CardType::PLANESWALKER)
                }
                TargetFilter::CreatureOrPlayer => {
                    obj.zone == Zone::Battlefield
                        && obj.effective.card_types.contains(CardType::CREATURE)
                }
                TargetFilter::Player(_) => false,
            }
        }
    }
}

/// Enumerate all currently legal targets for `spec`.
pub fn legal_targets(
    state: &GameState,
    source_controller: PlayerId,
    source_id: Option<ObjectId>,
    spec: &TargetSpec,
) -> Vec<TargetId> {
    let mut out = Vec::new();
    for &pid in &state.turn_order {
        let tid = TargetId::Player(pid);
        if matches_target(state, tid, source_controller, source_id, spec) {
            out.push(tid);
        }
    }
    match &spec.filter {
        TargetFilter::Spell(_) => {
            for entry in &state.stack {
                let tid = TargetId::Object(entry.id);
                if matches_target(state, tid, source_controller, source_id, spec) {
                    out.push(tid);
                }
            }
        }
        TargetFilter::Player(_) => {}
        _ => {
            for (oid, _) in &state.objects {
                let tid = TargetId::Object(oid);
                if matches_target(state, tid, source_controller, source_id, spec) {
                    out.push(tid);
                }
            }
        }
    }
    out
}
