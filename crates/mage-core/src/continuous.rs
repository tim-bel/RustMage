use crate::ability::{ActivatedAbilityDef, TriggeredAbilityDef, ValueSpec};
use crate::filter::{matches_object, ObjectFilter};
use crate::ids::{EffectId, ObjectId, PlayerId};
use crate::state::GameState;
use crate::types::{CardType, Color, CounterType, Duration, Keyword, Layer, SubType, SuperType, Zone};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// Target selector for a continuous effect.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ContinuousTarget {
    Single(ObjectId),
    Filter(ObjectFilter),
    /// Applies to the permanent the source Aura/Equipment is attached to.
    AttachedPermanent,
    /// Applies to the source permanent itself.
    Source,
}

/// Specific continuous modification applied during a Rule 613 layer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ContinuousEffectKind {
    // Layer 1a: Copy effects
    CopyObject(ObjectId),
    // Layer 1b: Face-down
    FaceDown { power: i32, toughness: i32 },
    // Layer 2: Control-changing effects
    SetController(PlayerId),
    // Layer 3: Text-changing effects
    ReplaceSubTypeText { from: SubType, to: SubType },
    // Layer 4: Type-changing effects
    AddCardType(CardType),
    SetCardType(CardType),
    AddSubType(SubType),
    SetSubTypes(Vec<SubType>),
    AddSuperType(SuperType),
    // Layer 5: Color-changing effects
    SetColor(Color),
    AddColor(Color),
    // Layer 6: Ability-adding/removing effects
    AddKeyword(Keyword),
    RemoveKeyword(Keyword),
    RemoveAllAbilities,
    GrantActivatedAbility(ActivatedAbilityDef),
    // Layer 7a: Characteristic-defining P/T
    SetBasePtCda { power: ValueSpec, toughness: ValueSpec },
    // Layer 7b: Set base P/T to specific values
    SetBasePt { power: i32, toughness: i32 },
    // Layer 7c: Modify P/T (+X/+Y)
    ModifyPt { power: i32, toughness: i32 },
    // Layer 7e: Switch power and toughness
    SwitchPt,
}

impl ContinuousEffectKind {
    pub fn layer(&self) -> Layer {
        match self {
            Self::CopyObject(_) => Layer::Copy1a,
            Self::FaceDown { .. } => Layer::FaceDown1b,
            Self::SetController(_) => Layer::Control2,
            Self::ReplaceSubTypeText { .. } => Layer::Text3,
            Self::AddCardType(_)
            | Self::SetCardType(_)
            | Self::AddSubType(_)
            | Self::SetSubTypes(_)
            | Self::AddSuperType(_) => Layer::Type4,
            Self::SetColor(_) | Self::AddColor(_) => Layer::Color5,
            Self::AddKeyword(_)
            | Self::RemoveKeyword(_)
            | Self::RemoveAllAbilities
            | Self::GrantActivatedAbility(_) => Layer::Ability6,
            Self::SetBasePtCda { .. } => Layer::PtCda7a,
            Self::SetBasePt { .. } => Layer::PtSet7b,
            Self::ModifyPt { .. } => Layer::PtModify7c,
            Self::SwitchPt => Layer::PtSwitch7e,
        }
    }
}

/// An active continuous effect tracked in `GameState.continuous_effects`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ContinuousEffect {
    pub source_id: Option<ObjectId>,
    pub controller_id: PlayerId,
    pub timestamp: u64,
    pub duration: Duration,
    pub target: ContinuousTarget,
    pub kind: ContinuousEffectKind,
    pub created_turn: u32,
    /// Optional dependency group tag (e.g. `"blood_moon"` or `"urborg"`).
    pub dependency_group: Option<String>,
    /// Optional group tag that this effect depends on (Rule 613.8: applied *after* the dependency).
    pub depends_on: Option<String>,
}

