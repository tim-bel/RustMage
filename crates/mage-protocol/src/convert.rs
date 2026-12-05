//! Conversions between `mage-core` engine types and `mage-protocol` JSON views/actions.

use crate::messages::{ChoiceResponse, PlayerAction};
use crate::types::ManaColor;
use crate::views::{
    CardView, CombatPairView, CounterView, GameLogEntry, GameView, LegalActionHint, ManaPoolView,
    PendingChoiceView, PermanentView, PlayerView, StackObjectView,
};

impl From<mage_core::ManaColor> for ManaColor {
    fn from(c: mage_core::ManaColor) -> Self {
        match c {
            mage_core::ManaColor::White => ManaColor::W,
            mage_core::ManaColor::Blue => ManaColor::U,
            mage_core::ManaColor::Black => ManaColor::B,
            mage_core::ManaColor::Red => ManaColor::R,
            mage_core::ManaColor::Green => ManaColor::G,
            mage_core::ManaColor::Colorless => ManaColor::C,
        }
    }
}

impl From<ManaColor> for mage_core::ManaColor {
    fn from(c: ManaColor) -> Self {
        match c {
            ManaColor::W => mage_core::ManaColor::White,
            ManaColor::U => mage_core::ManaColor::Blue,
            ManaColor::B => mage_core::ManaColor::Black,
            ManaColor::R => mage_core::ManaColor::Red,
            ManaColor::G => mage_core::ManaColor::Green,
            ManaColor::C => mage_core::ManaColor::Colorless,
        }
    }
}

/// Converts a `mage_core::Phase` to the canonical wire `snake_case` phase string.
pub fn phase_to_wire(phase: mage_core::Phase) -> &'static str {
    match phase {
        mage_core::Phase::Beginning => "beginning",
        mage_core::Phase::PrecombatMain => "precombat_main",
        mage_core::Phase::Combat => "combat",
        mage_core::Phase::PostcombatMain => "postcombat_main",
        mage_core::Phase::End => "ending",
    }
}

/// Converts a `mage_core::Step` to the canonical wire `snake_case` step string.
pub fn step_to_wire(step: mage_core::Step) -> &'static str {
    match step {
        mage_core::Step::Untap => "untap",
        mage_core::Step::Upkeep => "upkeep",
        mage_core::Step::Draw => "draw",
        mage_core::Step::PrecombatMain => "main1",
        mage_core::Step::BeginCombat => "begin_combat",
        mage_core::Step::DeclareAttackers => "declare_attackers",
        mage_core::Step::DeclareBlockers => "declare_blockers",
        mage_core::Step::FirstStrikeCombatDamage => "first_strike_damage",
        mage_core::Step::CombatDamage => "combat_damage",
        mage_core::Step::EndOfCombat => "end_combat",
        mage_core::Step::PostcombatMain => "main2",
        mage_core::Step::EndStep => "end_step",
        mage_core::Step::Cleanup => "cleanup",
    }
}

impl GameLogEntry {
    pub fn from_core(entry: &mage_core::LogEntry) -> Self {
        Self {
            seq: entry.seq,
            turn: entry.turn,
            phase: phase_to_wire(entry.phase).to_string(),
            text: entry.text.clone(),
        }
    }
}

fn card_view_from_object(oid: mage_core::ObjectId, obj: &mage_core::GameObject) -> CardView {
    let eff = &obj.effective;
    CardView {
        object_id: mage_core::object_id_to_string(oid),
        name: eff.name.clone(),
        mana_cost: obj.mana_cost.to_string(),
        cmc: obj.mana_cost.cmc(),
        colors: eff
            .colors
            .to_mana_colors()
            .into_iter()
            .map(ManaColor::from)
            .collect(),
        card_types: eff
            .card_types
            .to_names()
            .into_iter()
            .map(str::to_owned)
            .collect(),
        subtypes: eff.subtypes.iter().map(|s| s.as_str().to_owned()).collect(),
        supertypes: eff
            .supertypes
            .to_names()
            .into_iter()
            .map(str::to_owned)
            .collect(),
        rules_text: obj.rules_text.clone(),
        keywords: eff.keywords.iter().map(|k| k.display_name()).collect(),
        power: eff.power,
        toughness: eff.toughness,
        loyalty: obj.base_loyalty,
        set_code: obj.set_code.clone(),
        owner_id: mage_core::player_id_to_string(obj.owner_id),
        controller_id: mage_core::player_id_to_string(eff.controller_id),
    }
}