/// Effective (post-layer) characteristics computed for a [`GameObject`](crate::GameObject).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Characteristics {
    pub name: String,
    pub controller_id: PlayerId,
    pub colors: Color,
    pub card_types: CardType,
    pub supertypes: SuperType,
    pub subtypes: Vec<SubType>,
    pub keywords: Vec<Keyword>,
    pub power: Option<i32>,
    pub toughness: Option<i32>,
    pub activated_abilities: Vec<ActivatedAbilityDef>,
    pub triggered_abilities: Vec<TriggeredAbilityDef>,
    pub abilities_removed: bool,
}

#[derive(Debug, Clone)]
struct ActiveLayerEffect {
    source_id: Option<ObjectId>,
    controller_id: PlayerId,
    timestamp: u64,
    target: ContinuousTarget,
    kind: ContinuousEffectKind,
    dependency_group: Option<String>,
    depends_on: Option<String>,
}

/// Recompute effective characteristics for all game objects using the MTG 7-layer pipeline (Rule 613).
pub fn apply_layers(state: &mut GameState) {
    // 1. Reset every object's effective characteristics to its base printed values.
    for (_, obj) in state.objects.iter_mut() {
        obj.reset_effective();
    }

    // 2. Prune transient effects whose source left the battlefield when required.
    let expired: Vec<EffectId> = state
        .continuous_effects
        .iter()
        .filter_map(|(eid, eff)| {
            if matches!(
                eff.duration,
                Duration::WhileOnBattlefield | Duration::UntilSourceLeavesBattlefield
            ) {
                if let Some(src) = eff.source_id {
                    let on_bf = state
                        .objects
                        .get(src)
                        .map(|o| o.zone == Zone::Battlefield)
                        .unwrap_or(false);
                    if !on_bf {
                        return Some(eid);
                    }
                }
            }
            None
        })
        .collect();
    for eid in expired {
        state.continuous_effects.remove(eid);
    }

    // 3. Collect all active effects: transient continuous effects + static abilities on battlefield.
    let mut all_effects: Vec<ActiveLayerEffect> = Vec::new();
    for (_, eff) in &state.continuous_effects {
        all_effects.push(ActiveLayerEffect {
            source_id: eff.source_id,
            controller_id: eff.controller_id,
            timestamp: eff.timestamp,
            target: eff.target.clone(),
            kind: eff.kind.clone(),
            dependency_group: eff.dependency_group.clone(),
            depends_on: eff.depends_on.clone(),
        });
    }

    for &oid in &state.battlefield {
        if let Some(obj) = state.objects.get(oid) {
            for sa in &obj.base_static_abilities {
                all_effects.push(ActiveLayerEffect {
                    source_id: Some(oid),
                    controller_id: obj.base_controller_id,
                    timestamp: obj.timestamp,
                    target: sa.target.clone(),
                    kind: sa.kind.clone(),
                    dependency_group: sa.dependency_group.clone(),
                    depends_on: sa.depends_on.clone(),
                });
            }
        }
    }

    // 4. Execute each layer in strict Rule 613 order.
    let all_object_ids: Vec<ObjectId> = state.objects.keys().collect();

    for layer in Layer::ALL_ORDERED {
        if layer == Layer::PtCounters7d {
            // Apply +1/+1 and -1/-1 counters in Sublayer 7d (and keyword counters in Layer 6 below).
            for &oid in &state.battlefield {
                if let Some(obj) = state.objects.get_mut(oid) {
                    if obj.effective.card_types.contains(CardType::CREATURE) {
                        let plus = obj
                            .counters
                            .get(&CounterType::PlusOnePlusOne)
                            .copied()
                            .unwrap_or(0) as i32;
                        let minus = obj
                            .counters
                            .get(&CounterType::MinusOneMinusOne)
                            .copied()
                            .unwrap_or(0) as i32;
                        let delta = plus - minus;
                        if delta != 0 {
                            if let (Some(p), Some(t)) =
                                (obj.effective.power, obj.effective.toughness)
                            {
                                obj.effective.power = Some(p + delta);
                                obj.effective.toughness = Some(t + delta);
                            }
                        }
                    }
                }
            }
            continue;
        }

        if layer == Layer::Ability6 {
            // Keyword counters grant keywords in Layer 6.
            for &oid in &state.battlefield {
                if let Some(obj) = state.objects.get_mut(oid) {
                    let kw_counters: Vec<Keyword> = obj
                        .counters
                        .iter()
                        .filter_map(|(ct, &count)| {
                            if count > 0 {
                                if let CounterType::Keyword(kw) = ct {
                                    return Some(kw.clone());
                                }
                            }
                            None
                        })
                        .collect();
                    for kw in kw_counters {
                        if !obj.effective.keywords.contains(&kw) {
                            obj.effective.keywords.push(kw);
                        }
                    }
                }
            }
        }

        let mut layer_effects: Vec<ActiveLayerEffect> = all_effects
            .iter()
            .filter(|e| e.kind.layer() == layer)
            .cloned()
            .collect();

        if layer_effects.is_empty() {
            continue;
        }

        // Sort within layer by dependency ordering first, breaking ties / cycles by timestamp (Rule 613.8).
        sort_by_dependency_and_timestamp(&mut layer_effects);

        for eff in &layer_effects {
            // If source had abilities removed in Layer 6, ignore static abilities from it in later layers (Rule 613.6).
            if layer > Layer::Ability6 {
                if let Some(src_id) = eff.source_id {
                    if let Some(src_obj) = state.objects.get(src_id) {
                        if src_obj.effective.abilities_removed
                            && src_obj
                                .base_static_abilities
                                .iter()
                                .any(|sa| sa.kind == eff.kind)
                        {
                            continue;
                        }
                    }
                }
            }

            let targets = resolve_continuous_targets(state, eff, &all_object_ids);
            for oid in targets {
                apply_single_effect(state, oid, eff);
            }
        }
    }
}

/// Topological sort for effects within a single layer based on `dependency_group` / `depends_on`,
/// preserving timestamp order for independent effects and falling back to timestamp order on cycles.
fn sort_by_dependency_and_timestamp(effects: &mut Vec<ActiveLayerEffect>) {
    effects.sort_by_key(|e| e.timestamp);
    if effects.len() <= 1 || !effects.iter().any(|e| e.depends_on.is_some()) {
        return;
    }

    let n = effects.len();
    let mut deps: Vec<BTreeSet<usize>> = vec![BTreeSet::new(); n];
    for (i, eff) in effects.iter().enumerate() {
        if let Some(ref dep_tag) = eff.depends_on {
            for (j, other) in effects.iter().enumerate() {
                if i != j && other.dependency_group.as_deref() == Some(dep_tag.as_str()) {
                    // `i` depends on `j`, so `j` must run before `i`.
                    deps[i].insert(j);
                }
            }
        }
    }

    let mut applied = vec![false; n];
    let mut ordered = Vec::with_capacity(n);

    for _ in 0..n {
        // Pick earliest-timestamp unapplied effect whose dependencies are all satisfied.
        let ready = (0..n).find(|&i| !applied[i] && deps[i].iter().all(|&d| applied[d]));
        let next_idx = ready.unwrap_or_else(|| {
            // Dependency loop (Rule 613.8b): fall back to earliest timestamp.
            (0..n).find(|&i| !applied[i]).unwrap()
        });
        applied[next_idx] = true;
        ordered.push(effects[next_idx].clone());
    }

    *effects = ordered;
}