fn permanent_view_from_object(
    oid: mage_core::ObjectId,
    obj: &mage_core::GameObject,
    combat: &mage_core::CombatState,
) -> PermanentView {
    let eff = &obj.effective;
    let loyalty = obj
        .counters
        .get(&mage_core::CounterType::Loyalty)
        .map(|&n| n as i32)
        .or(obj.base_loyalty);

    PermanentView {
        object_id: mage_core::object_id_to_string(oid),
        name: eff.name.clone(),
        mana_cost: obj.mana_cost.to_string(),
        cmc: obj.mana_cost.cmc(),
        colors: eff
            .colors
            .to_mana_colors()
            .into_iter()
            .map(ManaColor::from)
            .collect(),
        card_types: eff
            .card_types
            .to_names()
            .into_iter()
            .map(str::to_owned)
            .collect(),
        subtypes: eff.subtypes.iter().map(|s| s.as_str().to_owned()).collect(),
        supertypes: eff
            .supertypes
            .to_names()
            .into_iter()
            .map(str::to_owned)
            .collect(),
        rules_text: obj.rules_text.clone(),
        keywords: eff.keywords.iter().map(|k| k.display_name()).collect(),
        power: eff.power,
        toughness: eff.toughness,
        base_power: obj.base_power,
        base_toughness: obj.base_toughness,
        damage: obj.damage_marked,
        loyalty,
        tapped: obj.tapped,
        summoning_sick: obj.summoning_sick,
        attacking: combat.is_attacking(oid),
        blocking: combat.is_blocking(oid),
        counters: obj
            .counters
            .iter()
            .filter(|(_, &count)| count > 0)
            .map(|(kind, &count)| CounterView {
                kind: kind.name(),
                count,
            })
            .collect(),
        attached_to: obj.attached_to.map(mage_core::object_id_to_string),
        attachments: obj
            .attachments
            .iter()
            .copied()
            .map(mage_core::object_id_to_string)
            .collect(),
        owner_id: mage_core::player_id_to_string(obj.owner_id),
        controller_id: mage_core::player_id_to_string(eff.controller_id),
        is_token: obj.is_token,
    }
}