fn resolve_continuous_targets(
    state: &GameState,
    eff: &ActiveLayerEffect,
    all_object_ids: &[ObjectId],
) -> Vec<ObjectId> {
    match &eff.target {
        ContinuousTarget::Single(oid) => {
            if state.objects.contains_key(*oid) {
                vec![*oid]
            } else {
                Vec::new()
            }
        }
        ContinuousTarget::Source => eff.source_id.into_iter().collect(),
        ContinuousTarget::AttachedPermanent => eff
            .source_id
            .and_then(|sid| state.objects.get(sid))
            .and_then(|o| o.attached_to)
            .into_iter()
            .collect(),
        ContinuousTarget::Filter(filter) => {
            let controller = eff
                .source_id
                .and_then(|sid| state.objects.get(sid))
                .map(|o| o.effective.controller_id)
                .unwrap_or(eff.controller_id);
            all_object_ids
                .iter()
                .copied()
                .filter(|&oid| matches_object(state, oid, controller, eff.source_id, filter))
                .collect()
        }
    }
}

fn apply_single_effect(state: &mut GameState, target_id: ObjectId, eff: &ActiveLayerEffect) {
    match &eff.kind {
        ContinuousEffectKind::CopyObject(copy_src_id) => {
            if let Some(src) = state.objects.get(*copy_src_id).cloned() {
                if let Some(dst) = state.objects.get_mut(target_id) {
                    dst.effective.name = src.name;
                    dst.effective.colors = src.base_colors;
                    dst.effective.card_types = src.base_card_types;
                    dst.effective.supertypes = src.base_supertypes;
                    dst.effective.subtypes = src.base_subtypes;
                    dst.effective.keywords = src.base_keywords;
                    dst.effective.power = src.base_power;
                    dst.effective.toughness = src.base_toughness;
                    dst.effective.activated_abilities = src.base_activated_abilities;
                    dst.effective.triggered_abilities = src.base_triggered_abilities;
                }
            }
        }
        ContinuousEffectKind::FaceDown { power, toughness } => {
            if let Some(dst) = state.objects.get_mut(target_id) {
                dst.effective.name = String::new();
                dst.effective.colors = Color::COLORLESS;
                dst.effective.card_types = CardType::CREATURE;
                dst.effective.supertypes = SuperType::empty();
                dst.effective.subtypes.clear();
                dst.effective.keywords.clear();
                dst.effective.power = Some(*power);
                dst.effective.toughness = Some(*toughness);
                dst.effective.activated_abilities.clear();
                dst.effective.triggered_abilities.clear();
            }
        }
        ContinuousEffectKind::SetController(new_ctrl) => {
            if let Some(dst) = state.objects.get_mut(target_id) {
                dst.effective.controller_id = *new_ctrl;
            }
        }
        ContinuousEffectKind::ReplaceSubTypeText { from, to } => {
            if let Some(dst) = state.objects.get_mut(target_id) {
                for sub in &mut dst.effective.subtypes {
                    if sub.eq_ignore_case(from.as_str()) {
                        *sub = to.clone();
                    }
                }
            }
        }
        ContinuousEffectKind::AddCardType(ct) => {
            if let Some(dst) = state.objects.get_mut(target_id) {
                dst.effective.card_types |= *ct;
            }
        }
        ContinuousEffectKind::SetCardType(ct) => {
            if let Some(dst) = state.objects.get_mut(target_id) {
                dst.effective.card_types = *ct;
            }
        }
        ContinuousEffectKind::AddSubType(sub) => {
            if let Some(dst) = state.objects.get_mut(target_id) {
                if !dst
                    .effective
                    .subtypes
                    .iter()
                    .any(|s| s.eq_ignore_case(sub.as_str()))
                {
                    dst.effective.subtypes.push(sub.clone());
                }
            }
        }
        ContinuousEffectKind::SetSubTypes(subs) => {
            if let Some(dst) = state.objects.get_mut(target_id) {
                dst.effective.subtypes = subs.clone();
            }
        }
        ContinuousEffectKind::AddSuperType(st) => {
            if let Some(dst) = state.objects.get_mut(target_id) {
                dst.effective.supertypes |= *st;
            }
        }
        ContinuousEffectKind::SetColor(color) => {
            if let Some(dst) = state.objects.get_mut(target_id) {
                dst.effective.colors = *color;
            }
        }
        ContinuousEffectKind::AddColor(color) => {
            if let Some(dst) = state.objects.get_mut(target_id) {
                dst.effective.colors |= *color;
            }
        }
        ContinuousEffectKind::AddKeyword(kw) => {
            if let Some(dst) = state.objects.get_mut(target_id) {
                if !dst.effective.keywords.contains(kw) {
                    dst.effective.keywords.push(kw.clone());
                }
            }
        }
        ContinuousEffectKind::RemoveKeyword(kw) => {
            if let Some(dst) = state.objects.get_mut(target_id) {
                dst.effective.keywords.retain(|k| k != kw);
            }
        }
        ContinuousEffectKind::RemoveAllAbilities => {
            if let Some(dst) = state.objects.get_mut(target_id) {
                dst.effective.keywords.clear();
                dst.effective.activated_abilities.clear();
                dst.effective.triggered_abilities.clear();
                dst.effective.abilities_removed = true;
            }
        }
        ContinuousEffectKind::GrantActivatedAbility(ab) => {
            if let Some(dst) = state.objects.get_mut(target_id) {
                dst.effective.activated_abilities.push(ab.clone());
            }
        }
        ContinuousEffectKind::SetBasePtCda { power, toughness } => {
            let p = eval_cda_value(state, eff.controller_id, eff.source_id, power);
            let t = eval_cda_value(state, eff.controller_id, eff.source_id, toughness);
            if let Some(dst) = state.objects.get_mut(target_id) {
                dst.effective.power = Some(p);
                dst.effective.toughness = Some(t);
            }
        }
        ContinuousEffectKind::SetBasePt { power, toughness } => {
            if let Some(dst) = state.objects.get_mut(target_id) {
                dst.effective.power = Some(*power);
                dst.effective.toughness = Some(*toughness);
            }
        }
        ContinuousEffectKind::ModifyPt { power, toughness } => {
            if let Some(dst) = state.objects.get_mut(target_id) {
                if let (Some(p), Some(t)) = (dst.effective.power, dst.effective.toughness) {
                    dst.effective.power = Some(p + *power);
                    dst.effective.toughness = Some(t + *toughness);
                }
            }
        }
        ContinuousEffectKind::SwitchPt => {
            if let Some(dst) = state.objects.get_mut(target_id) {
                let p = dst.effective.power;
                let t = dst.effective.toughness;
                dst.effective.power = t;
                dst.effective.toughness = p;
            }
        }
    }
}

fn eval_cda_value(
    state: &GameState,
    controller: PlayerId,
    source_id: Option<ObjectId>,
    spec: &ValueSpec,
) -> i32 {
    match spec {
        ValueSpec::Fixed(n) => *n,
        ValueSpec::X => 0,
        ValueSpec::SourcePower => source_id
            .and_then(|id| state.objects.get(id))
            .and_then(|o| o.effective.power)
            .unwrap_or(0),
        ValueSpec::CountMatching(filter) => state
            .objects
            .keys()
            .filter(|&oid| matches_object(state, oid, controller, source_id, filter))
            .count() as i32,
    }
}

/// Helper map grouping legendary permanents per player by name (for SBA 704.5j).
pub(crate) fn find_legend_rule_violations(state: &GameState) -> Vec<(PlayerId, String, Vec<ObjectId>)> {
    let mut by_owner_name: BTreeMap<(PlayerId, String), Vec<ObjectId>> = BTreeMap::new();
    for &oid in &state.battlefield {
        if let Some(obj) = state.objects.get(oid) {
            if obj.effective.supertypes.contains(SuperType::LEGENDARY) && !obj.effective.name.is_empty() {
                by_owner_name
                    .entry((obj.effective.controller_id, obj.effective.name.clone()))
                    .or_default()
                    .push(oid);
            }
        }
    }
    by_owner_name
        .into_iter()
        .filter(|(_, ids)| ids.len() >= 2)
        .map(|((pid, name), ids)| (pid, name, ids))
        .collect()
}