fn pending_choice_from_core(
    state: &mage_core::GameState,
    choice: &mage_core::PendingChoice,
) -> PendingChoiceView {
    let choice_id = choice.id.to_string();
    let player_id = mage_core::player_id_to_string(choice.player_id);

    match &choice.kind {
        mage_core::ChoiceKind::Priority => {
            let legal_actions = state
                .legal_actions(choice.player_id)
                .into_iter()
                .map(|la| LegalActionHint {
                    kind: la.kind,
                    object_id: la.object_id.map(mage_core::object_id_to_string),
                    ability_index: la.ability_index,
                    label: la.label,
                    requires_target: la.requires_target,
                })
                .collect();
            PendingChoiceView::Priority {
                choice_id,
                player_id,
                legal_actions,
            }
        }
        mage_core::ChoiceKind::Mulligan {
            mulligan_count,
            cards_to_bottom,
        } => PendingChoiceView::Mulligan {
            choice_id,
            player_id,
            mulligan_count: (*mulligan_count).min(u8::MAX as u32) as u8,
            cards_to_bottom: (*cards_to_bottom).min(u8::MAX as usize) as u8,
        },
        mage_core::ChoiceKind::DeclareAttackers {
            eligible_attackers,
            valid_defenders,
        } => PendingChoiceView::DeclareAttackers {
            choice_id,
            player_id,
            eligible_attacker_ids: eligible_attackers
                .iter()
                .copied()
                .map(mage_core::object_id_to_string)
                .collect(),
            valid_defender_ids: valid_defenders.iter().map(ToString::to_string).collect(),
        },
        mage_core::ChoiceKind::DeclareBlockers {
            eligible_blockers,
            attackers,
        } => PendingChoiceView::DeclareBlockers {
            choice_id,
            player_id,
            eligible_blocker_ids: eligible_blockers
                .iter()
                .copied()
                .map(mage_core::object_id_to_string)
                .collect(),
            attacker_ids: attackers
                .iter()
                .copied()
                .map(mage_core::object_id_to_string)
                .collect(),
        },
        mage_core::ChoiceKind::ChooseTargets {
            prompt,
            min,
            max,
            valid_targets,
        } => PendingChoiceView::ChooseTargets {
            choice_id,
            player_id,
            prompt: prompt.clone(),
            min: *min,
            max: *max,
            valid_target_ids: valid_targets.iter().map(ToString::to_string).collect(),
        },
        mage_core::ChoiceKind::ChooseObjects {
            prompt,
            min,
            max,
            candidates,
            ..
        } => PendingChoiceView::ChooseObjects {
            choice_id,
            player_id,
            prompt: prompt.clone(),
            min: *min,
            max: *max,
            candidate_ids: candidates
                .iter()
                .copied()
                .map(mage_core::object_id_to_string)
                .collect(),
        },
        mage_core::ChoiceKind::ChooseYesNo { prompt } => PendingChoiceView::ChooseYesNo {
            choice_id,
            player_id,
            prompt: prompt.clone(),
        },
        mage_core::ChoiceKind::ChooseOption { prompt, options } => PendingChoiceView::ChooseOption {
            choice_id,
            player_id,
            prompt: prompt.clone(),
            options: options.clone(),
        },
        mage_core::ChoiceKind::ChooseColor { prompt } => PendingChoiceView::ChooseColor {
            choice_id,
            player_id,
            prompt: prompt.clone(),
        },
        mage_core::ChoiceKind::ChooseNumber { prompt, min, max } => {
            PendingChoiceView::ChooseNumber {
                choice_id,
                player_id,
                prompt: prompt.clone(),
                min: (*min).max(0) as u32,
                max: (*max).max(0) as u32,
            }
        }
    }
}

impl GameView {
    /// Builds a strictly redacted `GameView` directly from a live `mage_core::GameState`.
    ///
    /// Hidden-zone security invariants:
    /// - Only `viewer_id`'s own hand contains `CardView` items; opponents' and spectators'
    ///   views always receive an empty `hand` vec while preserving `hand_count`.
    /// - Libraries are only exposed as `library_count` (never card identities).
    /// - `pending_choice` is only included when `choice.player_id == viewer_id`.
    pub fn from_state(
        game_id: impl Into<String>,
        state: &mage_core::GameState,
        viewer_id: Option<mage_core::PlayerId>,
    ) -> Self {
        let mut players = Vec::with_capacity(state.turn_order.len());

        for &pid in &state.turn_order {
            let Some(player) = state.players.get(pid) else {
                continue;
            };
            let is_viewer = viewer_id == Some(pid);

            let hand = if is_viewer {
                player
                    .hand
                    .iter()
                    .filter_map(|&oid| {
                        state
                            .objects
                            .get(oid)
                            .map(|obj| card_view_from_object(oid, obj))
                    })
                    .collect()
            } else {
                Vec::new()
            };

            let battlefield = state
                .battlefield_for_player(pid)
                .into_iter()
                .filter_map(|oid| {
                    state
                        .objects
                        .get(oid)
                        .map(|obj| permanent_view_from_object(oid, obj, &state.combat))
                })
                .collect();

            let graveyard = player
                .graveyard
                .iter()
                .filter_map(|&oid| {
                    state
                        .objects
                        .get(oid)
                        .map(|obj| card_view_from_object(oid, obj))
                })
                .collect();

            let exile = player
                .exile
                .iter()
                .filter_map(|&oid| {
                    state
                        .objects
                        .get(oid)
                        .map(|obj| card_view_from_object(oid, obj))
                })
                .collect();

            let command = player
                .command
                .iter()
                .filter_map(|&oid| {
                    state
                        .objects
                        .get(oid)
                        .map(|obj| card_view_from_object(oid, obj))
                })
                .collect();

            players.push(PlayerView {
                player_id: mage_core::player_id_to_string(pid),
                name: player.name.clone(),
                is_ai: player.is_ai,
                life: player.life,
                poison: player.poison,
                has_lost: player.has_lost,
                library_count: player.library.len(),
                hand_count: player.hand.len(),
                hand,
                battlefield,
                graveyard,
                exile,
                command,
                mana_pool: ManaPoolView {
                    w: player.mana_pool.white,
                    u: player.mana_pool.blue,
                    b: player.mana_pool.black,
                    r: player.mana_pool.red,
                    g: player.mana_pool.green,
                    c: player.mana_pool.colorless,
                },
                lands_played_this_turn: player.lands_played_this_turn,
                max_lands_per_turn: player.max_lands_per_turn,
            });
        }

        let stack = state
            .stack
            .iter()
            .map(|entry| StackObjectView {
                object_id: mage_core::object_id_to_string(entry.id),
                source_object_id: Some(mage_core::object_id_to_string(entry.source_id)),
                name: entry.name.clone(),
                controller_id: mage_core::player_id_to_string(entry.controller_id),
                is_ability: entry.is_ability(),
                rules_text: entry.rules_text.clone(),
                mana_cost: entry.mana_cost.to_string(),
                targets: entry.targets.iter().map(ToString::to_string).collect(),
            })
            .collect();

        let combat = state
            .combat
            .attackers
            .iter()
            .map(|a| CombatPairView {
                attacker_id: mage_core::object_id_to_string(a.attacker_id),
                defender_id: a.defender.to_string(),
                blocker_ids: a
                    .blockers
                    .iter()
                    .copied()
                    .map(mage_core::object_id_to_string)
                    .collect(),
            })
            .collect();

        let pending_choice = state.pending_choice.as_ref().and_then(|choice| {
            if viewer_id == Some(choice.player_id) {
                Some(pending_choice_from_core(state, choice))
            } else {
                None
            }
        });

        let active_player_id = state
            .active_player()
            .map(mage_core::player_id_to_string)
            .unwrap_or_default();

        let priority_player_id = state.priority_player().map(mage_core::player_id_to_string);
        let winner_id = state.winner.map(mage_core::player_id_to_string);
        let log = state.log.iter().map(GameLogEntry::from_core).collect();

        Self {
            game_id: game_id.into(),
            turn_number: state.turn_number,
            phase: phase_to_wire(state.phase).to_string(),
            step: step_to_wire(state.step).to_string(),
            active_player_id,
            priority_player_id,
            viewer_player_id: viewer_id.map(mage_core::player_id_to_string),
            players,
            stack,
            combat,
            pending_choice,
            game_over: state.game_over,
            winner_id,
            log,
        }
    }
}

fn parse_oid(s: &str) -> Result<mage_core::ObjectId, String> {
    mage_core::parse_object_id(s).ok_or_else(|| format!("Invalid object_id '{s}'"))
}

fn parse_tid(s: &str) -> Result<mage_core::TargetId, String> {
    mage_core::TargetId::parse_str(s).ok_or_else(|| format!("Invalid target_id '{s}'"))
}

impl ChoiceResponse {
    pub fn to_core(&self) -> Result<mage_core::ChoiceResponse, String> {
        Ok(match self {
            ChoiceResponse::YesNo { accepted } => mage_core::ChoiceResponse::YesNo(*accepted),
            ChoiceResponse::SelectObjects { object_ids } => {
                let ids = object_ids
                    .iter()
                    .map(|s| parse_oid(s))
                    .collect::<Result<Vec<_>, _>>()?;
                mage_core::ChoiceResponse::Objects(ids)
            }
            ChoiceResponse::SelectTargets { target_ids } => {
                let ids = target_ids
                    .iter()
                    .map(|s| parse_tid(s))
                    .collect::<Result<Vec<_>, _>>()?;
                mage_core::ChoiceResponse::Targets(ids)
            }
            ChoiceResponse::SelectOption { index } => mage_core::ChoiceResponse::OptionIndex(*index),
            ChoiceResponse::ChooseColor { color } => {
                mage_core::ChoiceResponse::Color((*color).into())
            }
            ChoiceResponse::ChooseNumber { value } => {
                mage_core::ChoiceResponse::Number(*value as i32)
            }
            ChoiceResponse::Mulligan {
                keep,
                bottom_card_ids,
            } => {
                let bottom_cards = bottom_card_ids
                    .iter()
                    .map(|s| parse_oid(s))
                    .collect::<Result<Vec<_>, _>>()?;
                mage_core::ChoiceResponse::Mulligan {
                    keep: *keep,
                    bottom_cards,
                }
            }
        })
    }
}

impl PlayerAction {
    /// Converts a wire `PlayerAction` into a strongly-typed `mage_core::GameAction`.
    pub fn to_core(&self) -> Result<mage_core::GameAction, String> {
        Ok(match self {
            PlayerAction::PassPriority => mage_core::GameAction::PassPriority,
            PlayerAction::PlayLand { object_id } => mage_core::GameAction::PlayLand {
                object_id: parse_oid(object_id)?,
            },
            PlayerAction::CastSpell {
                object_id,
                targets,
                x_value,
                mode,
            } => mage_core::GameAction::CastSpell {
                object_id: parse_oid(object_id)?,
                targets: targets
                    .iter()
                    .map(|s| parse_tid(s))
                    .collect::<Result<Vec<_>, _>>()?,
                x_value: x_value.unwrap_or(0),
                mode: *mode,
            },
            PlayerAction::ActivateAbility {
                object_id,
                ability_index,
                targets,
            } => mage_core::GameAction::ActivateAbility {
                object_id: parse_oid(object_id)?,
                ability_index: *ability_index,
                targets: targets
                    .iter()
                    .map(|s| parse_tid(s))
                    .collect::<Result<Vec<_>, _>>()?,
            },
            PlayerAction::TapForMana { object_id, color } => mage_core::GameAction::TapForMana {
                object_id: parse_oid(object_id)?,
                color: (*color).map(Into::into),
            },
            PlayerAction::DeclareAttackers { attackers } => mage_core::GameAction::DeclareAttackers {
                attackers: attackers
                    .iter()
                    .map(|a| Ok((parse_oid(&a.attacker_id)?, parse_tid(&a.defender_id)?)))
                    .collect::<Result<Vec<_>, String>>()?,
            },
            PlayerAction::DeclareBlockers { blockers } => mage_core::GameAction::DeclareBlockers {
                blockers: blockers
                    .iter()
                    .map(|b| Ok((parse_oid(&b.blocker_id)?, parse_oid(&b.attacker_id)?)))
                    .collect::<Result<Vec<_>, String>>()?,
            },
            PlayerAction::SubmitChoice {
                choice_id,
                response,
            } => {
                let parsed_id: u64 = choice_id
                    .parse()
                    .map_err(|_| format!("Invalid choice_id '{choice_id}'"))?;
                mage_core::GameAction::SubmitChoice {
                    choice_id: parsed_id,
                    response: response.to_core()?,
                }
            }
            PlayerAction::Concede => mage_core::GameAction::Concede,
        })
    }
}
