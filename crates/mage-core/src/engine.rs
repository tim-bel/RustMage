use crate::ability::{
    Cost, EffectSpec, EffectTarget, PlayerTarget, ReplacementEffectKind, Timing, TokenSpec,
    TriggerCondition, ValueSpec,
};
use crate::card::CardDef;
use crate::choice::{
    ActionRecord, ChoiceKind, ChoiceResponse, GameAction, LegalAction, LogEntry,
    ObjectChoiceReason, PendingChoice,
};
use crate::combat::AttackAssignment;
use crate::continuous::{
    apply_layers, find_legend_rule_violations, ContinuousEffect, ContinuousEffectKind,
    ContinuousTarget,
};
use crate::error::{CoreError, CoreResult};
use crate::event::{GameEvent, ReplacementEffect};
use crate::filter::{
    legal_targets, matches_object, matches_target, ControllerFilter, ObjectFilter, TargetSpec,
};
use crate::ids::{CardDefId, EffectId, ObjectId, PlayerId, TargetId};
use crate::object::GameObject;
use crate::player::Player;
use crate::stack::{PendingTrigger, StackEntry, StackEntryKind};
use crate::state::GameState;
use crate::types::{
    CardType, CounterType, Duration, Keyword, ManaColor, ManaCost, ManaPool, Phase, Step, SubType,
    SuperType, Zone,
};
use rand::seq::SliceRandom;
use std::collections::BTreeSet;

impl GameState {
    // -------------------------------------------------------------------------
    // Setup & Object Creation
    // -------------------------------------------------------------------------

    /// Register a [`CardDef`] blueprint and return its [`CardDefId`].
    /// If a definition with the same name (case-insensitive) already exists, it is updated in place.
    pub fn register_card_def(&mut self, def: CardDef) -> CardDefId {
        let key = def.name.to_ascii_lowercase();
        if let Some(&existing) = self.card_defs_by_name.get(&key) {
            if let Some(slot) = self.card_defs.get_mut(existing) {
                *slot = def;
                return existing;
            }
        }
        let id = self.card_defs.insert(def);
        self.card_defs_by_name.insert(key, id);
        id
    }

    pub fn card_def_by_name(&self, name: &str) -> Option<CardDefId> {
        self.card_defs_by_name
            .get(&name.to_ascii_lowercase())
            .copied()
    }

    /// Add a player to the match in seat/turn order.
    pub fn add_player(&mut self, name: impl Into<String>, is_ai: bool) -> PlayerId {
        let player = Player::new(name, is_ai, self.config.starting_life);
        let id = self.players.insert(player);
        self.turn_order.push(id);
        id
    }

    /// Instantiate a card from a registered [`CardDefId`] and place it into `zone`.
    pub fn add_card_to_zone(
        &mut self,
        owner_id: PlayerId,
        def_id: CardDefId,
        zone: Zone,
    ) -> CoreResult<ObjectId> {
        if !self.players.contains_key(owner_id) {
            return Err(CoreError::PlayerNotFound(owner_id));
        }
        let def = self
            .card_defs
            .get(def_id)
            .ok_or_else(|| CoreError::CardDefNotFound(def_id.to_string()))?
            .clone();
        let ts = self.next_timestamp();
        let mut obj = GameObject::from_card_def(def_id, &def, owner_id, zone, ts);
        if zone == Zone::Battlefield {
            obj.entered_turn = self.turn_number;
            if obj.is_creature() {
                obj.summoning_sick = true;
            }
            if let Some(loy) = obj.base_loyalty {
                if loy > 0 {
                    obj.add_counters(CounterType::Loyalty, loy as u32);
                }
            }
        }
        let oid = self.objects.insert(obj);
        match zone {
            Zone::Library => self.players[owner_id].library.push(oid),
            Zone::Hand => self.players[owner_id].hand.push(oid),
            Zone::Graveyard => self.players[owner_id].graveyard.push(oid),
            Zone::Exile => self.players[owner_id].exile.push(oid),
            Zone::Command => self.players[owner_id].command.push(oid),
            Zone::Battlefield => {
                self.battlefield.push(oid);
                self.register_object_replacement_effects(oid);
                apply_layers(self);
            }
            Zone::Stack | Zone::Outside => {}
        }
        Ok(oid)
    }

    pub fn add_card_to_library(
        &mut self,
        owner_id: PlayerId,
        def_id: CardDefId,
    ) -> CoreResult<ObjectId> {
        self.add_card_to_zone(owner_id, def_id, Zone::Library)
    }

    /// Populate a player's library from card names already registered via [`register_card_def`].
    pub fn add_deck_by_names(
        &mut self,
        owner_id: PlayerId,
        card_names: &[&str],
    ) -> CoreResult<Vec<ObjectId>> {
        let mut ids = Vec::with_capacity(card_names.len());
        for &name in card_names {
            let def_id = self
                .card_def_by_name(name)
                .ok_or_else(|| CoreError::CardDefNotFound(name.to_string()))?;
            ids.push(self.add_card_to_library(owner_id, def_id)?);
        }
        Ok(ids)
    }

    /// Deterministically shuffle a player's library using `self.rng`.
    pub fn shuffle_library(&mut self, player_id: PlayerId) {
        if let Some(player) = self.players.get_mut(player_id) {
            player.library.shuffle(&mut self.rng);
        }
    }

    /// Register a transient continuous effect and recompute layers.
    pub fn add_continuous_effect(&mut self, effect: ContinuousEffect) -> EffectId {
        let id = self.continuous_effects.insert(effect);
        apply_layers(self);
        id
    }

    /// Register a standalone replacement effect.
    pub fn add_replacement_effect(
        &mut self,
        source_id: Option<ObjectId>,
        controller_id: PlayerId,
        duration: Duration,
        kind: ReplacementEffectKind,
    ) -> u64 {
        let id = self.next_replacement_id;
        self.next_replacement_id += 1;
        self.replacement_effects.push(ReplacementEffect {
            id,
            source_id,
            controller_id,
            duration,
            kind,
            used: false,
        });
        id
    }

    fn register_object_replacement_effects(&mut self, oid: ObjectId) {
        let Some(obj) = self.objects.get(oid) else {
            return;
        };
        let controller_id = obj.effective.controller_id;
        let defs = obj.base_replacement_effects.clone();
        for def in defs {
            if !matches!(
                def.kind,
                ReplacementEffectKind::EntersTapped | ReplacementEffectKind::EntersWithCounters { .. }
            ) {
                self.add_replacement_effect(
                    Some(oid),
                    controller_id,
                    Duration::WhileOnBattlefield,
                    def.kind,
                );
            }
        }
    }

    /// Create a token permanent directly on the battlefield.
    pub fn create_token(
        &mut self,
        controller_id: PlayerId,
        spec: &TokenSpec,
        tapped: bool,
    ) -> CoreResult<ObjectId> {
        if !self.players.contains_key(controller_id) {
            return Err(CoreError::PlayerNotFound(controller_id));
        }
        let ts = self.next_timestamp();
        let def = CardDef {
            name: spec.name.clone(),
            mana_cost: ManaCost::zero(),
            color_override: Some(spec.colors),
            card_types: spec.card_types,
            supertypes: SuperType::empty(),
            subtypes: spec.subtypes.clone(),
            power: spec.power,
            toughness: spec.toughness,
            loyalty: None,
            keywords: spec.keywords.clone(),
            rules_text: String::new(),
            set_code: None,
            spell_targets: Vec::new(),
            spell_effects: Vec::new(),
            activated_abilities: Vec::new(),
            triggered_abilities: Vec::new(),
            static_abilities: Vec::new(),
            replacement_effects: Vec::new(),
        };
        let mut obj = GameObject::from_card_def(
            // Tokens have no card_def_id; set to None immediately below.
            CardDefId::default(),
            &def,
            controller_id,
            Zone::Battlefield,
            ts,
        );
        obj.card_def_id = None;
        obj.is_token = true;
        obj.tapped = tapped;
        obj.entered_turn = self.turn_number;
        obj.summoning_sick = spec.card_types.contains(CardType::CREATURE);
        let oid = self.objects.insert(obj);
        self.battlefield.push(oid);
        apply_layers(self);
        self.emit_event(GameEvent::TokenCreated {
            object_id: oid,
            controller_id,
        });
        self.emit_event(GameEvent::ZoneChange {
            object_id: oid,
            from: Zone::Outside,
            to: Zone::Battlefield,
            controller_id,
        });
        Ok(oid)
    }

    // -------------------------------------------------------------------------
    // Match Lifecycle & Turn State Machine
    // -------------------------------------------------------------------------

    /// Start the match: shuffle libraries, draw opening hands, and either prompt mulligans
    /// or jump directly into Turn 1 (`config.skip_mulligans = true`).
    pub fn start_game(&mut self) -> CoreResult<()> {
        if self.turn_order.len() < 2 {
            return Err(CoreError::RuleViolation(
                "at least two players are required to start a game".into(),
            ));
        }
        self.started = true;
        self.recent_events.clear();

        let order = self.turn_order.clone();
        for pid in order {
            self.shuffle_library(pid);
            let hand_size = self.config.starting_hand_size as u32;
            self.draw_cards(pid, hand_size);
        }

        if self.config.skip_mulligans {
            for pid in self.turn_order.clone() {
                if let Some(p) = self.players.get_mut(pid) {
                    p.mulligan_done = true;
                }
            }
            self.begin_turn(0);
        } else {
            self.prompt_next_mulligan();
        }
        Ok(())
    }

    fn prompt_next_mulligan(&mut self) {
        let next = self.turn_order.iter().copied().find(|&pid| {
            self.players
                .get(pid)
                .map(|p| !p.mulligan_done && !p.has_lost)
                .unwrap_or(false)
        });
        if let Some(pid) = next {
            let count = self.players[pid].mulligan_count;
            let cid = self.next_choice_id();
            self.pending_choice = Some(PendingChoice {
                id: cid,
                player_id: pid,
                kind: ChoiceKind::Mulligan {
                    mulligan_count: count,
                    cards_to_bottom: count as usize,
                },
            });
        } else {
            self.begin_turn(0);
        }
    }

    fn begin_turn(&mut self, active_idx: usize) {
        self.active_player_index = active_idx;
        self.turn_number += 1;
        let active = self.turn_order[active_idx];
        self.phase = Phase::Beginning;
        self.step = Step::Untap;
        self.passed_priority_count = 0;
        self.cleanup_needs_repeat = false;
        self.combat.clear();

        // Reset per-turn watchers.
        for (_, w) in self.watchers.iter_mut() {
            if w.reset_each_turn {
                w.reset();
            }
        }

        // Expire `UntilYourNextTurn` effects created by this player on an earlier turn.
        let current_turn = self.turn_number;
        let expired: Vec<EffectId> = self
            .continuous_effects
            .iter()
            .filter_map(|(eid, e)| {
                (e.duration == Duration::UntilYourNextTurn
                    && e.controller_id == active
                    && e.created_turn < current_turn)
                    .then_some(eid)
            })
            .collect();
        for eid in expired {
            self.continuous_effects.remove(eid);
        }

        if let Some(p) = self.players.get_mut(active) {
            p.lands_played_this_turn = 0;
        }

        let pname = self.players[active].name.clone();
        self.push_log(format!("--- Turn {} ({pname}) ---", self.turn_number));
        self.emit_event(GameEvent::TurnStarted {
            turn: self.turn_number,
            active_player: active,
        });

        self.enter_step(Step::Untap);
    }

    fn enter_step(&mut self, step: Step) {
        if self.game_over {
            self.pending_choice = None;
            return;
        }

        let old_phase = self.phase;
        self.step = step;
        self.phase = step.phase();
        self.passed_priority_count = 0;

        let active = self.turn_order[self.active_player_index];
        if self.phase != old_phase || step == Step::Untap {
            self.emit_event(GameEvent::PhaseStarted {
                phase: self.phase,
                active_player: active,
            });
        }
        self.emit_event(GameEvent::StepStarted {
            step,
            active_player: active,
        });

        apply_layers(self);

        match step {
            Step::Untap => {
                // Untap active player's permanents & clear summoning sickness.
                let bf_ids: Vec<ObjectId> = self.battlefield.clone();
                for oid in bf_ids {
                    let should_untap = self
                        .objects
                        .get(oid)
                        .map(|o| o.effective.controller_id == active)
                        .unwrap_or(false);
                    if should_untap {
                        if let Some(obj) = self.objects.get_mut(oid) {
                            obj.summoning_sick = false;
                            if obj.tapped {
                                // Stun counter rule: remove a stun counter instead of untapping.
                                if obj.counter_count(&CounterType::Stun) > 0 {
                                    obj.remove_counters(&CounterType::Stun, 1);
                                } else {
                                    obj.tapped = false;
                                    self.emit_event(GameEvent::PermanentUntapped { object_id: oid });
                                }
                            }
                        }
                    }
                }
                self.advance_step();
            }
            Step::Upkeep => {
                self.queue_step_triggers(step, active);
                self.check_sbas_and_triggers();
                if !self.game_over && self.pending_choice.is_none() {
                    self.grant_priority(self.active_player_index);
                }
            }
            Step::Draw => {
                let skip_draw = self.config.first_player_skips_draw
                    && self.turn_number == 1
                    && self.active_player_index == 0;
                if !skip_draw {
                    self.draw_cards(active, 1);
                }
                self.check_sbas_and_triggers();
                if !self.game_over && self.pending_choice.is_none() {
                    self.grant_priority(self.active_player_index);
                }
            }
            Step::PrecombatMain | Step::BeginCombat | Step::PostcombatMain => {
                self.check_sbas_and_triggers();
                if !self.game_over && self.pending_choice.is_none() {
                    self.grant_priority(self.active_player_index);
                }
            }
            Step::DeclareAttackers => {
                self.combat.clear();
                let eligible = self.eligible_attackers(active);
                let defenders = self.valid_defenders(active);
                if eligible.is_empty() || defenders.is_empty() {
                    // No attackers possible: skip blockers and combat damage straight to EndOfCombat.
                    self.combat.attackers_declared = true;
                    self.enter_step(Step::EndOfCombat);
                } else {
                    let cid = self.next_choice_id();
                    self.pending_choice = Some(PendingChoice {
                        id: cid,
                        player_id: active,
                        kind: ChoiceKind::DeclareAttackers {
                            eligible_attackers: eligible,
                            valid_defenders: defenders,
                        },
                    });
                }
            }
            Step::DeclareBlockers => {
                if self.combat.attackers.is_empty() {
                    self.enter_step(Step::EndOfCombat);
                    return;
                }
                // Identify defending player (first opponent being attacked).
                let defender_pid = self
                    .combat
                    .attackers
                    .iter()
                    .find_map(|a| match a.defender {
                        TargetId::Player(pid) => Some(pid),
                        TargetId::Object(oid) => {
                            self.objects.get(oid).map(|o| o.effective.controller_id)
                        }
                    })
                    .unwrap_or_else(|| self.next_living_player_after(active));
                let eligible = self.eligible_blockers(defender_pid);
                if eligible.is_empty() {
                    self.combat.blockers_declared = true;
                    self.check_sbas_and_triggers();
                    if !self.game_over && self.pending_choice.is_none() {
                        self.grant_priority(self.active_player_index);
                    }
                } else {
                    let attacker_ids: Vec<ObjectId> =
                        self.combat.attackers.iter().map(|a| a.attacker_id).collect();
                    let cid = self.next_choice_id();
                    self.pending_choice = Some(PendingChoice {
                        id: cid,
                        player_id: defender_pid,
                        kind: ChoiceKind::DeclareBlockers {
                            eligible_blockers: eligible,
                            attackers: attacker_ids,
                        },
                    });
                }
            }
            Step::FirstStrikeCombatDamage => {
                if self.combat.attackers.is_empty() || !self.any_combat_creature_has_first_strike() {
                    self.enter_step(Step::CombatDamage);
                    return;
                }
                self.combat.first_strike_dealt = true;
                self.deal_combat_damage(true);
                self.check_sbas_and_triggers();
                if !self.game_over && self.pending_choice.is_none() {
                    self.grant_priority(self.active_player_index);
                }
            }
            Step::CombatDamage => {
                if self.combat.attackers.is_empty() {
                    self.enter_step(Step::EndOfCombat);
                    return;
                }
                self.deal_combat_damage(false);
                self.check_sbas_and_triggers();
                if !self.game_over && self.pending_choice.is_none() {
                    self.grant_priority(self.active_player_index);
                }
            }
            Step::EndOfCombat => {
                self.check_sbas_and_triggers();
                if !self.game_over && self.pending_choice.is_none() {
                    self.grant_priority(self.active_player_index);
                }
            }
            Step::EndStep => {
                self.queue_step_triggers(step, active);
                self.check_sbas_and_triggers();
                if !self.game_over && self.pending_choice.is_none() {
                    self.grant_priority(self.active_player_index);
                }
            }
            Step::Cleanup => {
                self.run_cleanup_step();
            }
        }
    }

    fn run_cleanup_step(&mut self) {
        let active = self.turn_order[self.active_player_index];
        let hand_len = self.players[active].hand.len();
        let max_hand = self.players[active].max_hand_size;
        if hand_len > max_hand {
            let to_discard = hand_len - max_hand;
            let candidates = self.players[active].hand.clone();
            let cid = self.next_choice_id();
            self.pending_choice = Some(PendingChoice {
                id: cid,
                player_id: active,
                kind: ChoiceKind::ChooseObjects {
                    prompt: format!("Discard {to_discard} card(s) down to maximum hand size"),
                    min: to_discard,
                    max: to_discard,
                    candidates,
                    reason: ObjectChoiceReason::CleanupDiscard,
                },
            });
            return;
        }
        self.finish_cleanup_step();
    }

    fn finish_cleanup_step(&mut self) {
        // Clear damage marked, deathtouch flags, regeneration shields.
        for (_, obj) in self.objects.iter_mut() {
            obj.damage_marked = 0;
            obj.deathtouch_damaged = false;
            obj.regeneration_shields = 0;
        }

        // Expire `UntilEndOfTurn` continuous & replacement effects.
        let expired: Vec<EffectId> = self
            .continuous_effects
            .iter()
            .filter_map(|(eid, e)| (e.duration == Duration::UntilEndOfTurn).then_some(eid))
            .collect();
        for eid in expired {
            self.continuous_effects.remove(eid);
        }
        self.replacement_effects
            .retain(|r| r.duration != Duration::UntilEndOfTurn);

        apply_layers(self);
        let something_happened = self.check_sbas_and_triggers();
        if self.game_over || self.pending_choice.is_some() {
            return;
        }
        if something_happened || !self.stack.is_empty() {
            // MTG Rule 514.3a: if SBAs/triggers occurred in Cleanup, players get priority and another Cleanup happens.
            self.cleanup_needs_repeat = true;
            self.grant_priority(self.active_player_index);
            return;
        }

        self.empty_all_mana_pools();
        let next_idx = self.next_living_player_index(self.active_player_index);
        self.begin_turn(next_idx);
    }

    fn advance_step(&mut self) {
        // Empty mana pools between steps/phases (MTG Rule 500.4).
        self.empty_all_mana_pools();

        // Exit cleanup for EndOfCombat.
        if self.step == Step::EndOfCombat {
            self.combat.clear();
            let expired: Vec<EffectId> = self
                .continuous_effects
                .iter()
                .filter_map(|(eid, e)| (e.duration == Duration::UntilEndOfCombat).then_some(eid))
                .collect();
            for eid in expired {
                self.continuous_effects.remove(eid);
            }
            self.replacement_effects
                .retain(|r| r.duration != Duration::UntilEndOfCombat);
            apply_layers(self);
        }

        if self.step == Step::Cleanup && self.cleanup_needs_repeat {
            self.cleanup_needs_repeat = false;
            self.enter_step(Step::Cleanup);
            return;
        }

        if let Some(next_step) = self.step.next() {
            self.enter_step(next_step);
        } else {
            let next_idx = self.next_living_player_index(self.active_player_index);
            self.begin_turn(next_idx);
        }
    }

    fn empty_all_mana_pools(&mut self) {
        for (_, p) in self.players.iter_mut() {
            p.mana_pool.clear();
        }
    }

    fn grant_priority(&mut self, player_idx: usize) {
        if self.game_over {
            self.priority_player_index = None;
            self.pending_choice = None;
            return;
        }
        self.priority_player_index = Some(player_idx);
        let pid = self.turn_order[player_idx];
        let cid = self.next_choice_id();
        self.pending_choice = Some(PendingChoice {
            id: cid,
            player_id: pid,
            kind: ChoiceKind::Priority,
        });
    }

    fn next_living_player_index(&self, from_idx: usize) -> usize {
        let len = self.turn_order.len();
        for offset in 1..=len {
            let idx = (from_idx + offset) % len;
            let pid = self.turn_order[idx];
            if !self.players[pid].has_lost {
                return idx;
            }
        }
        from_idx
    }

    fn next_living_player_after(&self, pid: PlayerId) -> PlayerId {
        let idx = self
            .turn_order
            .iter()
            .position(|&p| p == pid)
            .unwrap_or(0);
        self.turn_order[self.next_living_player_index(idx)]
    }

    // -------------------------------------------------------------------------
    // Public Action Entrypoint & Legal Actions
    // -------------------------------------------------------------------------

    /// Apply a [`GameAction`] submitted by `player_id`, advancing the rules engine
    /// until the next [`PendingChoice`] or game end. Returns newly emitted [`GameEvent`]s.
    pub fn apply_action(
        &mut self,
        player_id: PlayerId,
        action: GameAction,
    ) -> CoreResult<Vec<GameEvent>> {
        if self.game_over {
            return Err(CoreError::GameOver);
        }
        if !self.players.contains_key(player_id) {
            return Err(CoreError::PlayerNotFound(player_id));
        }

        self.recent_events.clear();

        // Concede is always allowed regardless of priority.
        if matches!(action, GameAction::Concede) {
            self.record_action(player_id, action);
            self.player_loses(player_id, "conceded".into());
            self.check_game_over();
            if self.game_over {
                self.pending_choice = None;
            }
            return Ok(std::mem::take(&mut self.recent_events));
        }

        let choice = self
            .pending_choice
            .clone()
            .ok_or_else(|| CoreError::RuleViolation("no pending choice active".into()))?;
        if choice.player_id != player_id {
            return Err(CoreError::NotPriorityPlayer(player_id));
        }

        match (&choice.kind, &action) {
            (ChoiceKind::Priority, GameAction::PassPriority) => {
                self.record_action(player_id, action);
                self.handle_pass_priority();
            }
            (ChoiceKind::Priority, GameAction::PlayLand { object_id }) => {
                let oid = *object_id;
                self.validate_and_play_land(player_id, oid)?;
                self.record_action(player_id, action);
                self.after_priority_action(player_id);
            }
            (
                ChoiceKind::Priority,
                GameAction::CastSpell {
                    object_id,
                    targets,
                    x_value,
                    mode: _,
                },
            ) => {
                let (oid, tgts, xv) = (*object_id, targets.clone(), *x_value);
                self.validate_and_cast_spell(player_id, oid, tgts, xv)?;
                self.record_action(player_id, action);
                self.after_priority_action(player_id);
            }
            (
                ChoiceKind::Priority,
                GameAction::ActivateAbility {
                    object_id,
                    ability_index,
                    targets,
                },
            ) => {
                let (oid, idx, tgts) = (*object_id, *ability_index, targets.clone());
                self.validate_and_activate_ability(player_id, oid, idx, tgts)?;
                self.record_action(player_id, action);
                self.after_priority_action(player_id);
            }
            (ChoiceKind::Priority, GameAction::TapForMana { object_id, color }) => {
                let (oid, col) = (*object_id, *color);
                self.validate_and_tap_for_mana(player_id, oid, col)?;
                self.record_action(player_id, action);
                // Mana abilities do not reset priority to another player; acting player keeps priority.
                self.after_priority_action(player_id);
            }
            (
                ChoiceKind::DeclareAttackers {
                    eligible_attackers,
                    valid_defenders,
                },
                GameAction::DeclareAttackers { attackers },
            ) => {
                self.handle_declare_attackers(
                    player_id,
                    attackers,
                    eligible_attackers,
                    valid_defenders,
                )?;
                self.record_action(player_id, action);
            }
            (
                ChoiceKind::DeclareBlockers {
                    eligible_blockers,
                    attackers,
                },
                GameAction::DeclareBlockers { blockers },
            ) => {
                self.handle_declare_blockers(player_id, blockers, eligible_blockers, attackers)?;
                self.record_action(player_id, action);
            }
            (_, GameAction::SubmitChoice { choice_id, response }) => {
                if *choice_id != choice.id {
                    return Err(CoreError::InvalidChoice(format!(
                        "expected choice_id {}, got {}",
                        choice.id, choice_id
                    )));
                }
                let resp = response.clone();
                self.handle_submit_choice(player_id, &choice.kind, resp)?;
                self.record_action(player_id, action);
            }
            _ => {
                return Err(CoreError::InvalidChoice(format!(
                    "action {:?} does not match pending choice {:?}",
                    action, choice.kind
                )));
            }
        }

        Ok(std::mem::take(&mut self.recent_events))
    }

    fn record_action(&mut self, player_id: PlayerId, action: GameAction) {
        let seq = self.action_log.len() as u64 + 1;
        self.action_log.push(ActionRecord {
            seq,
            turn: self.turn_number,
            step: self.step,
            player_id,
            action,
        });
    }

    fn after_priority_action(&mut self, acting_player: PlayerId) {
        self.passed_priority_count = 0;
        self.pending_choice = None;
        apply_layers(self);
        self.check_sbas_and_triggers();
        if !self.game_over && self.pending_choice.is_none() {
            let idx = self
                .turn_order
                .iter()
                .position(|&p| p == acting_player)
                .unwrap_or(self.active_player_index);
            self.grant_priority(idx);
        }
    }

    fn handle_pass_priority(&mut self) {
        let living_count = self.living_players().len();
        self.passed_priority_count += 1;
        self.pending_choice = None;

        if self.passed_priority_count < living_count {
            let cur_idx = self.priority_player_index.unwrap_or(self.active_player_index);
            let next_idx = self.next_living_player_index(cur_idx);
            self.grant_priority(next_idx);
            return;
        }

        // All living players passed consecutively!
        self.passed_priority_count = 0;
        if !self.stack.is_empty() {
            self.resolve_top_of_stack();
            apply_layers(self);
            self.check_sbas_and_triggers();
            if !self.game_over && self.pending_choice.is_none() {
                self.grant_priority(self.active_player_index);
            }
        } else {
            self.advance_step();
        }
    }

    /// Enumerate legal actions currently available to `player_id`.
    pub fn legal_actions(&self, player_id: PlayerId) -> Vec<LegalAction> {
        let mut actions = Vec::new();
        if self.game_over {
            return actions;
        }
        let Some(ref choice) = self.pending_choice else {
            return actions;
        };
        if choice.player_id != player_id {
            return actions;
        }

        match &choice.kind {
            ChoiceKind::Priority => {
                actions.push(LegalAction {
                    kind: "pass_priority".into(),
                    object_id: None,
                    ability_index: None,
                    label: "Pass Priority".into(),
                    requires_target: false,
                });

                let is_sorcery_timing = self.is_sorcery_timing(player_id);
                let player = &self.players[player_id];

                // Play lands & cast spells from hand
                for &oid in &player.hand {
                    let Some(obj) = self.objects.get(oid) else {
                        continue;
                    };
                    if obj.is_land() {
                        if is_sorcery_timing && player.can_play_land() {
                            actions.push(LegalAction {
                                kind: "play_land".into(),
                                object_id: Some(oid),
                                ability_index: None,
                                label: format!("Play {}", obj.effective.name),
                                requires_target: false,
                            });
                        }
                    } else if self.can_cast_spell(player_id, oid, 0) {
                        actions.push(LegalAction {
                            kind: "cast_spell".into(),
                            object_id: Some(oid),
                            ability_index: None,
                            label: format!("Cast {}", obj.effective.name),
                            requires_target: !obj.spell_targets.is_empty(),
                        });
                    }
                }

                // Activate abilities / tap for mana on battlefield permanents controlled by player
                for &oid in &self.battlefield {
                    let Some(obj) = self.objects.get(oid) else {
                        continue;
                    };
                    if obj.effective.controller_id != player_id {
                        continue;
                    }
                    if self.can_tap_for_mana(player_id, oid) {
                        actions.push(LegalAction {
                            kind: "tap_for_mana".into(),
                            object_id: Some(oid),
                            ability_index: Some(0),
                            label: format!("Tap {} for mana", obj.effective.name),
                            requires_target: false,
                        });
                    }
                    for (idx, ab) in obj.effective.activated_abilities.iter().enumerate() {
                        if ab.is_mana_ability {
                            continue;
                        }
                        if self.can_activate_ability(player_id, oid, idx) {
                            actions.push(LegalAction {
                                kind: "activate_ability".into(),
                                object_id: Some(oid),
                                ability_index: Some(idx),
                                label: format!("{}: {}", obj.effective.name, ab.description),
                                requires_target: !ab.targets.is_empty(),
                            });
                        }
                    }
                }
            }
            ChoiceKind::DeclareAttackers { .. } => {
                actions.push(LegalAction {
                    kind: "declare_attackers".into(),
                    object_id: None,
                    ability_index: None,
                    label: "Declare Attackers".into(),
                    requires_target: false,
                });
            }
            ChoiceKind::DeclareBlockers { .. } => {
                actions.push(LegalAction {
                    kind: "declare_blockers".into(),
                    object_id: None,
                    ability_index: None,
                    label: "Declare Blockers".into(),
                    requires_target: false,
                });
            }
            _ => {
                actions.push(LegalAction {
                    kind: "submit_choice".into(),
                    object_id: None,
                    ability_index: None,
                    label: "Submit Choice".into(),
                    requires_target: false,
                });
            }
        }

        actions
    }

    pub fn is_sorcery_timing(&self, player_id: PlayerId) -> bool {
        self.active_player() == Some(player_id)
            && self.phase.is_main()
            && self.stack.is_empty()
    }

    /// Compute total mana a player could produce right now (floating pool + untapped mana sources).
    pub fn available_mana_including_sources(&self, player_id: PlayerId) -> ManaPool {
        let mut pool = self.players[player_id].mana_pool;
        for &oid in &self.battlefield {
            if let Some(obj) = self.objects.get(oid) {
                if obj.effective.controller_id == player_id && !obj.tapped {
                    if obj.is_creature()
                        && obj.summoning_sick
                        && !obj.has_keyword(&Keyword::Haste)
                    {
                        continue;
                    }
                    if let Some(color) = Self::inferred_mana_color(obj) {
                        pool.add(color, 1);
                    }
                }
            }
        }
        pool
    }

    fn inferred_mana_color(obj: &GameObject) -> Option<ManaColor> {
        // Explicit mana ability first
        for ab in &obj.effective.activated_abilities {
            if ab.is_mana_ability && matches!(ab.cost, Cost::Tap) {
                for eff in &ab.effects {
                    if let EffectSpec::AddMana { mana } = eff {
                        if mana.white > 0 {
                            return Some(ManaColor::White);
                        }
                        if mana.blue > 0 {
                            return Some(ManaColor::Blue);
                        }
                        if mana.black > 0 {
                            return Some(ManaColor::Black);
                        }
                        if mana.red > 0 {
                            return Some(ManaColor::Red);
                        }
                        if mana.green > 0 {
                            return Some(ManaColor::Green);
                        }
                        if mana.colorless > 0 {
                            return Some(ManaColor::Colorless);
                        }
                    }
                }
            }
        }
        // Basic land subtypes (Rule 305.6)
        for sub in &obj.effective.subtypes {
            if sub.eq_ignore_case("Plains") {
                return Some(ManaColor::White);
            }
            if sub.eq_ignore_case("Island") {
                return Some(ManaColor::Blue);
            }
            if sub.eq_ignore_case("Swamp") {
                return Some(ManaColor::Black);
            }
            if sub.eq_ignore_case("Mountain") {
                return Some(ManaColor::Red);
            }
            if sub.eq_ignore_case("Forest") {
                return Some(ManaColor::Green);
            }
        }
        None
    }

    // -------------------------------------------------------------------------
    // Playing Lands, Mana Abilities, Casting Spells, Activating Abilities
    // -------------------------------------------------------------------------

    fn validate_and_play_land(&mut self, player_id: PlayerId, oid: ObjectId) -> CoreResult<()> {
        if !self.is_sorcery_timing(player_id) {
            return Err(CoreError::WrongTiming);
        }
        if !self.players[player_id].can_play_land() {
            return Err(CoreError::LandLimitReached);
        }
        let obj = self
            .objects
            .get(oid)
            .ok_or(CoreError::ObjectNotFound(oid))?;
        if obj.zone != Zone::Hand || obj.owner_id != player_id {
            return Err(CoreError::InvalidZone(oid));
        }
        if !obj.is_land() {
            return Err(CoreError::RuleViolation("card is not a land".into()));
        }

        let name = obj.effective.name.clone();
        self.players[player_id].lands_played_this_turn += 1;
        self.put_onto_battlefield(oid, player_id);
        self.push_log(format!("{} plays {}.", self.players[player_id].name, name));
        self.emit_event(GameEvent::LandPlayed {
            player_id,
            object_id: oid,
        });
        Ok(())
    }

    fn can_tap_for_mana(&self, player_id: PlayerId, oid: ObjectId) -> bool {
        let Some(obj) = self.objects.get(oid) else {
            return false;
        };
        if obj.zone != Zone::Battlefield || obj.effective.controller_id != player_id || obj.tapped {
            return false;
        }
        if obj.is_creature() && obj.summoning_sick && !obj.has_keyword(&Keyword::Haste) {
            return false;
        }
        Self::inferred_mana_color(obj).is_some()
            || obj
                .effective
                .activated_abilities
                .iter()
                .any(|a| a.is_mana_ability)
    }

    fn validate_and_tap_for_mana(
        &mut self,
        player_id: PlayerId,
        oid: ObjectId,
        requested_color: Option<ManaColor>,
    ) -> CoreResult<()> {
        let obj = self
            .objects
            .get(oid)
            .ok_or(CoreError::ObjectNotFound(oid))?;
        if obj.zone != Zone::Battlefield || obj.effective.controller_id != player_id {
            return Err(CoreError::InvalidZone(oid));
        }
        if obj.tapped {
            return Err(CoreError::CannotPayCost("permanent is already tapped".into()));
        }
        if obj.is_creature() && obj.summoning_sick && !obj.has_keyword(&Keyword::Haste) {
            return Err(CoreError::CannotPayCost(
                "creature has summoning sickness".into(),
            ));
        }

        // Check mana abilities first; fall back to basic land subtypes.
        let mut produced = ManaPool::empty();
        if let Some(ab) = obj
            .effective
            .activated_abilities
            .iter()
            .find(|a| a.is_mana_ability && matches!(a.cost, Cost::Tap))
        {
            for eff in &ab.effects {
                if let EffectSpec::AddMana { mana } = eff {
                    produced.add_pool(mana);
                }
            }
        }
        if produced.total() == 0 {
            let color = requested_color
                .or_else(|| Self::inferred_mana_color(obj))
                .ok_or_else(|| CoreError::RuleViolation("object cannot tap for mana".into()))?;
            produced.add(color, 1);
        }

        self.objects[oid].tapped = true;
        self.players[player_id].mana_pool.add_pool(&produced);
        self.emit_event(GameEvent::PermanentTapped { object_id: oid });
        Ok(())
    }

    pub fn can_cast_spell(&self, player_id: PlayerId, oid: ObjectId, x_value: u32) -> bool {
        let Some(obj) = self.objects.get(oid) else {
            return false;
        };
        if obj.zone != Zone::Hand || obj.owner_id != player_id || obj.is_land() {
            return false;
        }
        if !obj.is_instant_speed() && !self.is_sorcery_timing(player_id) {
            return false;
        }
        if !self.players[player_id]
            .mana_pool
            .can_pay(&obj.mana_cost, x_value)
        {
            return false;
        }
        // Check that every required target spec has at least `min` legal targets.
        for spec in &obj.spell_targets {
            if spec.min > 0 && legal_targets(self, player_id, Some(oid), spec).len() < spec.min {
                return false;
            }
        }
        true
    }

    fn validate_and_cast_spell(
        &mut self,
        player_id: PlayerId,
        oid: ObjectId,
        targets: Vec<TargetId>,
        x_value: u32,
    ) -> CoreResult<()> {
        let obj = self
            .objects
            .get(oid)
            .ok_or(CoreError::ObjectNotFound(oid))?
            .clone();
        if obj.zone != Zone::Hand || obj.owner_id != player_id {
            return Err(CoreError::InvalidZone(oid));
        }
        if obj.is_land() {
            return Err(CoreError::RuleViolation("lands cannot be cast as spells".into()));
        }
        if !obj.is_instant_speed() && !self.is_sorcery_timing(player_id) {
            return Err(CoreError::WrongTiming);
        }

        // Validate targets against target_specs.
        self.validate_targets(player_id, Some(oid), &obj.spell_targets, &targets)?;

        // Pay mana cost.
        self.players[player_id]
            .mana_pool
            .pay(&obj.mana_cost, x_value)?;

        // Move card from hand to stack.
        self.players[player_id].hand.retain(|&id| id != oid);
        if let Some(o) = self.objects.get_mut(oid) {
            o.zone = Zone::Stack;
            o.base_controller_id = player_id;
            o.zcc += 1;
            o.timestamp = self.next_timestamp;
        }
        self.next_timestamp += 1;

        let entry = StackEntry {
            id: oid,
            source_id: oid,
            kind: StackEntryKind::Spell,
            controller_id: player_id,
            name: obj.effective.name.clone(),
            rules_text: obj.rules_text.clone(),
            mana_cost: obj.mana_cost.clone(),
            targets,
            target_specs: obj.spell_targets.clone(),
            x_value,
            effects: obj.spell_effects.clone(),
        };
        self.stack.push(entry);

        self.push_log(format!(
            "{} casts {}.",
            self.players[player_id].name, obj.effective.name
        ));
        self.emit_event(GameEvent::ZoneChange {
            object_id: oid,
            from: Zone::Hand,
            to: Zone::Stack,
            controller_id: player_id,
        });
        self.emit_event(GameEvent::SpellCast {
            player_id,
            object_id: oid,
        });
        Ok(())
    }

    fn can_activate_ability(&self, player_id: PlayerId, oid: ObjectId, ability_index: usize) -> bool {
        let Some(obj) = self.objects.get(oid) else {
            return false;
        };
        if obj.zone != Zone::Battlefield || obj.effective.controller_id != player_id {
            return false;
        }
        let Some(ab) = obj.effective.activated_abilities.get(ability_index) else {
            return false;
        };
        if ab.timing == Timing::Sorcery && !self.is_sorcery_timing(player_id) {
            return false;
        }
        if !self.can_pay_cost(player_id, oid, &ab.cost) {
            return false;
        }
        for spec in &ab.targets {
            if spec.min > 0 && legal_targets(self, player_id, Some(oid), spec).len() < spec.min {
                return false;
            }
        }
        true
    }

    fn validate_and_activate_ability(
        &mut self,
        player_id: PlayerId,
        oid: ObjectId,
        ability_index: usize,
        targets: Vec<TargetId>,
    ) -> CoreResult<()> {
        let obj = self
            .objects
            .get(oid)
            .ok_or(CoreError::ObjectNotFound(oid))?
            .clone();
        if obj.zone != Zone::Battlefield || obj.effective.controller_id != player_id {
            return Err(CoreError::InvalidZone(oid));
        }
        let ab = obj
            .effective
            .activated_abilities
            .get(ability_index)
            .ok_or(CoreError::AbilityNotFound(oid, ability_index))?
            .clone();
        if ab.timing == Timing::Sorcery && !self.is_sorcery_timing(player_id) {
            return Err(CoreError::WrongTiming);
        }

        self.validate_targets(player_id, Some(oid), &ab.targets, &targets)?;
        self.pay_cost(player_id, oid, &ab.cost)?;

        // Mana abilities resolve immediately without using the stack (Rule 605.3b).
        if ab.is_mana_ability {
            self.execute_effects(player_id, oid, &targets, 0, &ab.effects);
            self.emit_event(GameEvent::AbilityActivated {
                player_id,
                source_id: oid,
                ability_index,
            });
            return Ok(());
        }

        let ts = self.next_timestamp();
        let stack_obj = GameObject::new_stack_ability(
            format!("{} ability", obj.effective.name),
            ab.description.clone(),
            player_id,
            ts,
        );
        let stack_oid = self.objects.insert(stack_obj);
        self.stack.push(StackEntry {
            id: stack_oid,
            source_id: oid,
            kind: StackEntryKind::ActivatedAbility { ability_index },
            controller_id: player_id,
            name: format!("{} ability", obj.effective.name),
            rules_text: ab.description,
            mana_cost: ManaCost::zero(),
            targets,
            target_specs: ab.targets,
            x_value: 0,
            effects: ab.effects,
        });

        self.push_log(format!(
            "{} activates {}.",
            self.players[player_id].name, obj.effective.name
        ));
        self.emit_event(GameEvent::AbilityActivated {
            player_id,
            source_id: oid,
            ability_index,
        });
        Ok(())
    }

    fn validate_targets(
        &self,
        controller_id: PlayerId,
        source_id: Option<ObjectId>,
        specs: &[TargetSpec],
        targets: &[TargetId],
    ) -> CoreResult<()> {
        if specs.is_empty() {
            return Ok(());
        }
        // Simple 1-to-1 or multi-slot validation.
        let min_total: usize = specs.iter().map(|s| s.min).sum();
        let max_total: usize = specs.iter().map(|s| s.max).sum();
        if targets.len() < min_total || targets.len() > max_total {
            return Err(CoreError::InvalidTarget(format!(
                "expected between {min_total} and {max_total} target(s), got {}",
                targets.len()
            )));
        }
        for (i, &target) in targets.iter().enumerate() {
            let spec = specs.get(i).unwrap_or(&specs[specs.len() - 1]);
            if !matches_target(self, target, controller_id, source_id, spec) {
                return Err(CoreError::InvalidTarget(format!(
                    "target {target} is not legal for {}",
                    spec.prompt
                )));
            }
        }
        Ok(())
    }

    fn can_pay_cost(&self, player_id: PlayerId, oid: ObjectId, cost: &Cost) -> bool {
        let Some(obj) = self.objects.get(oid) else {
            return false;
        };
        match cost {
            Cost::None => true,
            Cost::Mana(mc) => self.players[player_id].mana_pool.can_pay(mc, 0),
            Cost::Tap => {
                !obj.tapped
                    && (!obj.is_creature()
                        || !obj.summoning_sick
                        || obj.has_keyword(&Keyword::Haste))
            }
            Cost::SacrificeSelf => obj.zone == Zone::Battlefield,
            Cost::Sacrifice(filter) => self
                .battlefield
                .iter()
                .any(|&id| matches_object(self, id, player_id, Some(oid), filter)),
            Cost::Discard(n) => self.players[player_id].hand.len() >= *n,
            Cost::PayLife(amt) => self.players[player_id].life >= *amt,
            Cost::RemoveCounters(ct, n) => obj.counter_count(ct) >= *n,
            Cost::LoyaltyDelta(delta) => {
                let current = obj.counter_count(&CounterType::Loyalty) as i32;
                current + *delta >= 0
            }
            Cost::Composite(parts) => parts.iter().all(|c| self.can_pay_cost(player_id, oid, c)),
        }
    }

    fn pay_cost(&mut self, player_id: PlayerId, oid: ObjectId, cost: &Cost) -> CoreResult<()> {
        if !self.can_pay_cost(player_id, oid, cost) {
            return Err(CoreError::CannotPayCost(format!("{cost:?}")));
        }
        match cost {
            Cost::None => Ok(()),
            Cost::Mana(mc) => self.players[player_id].mana_pool.pay(mc, 0),
            Cost::Tap => {
                self.objects[oid].tapped = true;
                self.emit_event(GameEvent::PermanentTapped { object_id: oid });
                Ok(())
            }
            Cost::SacrificeSelf => {
                self.move_object(oid, Zone::Graveyard);
                Ok(())
            }
            Cost::Sacrifice(filter) => {
                let target = self
                    .battlefield
                    .iter()
                    .copied()
                    .find(|&id| matches_object(self, id, player_id, Some(oid), filter))
                    .ok_or_else(|| CoreError::CannotPayCost("no permanent to sacrifice".into()))?;
                self.move_object(target, Zone::Graveyard);
                Ok(())
            }
            Cost::Discard(n) => {
                for _ in 0..*n {
                    if let Some(card_id) = self.players[player_id].hand.last().copied() {
                        self.discard_card(player_id, card_id);
                    }
                }
                Ok(())
            }
            Cost::PayLife(amt) => {
                self.change_life(player_id, -*amt);
                Ok(())
            }
            Cost::RemoveCounters(ct, n) => {
                self.objects[oid].remove_counters(ct, *n);
                self.emit_event(GameEvent::CounterRemoved {
                    object_id: oid,
                    counter: ct.clone(),
                    count: *n,
                });
                Ok(())
            }
            Cost::LoyaltyDelta(delta) => {
                if *delta > 0 {
                    self.objects[oid].add_counters(CounterType::Loyalty, *delta as u32);
                } else if *delta < 0 {
                    self.objects[oid].remove_counters(&CounterType::Loyalty, (-*delta) as u32);
                }
                Ok(())
            }
            Cost::Composite(parts) => {
                for part in parts {
                    self.pay_cost(player_id, oid, part)?;
                }
                Ok(())
            }
        }
    }

    // -------------------------------------------------------------------------
    // Stack Resolution & Fizzling (MTG Rule 608)
    // -------------------------------------------------------------------------

    fn resolve_top_of_stack(&mut self) {
        let Some(entry) = self.stack.pop() else {
            return;
        };

        // Check target legality for fizzling (MTG Rule 608.2b).
        if !entry.targets.is_empty() && !entry.target_specs.is_empty() {
            let any_legal = entry.targets.iter().enumerate().any(|(i, &t)| {
                let spec = entry
                    .target_specs
                    .get(i)
                    .unwrap_or(&entry.target_specs[entry.target_specs.len() - 1]);
                matches_target(self, t, entry.controller_id, Some(entry.source_id), spec)
            });
            if !any_legal {
                self.push_log(format!(
                    "{} fizzles (all targets illegal).",
                    entry.name
                ));
                self.emit_event(GameEvent::SpellFizzled {
                    object_id: entry.id,
                });
                match entry.kind {
                    StackEntryKind::Spell => self.move_object(entry.id, Zone::Graveyard),
                    _ => {
                        self.objects.remove(entry.id);
                    }
                }
                return;
            }
        }

        match entry.kind {
            StackEntryKind::Spell => {
                let is_permanent = self
                    .objects
                    .get(entry.id)
                    .map(|o| o.effective.card_types.is_permanent_type())
                    .unwrap_or(false);
                if is_permanent {
                    self.put_onto_battlefield(entry.id, entry.controller_id);
                    // Aura attachment if targeting a permanent
                    if let Some(TargetId::Object(target_oid)) = entry.targets.first().copied() {
                        let is_aura = self
                            .objects
                            .get(entry.id)
                            .map(|o| o.effective.subtypes.iter().any(|s| s.eq_ignore_case("Aura")))
                            .unwrap_or(false);
                        if is_aura && self.objects.contains_key(target_oid) {
                            self.attach(entry.id, target_oid);
                        }
                    }
                    self.push_log(format!("{} enters the battlefield.", entry.name));
                } else {
                    self.execute_effects(
                        entry.controller_id,
                        entry.source_id,
                        &entry.targets,
                        entry.x_value,
                        &entry.effects,
                    );
                    self.move_object(entry.id, Zone::Graveyard);
                    self.push_log(format!("{} resolves.", entry.name));
                }
            }
            StackEntryKind::ActivatedAbility { .. } | StackEntryKind::TriggeredAbility => {
                self.execute_effects(
                    entry.controller_id,
                    entry.source_id,
                    &entry.targets,
                    entry.x_value,
                    &entry.effects,
                );
                self.objects.remove(entry.id);
                self.push_log(format!("{} resolves.", entry.name));
            }
        }
    }

    fn execute_effects(
        &mut self,
        controller_id: PlayerId,
        source_id: ObjectId,
        targets: &[TargetId],
        x_value: u32,
        effects: &[EffectSpec],
    ) {
        for eff in effects {
            match eff {
                EffectSpec::DealDamage { amount, target } => {
                    let dmg = self
                        .eval_value(controller_id, source_id, x_value, amount)
                        .max(0) as u32;
                    for t in self.resolve_effect_targets(controller_id, source_id, targets, target) {
                        self.deal_damage(Some(source_id), t, dmg, false);
                    }
                }
                EffectSpec::GainLife { amount, player } => {
                    let amt = self
                        .eval_value(controller_id, source_id, x_value, amount)
                        .max(0);
                    for pid in self.resolve_player_targets(controller_id, targets, player) {
                        self.gain_life(pid, amt);
                    }
                }
                EffectSpec::LoseLife { amount, player } => {
                    let amt = self
                        .eval_value(controller_id, source_id, x_value, amount)
                        .max(0);
                    for pid in self.resolve_player_targets(controller_id, targets, player) {
                        self.change_life(pid, -amt);
                    }
                }
                EffectSpec::DrawCards { count, player } => {
                    let n = self
                        .eval_value(controller_id, source_id, x_value, count)
                        .max(0) as u32;
                    for pid in self.resolve_player_targets(controller_id, targets, player) {
                        self.draw_cards(pid, n);
                    }
                }
                EffectSpec::DiscardCards { count, player } => {
                    for pid in self.resolve_player_targets(controller_id, targets, player) {
                        for _ in 0..*count {
                            if let Some(cid) = self.players[pid].hand.last().copied() {
                                self.discard_card(pid, cid);
                            }
                        }
                    }
                }
                EffectSpec::Destroy {
                    target,
                    can_regenerate,
                } => {
                    for t in self.resolve_effect_targets(controller_id, source_id, targets, target) {
                        if let TargetId::Object(oid) = t {
                            self.destroy_permanent(oid, *can_regenerate);
                        }
                    }
                }
                EffectSpec::Exile { target } => {
                    for t in self.resolve_effect_targets(controller_id, source_id, targets, target) {
                        if let TargetId::Object(oid) = t {
                            self.move_object(oid, Zone::Exile);
                        }
                    }
                }
                EffectSpec::ReturnToHand { target } => {
                    for t in self.resolve_effect_targets(controller_id, source_id, targets, target) {
                        if let TargetId::Object(oid) = t {
                            self.move_object(oid, Zone::Hand);
                        }
                    }
                }
                EffectSpec::ReturnToBattlefield { target, tapped } => {
                    for t in self.resolve_effect_targets(controller_id, source_id, targets, target) {
                        if let TargetId::Object(oid) = t {
                            self.put_onto_battlefield(oid, controller_id);
                            if *tapped {
                                if let Some(o) = self.objects.get_mut(oid) {
                                    o.tapped = true;
                                }
                            }
                        }
                    }
                }
                EffectSpec::CounterSpell { target } => {
                    for t in self.resolve_effect_targets(controller_id, source_id, targets, target) {
                        if let TargetId::Object(oid) = t {
                            self.counter_stack_object(oid);
                        }
                    }
                }
                EffectSpec::Pump {
                    target,
                    power,
                    toughness,
                    duration,
                } => {
                    for t in self.resolve_effect_targets(controller_id, source_id, targets, target) {
                        if let TargetId::Object(oid) = t {
                            let ts = self.next_timestamp();
                            self.add_continuous_effect(ContinuousEffect {
                                source_id: Some(source_id),
                                controller_id,
                                timestamp: ts,
                                duration: *duration,
                                target: ContinuousTarget::Single(oid),
                                kind: ContinuousEffectKind::ModifyPt {
                                    power: *power,
                                    toughness: *toughness,
                                },
                                created_turn: self.turn_number,
                                dependency_group: None,
                                depends_on: None,
                            });
                        }
                    }
                }
                EffectSpec::GrantKeyword {
                    target,
                    keyword,
                    duration,
                } => {
                    for t in self.resolve_effect_targets(controller_id, source_id, targets, target) {
                        if let TargetId::Object(oid) = t {
                            let ts = self.next_timestamp();
                            self.add_continuous_effect(ContinuousEffect {
                                source_id: Some(source_id),
                                controller_id,
                                timestamp: ts,
                                duration: *duration,
                                target: ContinuousTarget::Single(oid),
                                kind: ContinuousEffectKind::AddKeyword(keyword.clone()),
                                created_turn: self.turn_number,
                                dependency_group: None,
                                depends_on: None,
                            });
                        }
                    }
                }
                EffectSpec::AddMana { mana } => {
                    if let Some(p) = self.players.get_mut(controller_id) {
                        p.mana_pool.add_pool(mana);
                    }
                }
                EffectSpec::AddCounters {
                    target,
                    counter,
                    count,
                } => {
                    for t in self.resolve_effect_targets(controller_id, source_id, targets, target) {
                        if let TargetId::Object(oid) = t {
                            if let Some(o) = self.objects.get_mut(oid) {
                                o.add_counters(counter.clone(), *count);
                                self.emit_event(GameEvent::CounterAdded {
                                    object_id: oid,
                                    counter: counter.clone(),
                                    count: *count,
                                });
                            }
                        } else if let TargetId::Player(pid) = t {
                            if matches!(counter, CounterType::Poison) {
                                if let Some(p) = self.players.get_mut(pid) {
                                    p.poison += *count;
                                }
                            }
                        }
                    }
                    apply_layers(self);
                }
                EffectSpec::RemoveCounters {
                    target,
                    counter,
                    count,
                } => {
                    for t in self.resolve_effect_targets(controller_id, source_id, targets, target) {
                        if let TargetId::Object(oid) = t {
                            if let Some(o) = self.objects.get_mut(oid) {
                                let removed = o.remove_counters(counter, *count);
                                if removed > 0 {
                                    self.emit_event(GameEvent::CounterRemoved {
                                        object_id: oid,
                                        counter: counter.clone(),
                                        count: removed,
                                    });
                                }
                            }
                        }
                    }
                    apply_layers(self);
                }
                EffectSpec::CreateToken {
                    token,
                    count,
                    tapped_and_attacking,
                } => {
                    for _ in 0..*count {
                        let _ = self.create_token(controller_id, token, *tapped_and_attacking);
                    }
                }
                EffectSpec::Tap { target } => {
                    for t in self.resolve_effect_targets(controller_id, source_id, targets, target) {
                        if let TargetId::Object(oid) = t {
                            if let Some(o) = self.objects.get_mut(oid) {
                                if !o.tapped {
                                    o.tapped = true;
                                    self.emit_event(GameEvent::PermanentTapped { object_id: oid });
                                }
                            }
                        }
                    }
                }
                EffectSpec::Untap { target } => {
                    for t in self.resolve_effect_targets(controller_id, source_id, targets, target) {
                        if let TargetId::Object(oid) = t {
                            if let Some(o) = self.objects.get_mut(oid) {
                                if o.tapped {
                                    o.tapped = false;
                                    self.emit_event(GameEvent::PermanentUntapped { object_id: oid });
                                }
                            }
                        }
                    }
                }
                EffectSpec::Mill { count, player } => {
                    for pid in self.resolve_player_targets(controller_id, targets, player) {
                        for _ in 0..*count {
                            if let Some(cid) = self.players[pid].library.last().copied() {
                                self.move_object(cid, Zone::Graveyard);
                            }
                        }
                    }
                }
                EffectSpec::Scry { count } => {
                    // Non-interactive fallback: keep top `count` cards on top (choices can override via SubmitChoice).
                    let _ = count;
                }
                EffectSpec::DestroyAll {
                    filter,
                    can_regenerate,
                } => {
                    let matching: Vec<ObjectId> = self
                        .battlefield
                        .iter()
                        .copied()
                        .filter(|&oid| {
                            matches_object(self, oid, controller_id, Some(source_id), filter)
                        })
                        .collect();
                    for oid in matching {
                        self.destroy_permanent(oid, *can_regenerate);
                    }
                }
                EffectSpec::DamageAll {
                    filter,
                    amount,
                    include_players,
                } => {
                    let dmg = self
                        .eval_value(controller_id, source_id, x_value, amount)
                        .max(0) as u32;
                    let matching: Vec<ObjectId> = self
                        .battlefield
                        .iter()
                        .copied()
                        .filter(|&oid| {
                            matches_object(self, oid, controller_id, Some(source_id), filter)
                        })
                        .collect();
                    for oid in matching {
                        self.deal_damage(Some(source_id), TargetId::Object(oid), dmg, false);
                    }
                    if *include_players {
                        for pid in self.living_players() {
                            self.deal_damage(Some(source_id), TargetId::Player(pid), dmg, false);
                        }
                    }
                }
                EffectSpec::PumpAll {
                    filter,
                    power,
                    toughness,
                    duration,
                } => {
                    let ts = self.next_timestamp();
                    self.add_continuous_effect(ContinuousEffect {
                        source_id: Some(source_id),
                        controller_id,
                        timestamp: ts,
                        duration: *duration,
                        target: ContinuousTarget::Filter(filter.clone()),
                        kind: ContinuousEffectKind::ModifyPt {
                            power: *power,
                            toughness: *toughness,
                        },
                        created_turn: self.turn_number,
                        dependency_group: None,
                        depends_on: None,
                    });
                }
                EffectSpec::ApplyContinuous {
                    kind,
                    target,
                    duration,
                } => {
                    let resolved_target = match target {
                        ContinuousTarget::Single(_) => target.clone(),
                        _ => target.clone(),
                    };
                    let ts = self.next_timestamp();
                    self.add_continuous_effect(ContinuousEffect {
                        source_id: Some(source_id),
                        controller_id,
                        timestamp: ts,
                        duration: *duration,
                        target: resolved_target,
                        kind: kind.clone(),
                        created_turn: self.turn_number,
                        dependency_group: None,
                        depends_on: None,
                    });
                }
                EffectSpec::SearchLibraryToHand { filter } => {
                    let found = self.players[controller_id]
                        .library
                        .iter()
                        .copied()
                        .find(|&oid| {
                            let mut lib_filter = filter.clone();
                            lib_filter.zone = Some(Zone::Library);
                            matches_object(self, oid, controller_id, Some(source_id), &lib_filter)
                        });
                    if let Some(oid) = found {
                        self.move_object(oid, Zone::Hand);
                    }
                    self.shuffle_library(controller_id);
                }
                EffectSpec::SearchLibraryToBattlefield { filter, tapped } => {
                    let found = self.players[controller_id]
                        .library
                        .iter()
                        .copied()
                        .find(|&oid| {
                            let mut lib_filter = filter.clone();
                            lib_filter.zone = Some(Zone::Library);
                            matches_object(self, oid, controller_id, Some(source_id), &lib_filter)
                        });
                    if let Some(oid) = found {
                        self.put_onto_battlefield(oid, controller_id);
                        if *tapped {
                            if let Some(o) = self.objects.get_mut(oid) {
                                o.tapped = true;
                            }
                        }
                    }
                    self.shuffle_library(controller_id);
                }
                EffectSpec::CustomScript { hook, .. } => {
                    self.push_log(format!("Executed custom script hook: {hook}"));
                }
            }
        }
    }

    fn eval_value(
        &self,
        controller_id: PlayerId,
        source_id: ObjectId,
        x_value: u32,
        spec: &ValueSpec,
    ) -> i32 {
        match spec {
            ValueSpec::Fixed(n) => *n,
            ValueSpec::X => x_value as i32,
            ValueSpec::SourcePower => self
                .objects
                .get(source_id)
                .and_then(|o| o.effective.power)
                .unwrap_or(0),
            ValueSpec::CountMatching(filter) => self
                .objects
                .keys()
                .filter(|&oid| matches_object(self, oid, controller_id, Some(source_id), filter))
                .count() as i32,
        }
    }

    fn resolve_effect_targets(
        &self,
        controller_id: PlayerId,
        source_id: ObjectId,
        targets: &[TargetId],
        spec: &EffectTarget,
    ) -> Vec<TargetId> {
        match spec {
            EffectTarget::FirstTarget => targets.first().copied().into_iter().collect(),
            EffectTarget::TargetIndex(i) => targets.get(*i).copied().into_iter().collect(),
            EffectTarget::Source => vec![TargetId::Object(source_id)],
            EffectTarget::Controller => vec![TargetId::Player(controller_id)],
            EffectTarget::EachOpponent => self
                .living_players()
                .into_iter()
                .filter(|&p| p != controller_id)
                .map(TargetId::Player)
                .collect(),
            EffectTarget::EachPlayer => self
                .living_players()
                .into_iter()
                .map(TargetId::Player)
                .collect(),
            EffectTarget::AllMatching(filter) => self
                .battlefield
                .iter()
                .copied()
                .filter(|&oid| matches_object(self, oid, controller_id, Some(source_id), filter))
                .map(TargetId::Object)
                .collect(),
        }
    }

    fn resolve_player_targets(
        &self,
        controller_id: PlayerId,
        targets: &[TargetId],
        spec: &PlayerTarget,
    ) -> Vec<PlayerId> {
        match spec {
            PlayerTarget::Controller => vec![controller_id],
            PlayerTarget::TargetPlayer(i) => match targets.get(*i) {
                Some(TargetId::Player(pid)) => vec![*pid],
                _ => Vec::new(),
            },
            PlayerTarget::EachOpponent => self
                .living_players()
                .into_iter()
                .filter(|&p| p != controller_id)
                .collect(),
            PlayerTarget::EachPlayer => self.living_players(),
            PlayerTarget::ActivePlayer => self.active_player().into_iter().collect(),
        }
    }

    pub fn counter_stack_object(&mut self, stack_oid: ObjectId) -> bool {
        let Some(pos) = self.stack.iter().position(|e| e.id == stack_oid) else {
            return false;
        };
        let entry = self.stack.remove(pos);
        self.push_log(format!("{} is countered.", entry.name));
        self.emit_event(GameEvent::SpellCountered {
            object_id: entry.id,
        });
        match entry.kind {
            StackEntryKind::Spell => self.move_object(entry.id, Zone::Graveyard),
            _ => {
                self.objects.remove(entry.id);
            }
        }
        true
    }

    // -------------------------------------------------------------------------
    // Combat Phase Logic
    // -------------------------------------------------------------------------

    pub fn eligible_attackers(&self, player_id: PlayerId) -> Vec<ObjectId> {
        self.battlefield
            .iter()
            .copied()
            .filter(|&oid| {
                let Some(obj) = self.objects.get(oid) else {
                    return false;
                };
                obj.effective.controller_id == player_id
                    && obj.is_creature()
                    && !obj.tapped
                    && !obj.has_keyword(&Keyword::Defender)
                    && (!obj.summoning_sick || obj.has_keyword(&Keyword::Haste))
            })
            .collect()
    }

    pub fn valid_defenders(&self, attacking_player: PlayerId) -> Vec<TargetId> {
        let mut defenders = Vec::new();
        for pid in self.living_players() {
            if pid != attacking_player {
                defenders.push(TargetId::Player(pid));
            }
        }
        for &oid in &self.battlefield {
            if let Some(obj) = self.objects.get(oid) {
                if obj.is_planeswalker() && obj.effective.controller_id != attacking_player {
                    defenders.push(TargetId::Object(oid));
                }
            }
        }
        defenders
    }

    pub fn eligible_blockers(&self, defending_player: PlayerId) -> Vec<ObjectId> {
        self.battlefield
            .iter()
            .copied()
            .filter(|&oid| {
                let Some(obj) = self.objects.get(oid) else {
                    return false;
                };
                obj.effective.controller_id == defending_player && obj.is_creature() && !obj.tapped
            })
            .collect()
    }

    fn handle_declare_attackers(
        &mut self,
        player_id: PlayerId,
        attackers: &[(ObjectId, TargetId)],
        eligible: &[ObjectId],
        valid_defenders: &[TargetId],
    ) -> CoreResult<()> {
        let mut seen = BTreeSet::new();
        for &(aid, def) in attackers {
            if !seen.insert(aid) {
                return Err(CoreError::IllegalAttacker(
                    aid,
                    "creature declared attacking twice".into(),
                ));
            }
            if !eligible.contains(&aid) {
                return Err(CoreError::IllegalAttacker(
                    aid,
                    "creature cannot legally attack".into(),
                ));
            }
            if !valid_defenders.contains(&def) {
                return Err(CoreError::IllegalAttacker(
                    aid,
                    format!("invalid defender {def}"),
                ));
            }
        }

        self.combat.attackers.clear();
        self.combat.attackers_declared = true;
        self.pending_choice = None;

        for &(aid, def) in attackers {
            let has_vigilance = self
                .objects
                .get(aid)
                .map(|o| o.has_keyword(&Keyword::Vigilance))
                .unwrap_or(false);
            if !has_vigilance {
                if let Some(o) = self.objects.get_mut(aid) {
                    o.tapped = true;
                }
                self.emit_event(GameEvent::PermanentTapped { object_id: aid });
            }
            self.combat.attackers.push(AttackAssignment {
                attacker_id: aid,
                defender: def,
                blockers: Vec::new(),
            });
            self.emit_event(GameEvent::AttackerDeclared {
                attacker_id: aid,
                defender: def,
            });
        }

        if attackers.is_empty() {
            self.push_log(format!(
                "{} declares no attackers.",
                self.players[player_id].name
            ));
        } else {
            self.push_log(format!(
                "{} declares {} attacker(s).",
                self.players[player_id].name,
                attackers.len()
            ));
        }

        self.check_sbas_and_triggers();
        if !self.game_over && self.pending_choice.is_none() {
            self.grant_priority(self.active_player_index);
        }
        Ok(())
    }

    fn handle_declare_blockers(
        &mut self,
        player_id: PlayerId,
        blockers: &[(ObjectId, ObjectId)],
        eligible: &[ObjectId],
        valid_attackers: &[ObjectId],
    ) -> CoreResult<()> {
        let mut used_blockers = BTreeSet::new();
        let mut counts_per_attacker: std::collections::BTreeMap<ObjectId, usize> =
            std::collections::BTreeMap::new();

        for &(bid, aid) in blockers {
            if !used_blockers.insert(bid) {
                return Err(CoreError::IllegalBlocker(
                    bid,
                    "creature cannot block more than one attacker".into(),
                ));
            }
            if !eligible.contains(&bid) {
                return Err(CoreError::IllegalBlocker(
                    bid,
                    "creature cannot legally block".into(),
                ));
            }
            if !valid_attackers.contains(&aid) {
                return Err(CoreError::IllegalBlocker(
                    bid,
                    format!("{aid} is not an attacking creature"),
                ));
            }
            // Evasion checks: Flying requires Flying or Reach.
            let atk = &self.objects[aid];
            let blk = &self.objects[bid];
            if atk.has_keyword(&Keyword::Flying)
                && !blk.has_keyword(&Keyword::Flying)
                && !blk.has_keyword(&Keyword::Reach)
            {
                return Err(CoreError::IllegalBlocker(
                    bid,
                    "cannot block creature with flying without flying or reach".into(),
                ));
            }
            *counts_per_attacker.entry(aid).or_insert(0) += 1;
        }

        // Menace check: if blocked at all, must be blocked by >= 2 creatures.
        for (&aid, &cnt) in &counts_per_attacker {
            if cnt == 1 && self.objects[aid].has_keyword(&Keyword::Menace) {
                return Err(CoreError::IllegalBlocker(
                    aid,
                    "creature with menace must be blocked by two or more creatures".into(),
                ));
            }
        }

        self.combat.blockers_declared = true;
        self.pending_choice = None;

        for &(bid, aid) in blockers {
            if let Some(slot) = self
                .combat
                .attackers
                .iter_mut()
                .find(|a| a.attacker_id == aid)
            {
                slot.blockers.push(bid);
            }
            self.emit_event(GameEvent::BlockerDeclared {
                blocker_id: bid,
                attacker_id: aid,
            });
        }

        self.push_log(format!(
            "{} declares {} blocker(s).",
            self.players[player_id].name,
            blockers.len()
        ));

        self.check_sbas_and_triggers();
        if !self.game_over && self.pending_choice.is_none() {
            self.grant_priority(self.active_player_index);
        }
        Ok(())
    }

    fn any_combat_creature_has_first_strike(&self) -> bool {
        for a in &self.combat.attackers {
            if let Some(o) = self.objects.get(a.attacker_id) {
                if o.has_keyword(&Keyword::FirstStrike) || o.has_keyword(&Keyword::DoubleStrike) {
                    return true;
                }
            }
            for &bid in &a.blockers {
                if let Some(o) = self.objects.get(bid) {
                    if o.has_keyword(&Keyword::FirstStrike) || o.has_keyword(&Keyword::DoubleStrike)
                    {
                        return true;
                    }
                }
            }
        }
        false
    }

    fn deal_combat_damage(&mut self, first_strike_step: bool) {
        let assignments = self.combat.attackers.clone();
        // Collect all simultaneous damage packets first, then apply together.
        let mut packets: Vec<(ObjectId, TargetId, u32)> = Vec::new();

        for a in &assignments {
            let Some(atk_obj) = self.objects.get(a.attacker_id) else {
                continue;
            };
            if atk_obj.zone != Zone::Battlefield {
                continue;
            }
            let atk_fs = atk_obj.has_keyword(&Keyword::FirstStrike);
            let atk_ds = atk_obj.has_keyword(&Keyword::DoubleStrike);
            let atk_strikes_now = if first_strike_step {
                atk_fs || atk_ds
            } else {
                !atk_fs || atk_ds
            };

            let live_blockers: Vec<ObjectId> = a
                .blockers
                .iter()
                .copied()
                .filter(|&bid| {
                    self.objects
                        .get(bid)
                        .map(|o| o.zone == Zone::Battlefield)
                        .unwrap_or(false)
                })
                .collect();

            if atk_strikes_now {
                let mut remaining_dmg = atk_obj.effective.power.unwrap_or(0).max(0) as u32;
                let has_trample = atk_obj.has_keyword(&Keyword::Trample);
                let has_deathtouch = atk_obj.has_keyword(&Keyword::Deathtouch);

                if remaining_dmg > 0 {
                    if a.blockers.is_empty() {
                        packets.push((a.attacker_id, a.defender, remaining_dmg));
                    } else if live_blockers.is_empty() {
                        // Was blocked, but all blockers left battlefield: only Trample deals damage to defender.
                        if has_trample {
                            packets.push((a.attacker_id, a.defender, remaining_dmg));
                        }
                    } else {
                        for (idx, &bid) in live_blockers.iter().enumerate() {
                            if remaining_dmg == 0 {
                                break;
                            }
                            let blk = &self.objects[bid];
                            let lethal_needed = if has_deathtouch {
                                1
                            } else {
                                let tough = blk.effective.toughness.unwrap_or(0).max(0) as u32;
                                tough.saturating_sub(blk.damage_marked)
                            };
                            let is_last = idx + 1 == live_blockers.len();
                            let assign = if is_last && !has_trample {
                                remaining_dmg
                            } else {
                                remaining_dmg.min(lethal_needed)
                            };
                            if assign > 0 {
                                packets.push((a.attacker_id, TargetId::Object(bid), assign));
                                remaining_dmg -= assign;
                            }
                        }
                        if remaining_dmg > 0 && has_trample {
                            packets.push((a.attacker_id, a.defender, remaining_dmg));
                        }
                    }
                }
            }

            // Each live blocker assigns damage to the attacker if it strikes this step.
            for &bid in &live_blockers {
                let blk_obj = &self.objects[bid];
                let blk_fs = blk_obj.has_keyword(&Keyword::FirstStrike);
                let blk_ds = blk_obj.has_keyword(&Keyword::DoubleStrike);
                let blk_strikes_now = if first_strike_step {
                    blk_fs || blk_ds
                } else {
                    !blk_fs || blk_ds
                };
                if blk_strikes_now {
                    let dmg = blk_obj.effective.power.unwrap_or(0).max(0) as u32;
                    if dmg > 0 {
                        packets.push((bid, TargetId::Object(a.attacker_id), dmg));
                    }
                }
            }
        }

        for (src, target, dmg) in packets {
            self.deal_damage(Some(src), target, dmg, true);
        }
    }

    // -------------------------------------------------------------------------
    // Choice Submission Handling
    // -------------------------------------------------------------------------

    fn handle_submit_choice(
        &mut self,
        player_id: PlayerId,
        kind: &ChoiceKind,
        response: ChoiceResponse,
    ) -> CoreResult<()> {
        match (kind, response) {
            (
                ChoiceKind::Mulligan {
                    mulligan_count,
                    cards_to_bottom,
                },
                ChoiceResponse::Mulligan { keep, bottom_cards },
            ) => {
                if keep {
                    if bottom_cards.len() != *cards_to_bottom {
                        return Err(CoreError::InvalidChoice(format!(
                            "must put exactly {cards_to_bottom} card(s) on bottom of library"
                        )));
                    }
                    for &cid in &bottom_cards {
                        if !self.players[player_id].hand.contains(&cid) {
                            return Err(CoreError::InvalidChoice(
                                "bottom card is not in hand".into(),
                            ));
                        }
                    }
                    for cid in bottom_cards {
                        self.players[player_id].hand.retain(|&id| id != cid);
                        self.players[player_id].push_library_bottom(cid);
                        if let Some(o) = self.objects.get_mut(cid) {
                            o.zone = Zone::Library;
                            o.zcc += 1;
                        }
                    }
                    self.players[player_id].mulligan_done = true;
                    self.pending_choice = None;
                    self.prompt_next_mulligan();
                } else {
                    // London mulligan: shuffle hand into library, draw 7, increment mulligan count.
                    let hand: Vec<ObjectId> = std::mem::take(&mut self.players[player_id].hand);
                    for cid in hand {
                        self.players[player_id].library.push(cid);
                        if let Some(o) = self.objects.get_mut(cid) {
                            o.zone = Zone::Library;
                            o.zcc += 1;
                        }
                    }
                    self.shuffle_library(player_id);
                    let hand_size = self.config.starting_hand_size as u32;
                    self.draw_cards(player_id, hand_size);
                    let new_count = (*mulligan_count + 1).min(self.config.starting_hand_size as u32);
                    self.players[player_id].mulligan_count = new_count;
                    self.pending_choice = None;
                    self.prompt_next_mulligan();
                }
                Ok(())
            }
            (
                ChoiceKind::ChooseObjects {
                    min,
                    max,
                    candidates,
                    reason,
                    ..
                },
                ChoiceResponse::Objects(chosen),
            ) => {
                if chosen.len() < *min || chosen.len() > *max {
                    return Err(CoreError::InvalidChoice(format!(
                        "expected {min}..={max} objects, got {}",
                        chosen.len()
                    )));
                }
                for &oid in &chosen {
                    if !candidates.contains(&oid) {
                        return Err(CoreError::InvalidChoice(format!(
                            "object {oid} is not a valid candidate"
                        )));
                    }
                }
                self.pending_choice = None;
                match reason {
                    ObjectChoiceReason::CleanupDiscard => {
                        for oid in chosen {
                            self.discard_card(player_id, oid);
                        }
                        self.finish_cleanup_step();
                    }
                    ObjectChoiceReason::LegendRuleKeep { .. } => {
                        let keep = chosen[0];
                        for &oid in candidates {
                            if oid != keep {
                                self.move_object(oid, Zone::Graveyard);
                            }
                        }
                        apply_layers(self);
                        self.check_sbas_and_triggers();
                        if !self.game_over && self.pending_choice.is_none() {
                            let idx = self.priority_player_index.unwrap_or(self.active_player_index);
                            self.grant_priority(idx);
                        }
                    }
                    ObjectChoiceReason::DiscardEffect => {
                        for oid in chosen {
                            self.discard_card(player_id, oid);
                        }
                    }
                    ObjectChoiceReason::SacrificeEffect => {
                        for oid in chosen {
                            self.move_object(oid, Zone::Graveyard);
                        }
                    }
                    ObjectChoiceReason::ScryTop => {}
                    ObjectChoiceReason::SearchLibraryToHand => {
                        for oid in chosen {
                            self.move_object(oid, Zone::Hand);
                        }
                        self.shuffle_library(player_id);
                    }
                    ObjectChoiceReason::SearchLibraryToBattlefield { tapped } => {
                        for oid in chosen {
                            self.put_onto_battlefield(oid, player_id);
                            if *tapped {
                                if let Some(o) = self.objects.get_mut(oid) {
                                    o.tapped = true;
                                }
                            }
                        }
                        self.shuffle_library(player_id);
                    }
                }
                Ok(())
            }
            (ChoiceKind::ChooseYesNo { .. }, ChoiceResponse::YesNo(_))
            | (ChoiceKind::ChooseOption { .. }, ChoiceResponse::OptionIndex(_))
            | (ChoiceKind::ChooseColor { .. }, ChoiceResponse::Color(_))
            | (ChoiceKind::ChooseNumber { .. }, ChoiceResponse::Number(_))
            | (ChoiceKind::ChooseTargets { .. }, ChoiceResponse::Targets(_)) => {
                self.pending_choice = None;
                let idx = self.priority_player_index.unwrap_or(self.active_player_index);
                self.grant_priority(idx);
                Ok(())
            }
            _ => Err(CoreError::InvalidChoice(
                "choice response variant does not match pending choice".into(),
            )),
        }
    }

    // -------------------------------------------------------------------------
    // State-Based Actions & Triggered Abilities (MTG Rules 117.5, 603, 704)
    // -------------------------------------------------------------------------

    /// Perform all applicable State-Based Actions in a fixpoint loop, then place waiting
    /// triggered abilities onto the stack in APNAP order. Returns `true` if anything happened.
    pub fn check_sbas_and_triggers(&mut self) -> bool {
        let mut any_happened = false;

        loop {
            let blocked_on_choice = self
                .pending_choice
                .as_ref()
                .map(|c| !matches!(c.kind, ChoiceKind::Priority))
                .unwrap_or(false);
            if self.game_over || blocked_on_choice {
                break;
            }
            apply_layers(self);

            if self.perform_sba_pass() {
                any_happened = true;
                self.check_game_over();
                continue;
            }

            if self.flush_pending_triggers() {
                any_happened = true;
                continue;
            }

            break;
        }

        self.check_game_over();
        any_happened
    }

    fn perform_sba_pass(&mut self) -> bool {
        let mut changed = false;

        // 704.5a / 704.5b / 704.5c: player loss conditions
        let pids = self.turn_order.clone();
        for pid in pids {
            let p = &self.players[pid];
            if p.has_lost {
                continue;
            }
            let reason = if p.life <= 0 {
                Some("0 or less life")
            } else if p.drew_from_empty_library {
                Some("drawing from an empty library")
            } else if p.poison >= 10 {
                Some("10 or more poison counters")
            } else {
                None
            };
            if let Some(r) = reason {
                self.player_loses(pid, r.to_string());
                changed = true;
            }
        }

        // 704.5d: tokens in non-battlefield zones cease to exist
        let dead_tokens: Vec<ObjectId> = self
            .objects
            .iter()
            .filter_map(|(oid, o)| {
                (o.is_token && !matches!(o.zone, Zone::Battlefield | Zone::Stack)).then_some(oid)
            })
            .collect();
        for oid in dead_tokens {
            self.remove_from_zone_lists(oid);
            self.objects.remove(oid);
            changed = true;
        }

        // 704.5q: +1/+1 and -1/-1 counters cancel pairwise
        for &oid in &self.battlefield {
            if let Some(obj) = self.objects.get_mut(oid) {
                let plus = obj.counter_count(&CounterType::PlusOnePlusOne);
                let minus = obj.counter_count(&CounterType::MinusOneMinusOne);
                let cancel = plus.min(minus);
                if cancel > 0 {
                    obj.remove_counters(&CounterType::PlusOnePlusOne, cancel);
                    obj.remove_counters(&CounterType::MinusOneMinusOne, cancel);
                    changed = true;
                }
            }
        }

        // 704.5f (0 toughness), 704.5g/h (lethal / deathtouch damage), 704.5i (0 loyalty), 704.5m (unattached aura)
        let mut to_graveyard_direct = Vec::new();
        let mut to_destroy = Vec::new();

        for &oid in &self.battlefield {
            let Some(obj) = self.objects.get(oid) else {
                continue;
            };
            if obj.is_creature() {
                let tough = obj.effective.toughness.unwrap_or(0);
                if tough <= 0 {
                    // Rule 704.5f: put directly into graveyard (bypasses Indestructible!).
                    to_graveyard_direct.push(oid);
                } else if obj.damage_marked >= tough as u32 || obj.deathtouch_damaged {
                    // Rule 704.5g/h: destroy (respects Indestructible & Regeneration).
                    to_destroy.push(oid);
                }
            }
            if obj.is_planeswalker() && obj.counter_count(&CounterType::Loyalty) == 0 {
                to_graveyard_direct.push(oid);
            }
            if obj
                .effective
                .subtypes
                .iter()
                .any(|s| s.eq_ignore_case("Aura"))
            {
                let attached_ok = obj
                    .attached_to
                    .and_then(|t| self.objects.get(t))
                    .map(|t| t.zone == Zone::Battlefield)
                    .unwrap_or(false);
                if !attached_ok {
                    to_graveyard_direct.push(oid);
                }
            }
        }

        for oid in to_graveyard_direct {
            if self
                .objects
                .get(oid)
                .map(|o| o.zone == Zone::Battlefield)
                .unwrap_or(false)
            {
                self.move_object(oid, Zone::Graveyard);
                changed = true;
            }
        }
        for oid in to_destroy {
            if self
                .objects
                .get(oid)
                .map(|o| o.zone == Zone::Battlefield)
                .unwrap_or(false)
                && self.destroy_permanent(oid, true)
            {
                changed = true;
            }
        }

        if changed {
            return true;
        }

        // 704.5j: Legend Rule — if a player controls 2+ legendary permanents with the same name,
        // issue a non-blocking `ChooseObjects` prompt to pick the one to keep.
        let violations = find_legend_rule_violations(self);
        if let Some((pid, name, ids)) = violations.into_iter().next() {
            let cid = self.next_choice_id();
            self.pending_choice = Some(PendingChoice {
                id: cid,
                player_id: pid,
                kind: ChoiceKind::ChooseObjects {
                    prompt: format!(
                        "Legend rule: choose one legendary permanent named '{name}' to keep"
                    ),
                    min: 1,
                    max: 1,
                    candidates: ids,
                    reason: ObjectChoiceReason::LegendRuleKeep { legend_name: name },
                },
            });
            return true;
        }

        false
    }

    fn flush_pending_triggers(&mut self) -> bool {
        if self.pending_triggers.is_empty() {
            return false;
        }
        let triggers = std::mem::take(&mut self.pending_triggers);
        // APNAP ordering: active player's triggers placed on stack first, then subsequent players.
        let mut apnap_order = Vec::with_capacity(self.turn_order.len());
        let len = self.turn_order.len();
        for offset in 0..len {
            apnap_order.push(self.turn_order[(self.active_player_index + offset) % len]);
        }

        let mut placed = false;
        for pid in apnap_order {
            for trig in triggers.iter().filter(|t| t.controller_id == pid) {
                // Auto-select first legal target for each required target spec (if any).
                let mut auto_targets = Vec::new();
                let mut legal = true;
                for spec in &trig.target_specs {
                    let candidates = legal_targets(self, pid, Some(trig.source_id), spec);
                    if candidates.len() < spec.min {
                        legal = false;
                        break;
                    }
                    if let Some(&first) = candidates.first() {
                        auto_targets.push(first);
                    }
                }
                if !legal {
                    continue;
                }
                let ts = self.next_timestamp();
                let stack_obj = GameObject::new_stack_ability(
                    format!("{} trigger", trig.name),
                    trig.description.clone(),
                    pid,
                    ts,
                );
                let stack_oid = self.objects.insert(stack_obj);
                self.stack.push(StackEntry {
                    id: stack_oid,
                    source_id: trig.source_id,
                    kind: StackEntryKind::TriggeredAbility,
                    controller_id: pid,
                    name: format!("{} trigger", trig.name),
                    rules_text: trig.description.clone(),
                    mana_cost: ManaCost::zero(),
                    targets: auto_targets,
                    target_specs: trig.target_specs.clone(),
                    x_value: 0,
                    effects: trig.effects.clone(),
                });
                self.push_log(format!("{} triggers ({}).", trig.name, trig.description));
                placed = true;
            }
        }
        placed
    }

    fn player_loses(&mut self, pid: PlayerId, reason: String) {
        if self.players[pid].has_lost {
            return;
        }
        let pname = self.players[pid].name.clone();
        self.players[pid].has_lost = true;
        self.players[pid].lost_reason = Some(reason.clone());
        self.push_log(format!("{pname} loses the game ({reason})."));
        self.emit_event(GameEvent::PlayerLost {
            player_id: pid,
            reason,
        });
    }

    fn check_game_over(&mut self) {
        if self.game_over {
            return;
        }
        let living = self.living_players();
        if living.len() <= 1 {
            self.game_over = true;
            self.winner = living.first().copied();
            let reason = match self.winner {
                Some(w) => format!("{} wins the game!", self.players[w].name),
                None => "The game is a draw.".into(),
            };
            self.game_over_reason = Some(reason.clone());
            self.pending_choice = None;
            self.push_log(reason.clone());
            self.emit_event(GameEvent::GameEnded {
                winner: self.winner,
                reason,
            });
        }
    }

    // -------------------------------------------------------------------------
    // Core Primitives: Damage, Life, Draw, Zone Changes, Destruction, Triggers
    // -------------------------------------------------------------------------

    /// Deal damage from `source_id` to `target`, applying replacement/prevention effects,
    /// Deathtouch, and Lifelink.
    pub fn deal_damage(
        &mut self,
        source_id: Option<ObjectId>,
        target: TargetId,
        raw_amount: u32,
        is_combat: bool,
    ) -> u32 {
        if raw_amount == 0 {
            return 0;
        }

        let mut amount = raw_amount;
        let mut applied_replacements: BTreeSet<u64> = BTreeSet::new();

        // Apply replacement & prevention effects (Rule 614.5: each applies at most once per event).
        for idx in 0..self.replacement_effects.len() {
            let rep = self.replacement_effects[idx].clone();
            if rep.used || applied_replacements.contains(&rep.id) {
                continue;
            }
            // Check source still on battlefield if duration is WhileOnBattlefield.
            if rep.duration == Duration::WhileOnBattlefield {
                if let Some(sid) = rep.source_id {
                    if self
                        .objects
                        .get(sid)
                        .map(|o| o.zone != Zone::Battlefield)
                        .unwrap_or(true)
                    {
                        continue;
                    }
                }
            }
            match &rep.kind {
                ReplacementEffectKind::MultiplyDamage {
                    factor,
                    target_filter,
                } => {
                    let ok = Self::replacement_target_matches(
                        self,
                        target,
                        rep.controller_id,
                        rep.source_id,
                        target_filter.as_ref(),
                    );
                    if ok {
                        amount = amount.saturating_mul(*factor);
                        applied_replacements.insert(rep.id);
                    }
                }
                ReplacementEffectKind::PreventDamage {
                    amount: prevent,
                    target_filter,
                } => {
                    let ok = Self::replacement_target_matches(
                        self,
                        target,
                        rep.controller_id,
                        rep.source_id,
                        target_filter.as_ref(),
                    );
                    if ok {
                        if *prevent == 0 {
                            amount = 0;
                        } else {
                            let reduced = amount.min(*prevent);
                            amount -= reduced;
                            if rep.duration == Duration::OneUse {
                                self.replacement_effects[idx].used = true;
                            }
                        }
                        applied_replacements.insert(rep.id);
                    }
                }
                _ => {}
            }
        }

        if amount == 0 {
            return 0;
        }

        let (has_lifelink, has_deathtouch, src_controller) = source_id
            .and_then(|sid| self.objects.get(sid))
            .map(|o| {
                (
                    o.has_keyword(&Keyword::Lifelink),
                    o.has_keyword(&Keyword::Deathtouch),
                    Some(o.effective.controller_id),
                )
            })
            .unwrap_or((false, false, None));

        match target {
            TargetId::Player(pid) => {
                if self.players.contains_key(pid) {
                    self.change_life(pid, -(amount as i32));
                }
            }
            TargetId::Object(oid) => {
                if let Some(obj) = self.objects.get_mut(oid) {
                    if obj.zone == Zone::Battlefield {
                        if obj.is_creature() {
                            obj.damage_marked = obj.damage_marked.saturating_add(amount);
                            if has_deathtouch {
                                obj.deathtouch_damaged = true;
                            }
                        } else if obj.is_planeswalker() {
                            obj.remove_counters(&CounterType::Loyalty, amount);
                        }
                    }
                }
            }
        }

        if has_lifelink {
            if let Some(ctrl) = src_controller {
                self.gain_life(ctrl, amount as i32);
            }
        }

        self.emit_event(GameEvent::DamageDealt {
            source_id,
            target,
            amount,
            is_combat,
        });
        amount
    }

    fn replacement_target_matches(
        state: &GameState,
        target: TargetId,
        controller_id: PlayerId,
        source_id: Option<ObjectId>,
        filter: Option<&ObjectFilter>,
    ) -> bool {
        let Some(f) = filter else {
            return true;
        };
        match target {
            TargetId::Object(oid) => matches_object(state, oid, controller_id, source_id, f),
            TargetId::Player(_) => false,
        }
    }

    pub fn gain_life(&mut self, player_id: PlayerId, raw_amount: i32) {
        if raw_amount <= 0 || !self.players.contains_key(player_id) {
            return;
        }
        let mut amount = raw_amount;
        for rep in &self.replacement_effects {
            if rep.used {
                continue;
            }
            if let ReplacementEffectKind::BonusLifeGain { bonus, controller } = rep.kind {
                let matches = match controller {
                    ControllerFilter::Any => true,
                    ControllerFilter::You => rep.controller_id == player_id,
                    ControllerFilter::Opponent => rep.controller_id != player_id,
                    ControllerFilter::Player(pid) => pid == player_id,
                };
                if matches {
                    amount += bonus;
                }
            }
        }
        self.change_life(player_id, amount);
    }

    pub fn change_life(&mut self, player_id: PlayerId, delta: i32) {
        if delta == 0 {
            return;
        }
        let Some(p) = self.players.get_mut(player_id) else {
            return;
        };
        p.life += delta;
        let new_life = p.life;
        self.emit_event(GameEvent::LifeChanged {
            player_id,
            delta,
            new_life,
        });
    }

    pub fn draw_cards(&mut self, player_id: PlayerId, count: u32) {
        for _ in 0..count {
            let Some(player) = self.players.get_mut(player_id) else {
                return;
            };
            if let Some(card_id) = player.library.pop() {
                player.hand.push(card_id);
                if let Some(o) = self.objects.get_mut(card_id) {
                    o.zone = Zone::Hand;
                    o.zcc += 1;
                }
                self.emit_event(GameEvent::CardDrawn {
                    player_id,
                    object_id: card_id,
                });
            } else {
                player.drew_from_empty_library = true;
            }
        }
    }

    pub fn discard_card(&mut self, player_id: PlayerId, oid: ObjectId) {
        self.move_object(oid, Zone::Graveyard);
        self.emit_event(GameEvent::CardDiscarded {
            player_id,
            object_id: oid,
        });
    }

    /// Destroy a permanent (respecting Indestructible and Regeneration shields).
    /// Returns `true` if the permanent was destroyed or regenerated.
    pub fn destroy_permanent(&mut self, oid: ObjectId, can_regenerate: bool) -> bool {
        let Some(obj) = self.objects.get(oid) else {
            return false;
        };
        if obj.zone != Zone::Battlefield {
            return false;
        }
        if obj.has_keyword(&Keyword::Indestructible) {
            return false;
        }
        if can_regenerate && obj.regeneration_shields > 0 {
            if let Some(o) = self.objects.get_mut(oid) {
                o.regeneration_shields -= 1;
                o.damage_marked = 0;
                o.deathtouch_damaged = false;
                o.tapped = true;
            }
            self.combat.remove_creature(oid);
            return true;
        }
        self.move_object(oid, Zone::Graveyard);
        true
    }

    pub fn put_onto_battlefield(&mut self, oid: ObjectId, controller_id: PlayerId) {
        let from_zone = self
            .objects
            .get(oid)
            .map(|o| o.zone)
            .unwrap_or(Zone::Outside);
        self.remove_from_zone_lists(oid);
        let ts = self.next_timestamp();
        let mut enters_tapped = false;
        let mut enters_counters: Vec<(CounterType, u32)> = Vec::new();

        if let Some(obj) = self.objects.get_mut(oid) {
            for rep in &obj.base_replacement_effects {
                match &rep.kind {
                    ReplacementEffectKind::EntersTapped => enters_tapped = true,
                    ReplacementEffectKind::EntersWithCounters { counter, count } => {
                        enters_counters.push((counter.clone(), *count));
                    }
                    _ => {}
                }
            }
            obj.zone = Zone::Battlefield;
            obj.base_controller_id = controller_id;
            obj.zcc += 1;
            obj.timestamp = ts;
            obj.tapped = enters_tapped;
            obj.damage_marked = 0;
            obj.deathtouch_damaged = false;
            obj.entered_turn = self.turn_number;
            obj.summoning_sick = obj.base_card_types.contains(CardType::CREATURE);
            if let Some(loy) = obj.base_loyalty {
                if loy > 0 {
                    obj.add_counters(CounterType::Loyalty, loy as u32);
                }
            }
            for (ct, cnt) in enters_counters {
                obj.add_counters(ct, cnt);
            }
        }

        self.battlefield.push(oid);
        self.register_object_replacement_effects(oid);
        apply_layers(self);

        self.emit_event(GameEvent::ZoneChange {
            object_id: oid,
            from: from_zone,
            to: Zone::Battlefield,
            controller_id,
        });
    }

    pub fn attach(&mut self, attachment_id: ObjectId, target_id: ObjectId) {
        if let Some(old_target) = self.objects.get(attachment_id).and_then(|o| o.attached_to) {
            if let Some(old_obj) = self.objects.get_mut(old_target) {
                old_obj.attachments.retain(|&id| id != attachment_id);
            }
        }
        if let Some(att) = self.objects.get_mut(attachment_id) {
            att.attached_to = Some(target_id);
        }
        if let Some(tgt) = self.objects.get_mut(target_id) {
            if !tgt.attachments.contains(&attachment_id) {
                tgt.attachments.push(attachment_id);
            }
        }
        apply_layers(self);
    }

    /// Move an object to `target_zone`, checking `ExileInsteadOfGraveyard` replacement effects.
    pub fn move_object(&mut self, oid: ObjectId, mut target_zone: Zone) {
        let Some((from_zone, owner_id, controller_id, is_creature)) = self.objects.get(oid).map(|o| {
            (
                o.zone,
                o.owner_id,
                o.effective.controller_id,
                o.is_creature(),
            )
        }) else {
            return;
        };

        // Check `ExileInsteadOfGraveyard` replacement effects.
        if target_zone == Zone::Graveyard {
            let exile_instead = self.replacement_effects.iter().any(|rep| {
                if rep.used {
                    return false;
                }
                if rep.duration == Duration::WhileOnBattlefield {
                    if let Some(sid) = rep.source_id {
                        if self
                            .objects
                            .get(sid)
                            .map(|o| o.zone != Zone::Battlefield)
                            .unwrap_or(true)
                        {
                            return false;
                        }
                    }
                }
                if let ReplacementEffectKind::ExileInsteadOfGraveyard { filter } = &rep.kind {
                    matches_object(self, oid, rep.controller_id, rep.source_id, filter)
                } else {
                    false
                }
            });
            if exile_instead {
                target_zone = Zone::Exile;
            }
        }

        // Snapshot triggers BEFORE removing from battlefield so `Dies`/`LeavesBattlefield` triggers fire with LKI!
        if from_zone == Zone::Battlefield && target_zone != Zone::Battlefield {
            self.check_leaves_battlefield_triggers(oid, target_zone, controller_id);
        }

        self.remove_from_zone_lists(oid);
        if from_zone == Zone::Battlefield {
            self.combat.remove_creature(oid);
            // Detach any attachments on or from this object.
            if let Some(att_target) = self.objects.get(oid).and_then(|o| o.attached_to) {
                if let Some(t) = self.objects.get_mut(att_target) {
                    t.attachments.retain(|&id| id != oid);
                }
            }
            let attached_children = self
                .objects
                .get(oid)
                .map(|o| o.attachments.clone())
                .unwrap_or_default();
            for child in attached_children {
                if let Some(c) = self.objects.get_mut(child) {
                    c.attached_to = None;
                }
            }
        }

        let ts = self.next_timestamp();
        if let Some(obj) = self.objects.get_mut(oid) {
            obj.zone = target_zone;
            obj.zcc += 1;
            obj.timestamp = ts;
            obj.tapped = false;
            obj.damage_marked = 0;
            obj.deathtouch_damaged = false;
            obj.regeneration_shields = 0;
            obj.attached_to = None;
            obj.attachments.clear();
            obj.counters.clear();
            obj.base_controller_id = owner_id;
            obj.reset_effective();
        }

        match target_zone {
            Zone::Library => self.players[owner_id].library.push(oid),
            Zone::Hand => self.players[owner_id].hand.push(oid),
            Zone::Graveyard => self.players[owner_id].graveyard.push(oid),
            Zone::Exile => self.players[owner_id].exile.push(oid),
            Zone::Command => self.players[owner_id].command.push(oid),
            Zone::Battlefield => self.battlefield.push(oid),
            Zone::Stack | Zone::Outside => {}
        }

        let event = GameEvent::ZoneChange {
            object_id: oid,
            from: from_zone,
            to: target_zone,
            controller_id,
        };
        self.emit_event_with_creature_hint(event, is_creature);
    }

    fn remove_from_zone_lists(&mut self, oid: ObjectId) {
        self.battlefield.retain(|&id| id != oid);
        for (_, p) in self.players.iter_mut() {
            p.library.retain(|&id| id != oid);
            p.hand.retain(|&id| id != oid);
            p.graveyard.retain(|&id| id != oid);
            p.exile.retain(|&id| id != oid);
            p.command.retain(|&id| id != oid);
        }
    }

    // -------------------------------------------------------------------------
    // Event Bus, Watchers & Trigger Matching
    // -------------------------------------------------------------------------

    fn emit_event(&mut self, event: GameEvent) {
        let is_creature = match &event {
            GameEvent::ZoneChange { object_id, .. } => self
                .objects
                .get(*object_id)
                .map(|o| o.is_creature())
                .unwrap_or(false),
            _ => false,
        };
        self.emit_event_with_creature_hint(event, is_creature);
    }

    fn emit_event_with_creature_hint(&mut self, event: GameEvent, is_creature: bool) {
        for (_, w) in self.watchers.iter_mut() {
            w.observe(&event, is_creature);
        }
        self.check_event_triggers(&event);
        self.event_history.push(event.clone());
        self.recent_events.push(event);
    }

    fn queue_step_triggers(&mut self, step: Step, active_player: PlayerId) {
        let bf = self.battlefield.clone();
        for oid in bf {
            let Some(obj) = self.objects.get(oid) else {
                continue;
            };
            let ctrl = obj.effective.controller_id;
            let name = obj.effective.name.clone();
            let trigs = obj.effective.triggered_abilities.clone();
            for trig in trigs {
                let matched = match (&trig.condition, step) {
                    (TriggerCondition::BeginningOfUpkeep { controller }, Step::Upkeep)
                    | (TriggerCondition::BeginningOfEndStep { controller }, Step::EndStep) => {
                        Self::matches_controller_filter(*controller, ctrl, active_player)
                    }
                    _ => false,
                };
                if matched {
                    self.pending_triggers.push(PendingTrigger {
                        source_id: oid,
                        controller_id: ctrl,
                        name: name.clone(),
                        description: trig.description,
                        target_specs: trig.targets,
                        effects: trig.effects,
                        optional: trig.optional,
                    });
                }
            }
        }
    }

    fn check_leaves_battlefield_triggers(
        &mut self,
        leaving_oid: ObjectId,
        to_zone: Zone,
        _controller_id: PlayerId,
    ) {
        let bf = self.battlefield.clone();
        for oid in bf {
            let Some(obj) = self.objects.get(oid) else {
                continue;
            };
            let ctrl = obj.effective.controller_id;
            let name = obj.effective.name.clone();
            let trigs = obj.effective.triggered_abilities.clone();
            for trig in trigs {
                let matched = match &trig.condition {
                    TriggerCondition::Dies { filter, self_only } => {
                        to_zone == Zone::Graveyard
                            && if *self_only {
                                oid == leaving_oid
                            } else {
                                matches_object(self, leaving_oid, ctrl, Some(oid), filter)
                            }
                    }
                    TriggerCondition::LeavesBattlefield { filter, self_only } => {
                        if *self_only {
                            oid == leaving_oid
                        } else {
                            matches_object(self, leaving_oid, ctrl, Some(oid), filter)
                        }
                    }
                    _ => false,
                };
                if matched {
                    self.pending_triggers.push(PendingTrigger {
                        source_id: oid,
                        controller_id: ctrl,
                        name: name.clone(),
                        description: trig.description,
                        target_specs: trig.targets,
                        effects: trig.effects,
                        optional: trig.optional,
                    });
                }
            }
        }
    }

    fn check_event_triggers(&mut self, event: &GameEvent) {
        let bf = self.battlefield.clone();
        for oid in bf {
            let Some(obj) = self.objects.get(oid) else {
                continue;
            };
            let ctrl = obj.effective.controller_id;
            let name = obj.effective.name.clone();
            let trigs = obj.effective.triggered_abilities.clone();
            for trig in trigs {
                let matched = match (&trig.condition, event) {
                    (
                        TriggerCondition::EntersBattlefield { filter, self_only },
                        GameEvent::ZoneChange {
                            object_id,
                            to: Zone::Battlefield,
                            ..
                        },
                    ) => {
                        if *self_only {
                            *object_id == oid
                        } else {
                            matches_object(self, *object_id, ctrl, Some(oid), filter)
                        }
                    }
                    (
                        TriggerCondition::Landfall,
                        GameEvent::ZoneChange {
                            object_id,
                            to: Zone::Battlefield,
                            controller_id,
                            ..
                        },
                    ) => {
                        *controller_id == ctrl
                            && self
                                .objects
                                .get(*object_id)
                                .map(|o| o.is_land())
                                .unwrap_or(false)
                    }
                    (
                        TriggerCondition::Attacks { self_only },
                        GameEvent::AttackerDeclared { attacker_id, .. },
                    ) => !*self_only || *attacker_id == oid,
                    (
                        TriggerCondition::DealsCombatDamageToPlayer { self_only },
                        GameEvent::DamageDealt {
                            source_id,
                            target: TargetId::Player(_),
                            is_combat: true,
                            amount,
                        },
                    ) => *amount > 0 && (!*self_only || *source_id == Some(oid)),
                    (
                        TriggerCondition::CastSpell { filter, controller },
                        GameEvent::SpellCast {
                            player_id,
                            object_id,
                        },
                    ) => {
                        Self::matches_controller_filter(*controller, ctrl, *player_id)
                            && matches_object(self, *object_id, ctrl, Some(oid), filter)
                    }
                    (
                        TriggerCondition::GainLife { controller },
                        GameEvent::LifeChanged {
                            player_id, delta, ..
                        },
                    ) => *delta > 0 && Self::matches_controller_filter(*controller, ctrl, *player_id),
                    (
                        TriggerCondition::DrawCard { controller },
                        GameEvent::CardDrawn { player_id, .. },
                    ) => Self::matches_controller_filter(*controller, ctrl, *player_id),
                    _ => false,
                };
                if matched {
                    self.pending_triggers.push(PendingTrigger {
                        source_id: oid,
                        controller_id: ctrl,
                        name: name.clone(),
                        description: trig.description,
                        target_specs: trig.targets,
                        effects: trig.effects,
                        optional: trig.optional,
                    });
                }
            }
        }
    }

    fn matches_controller_filter(
        filter: ControllerFilter,
        source_ctrl: PlayerId,
        event_player: PlayerId,
    ) -> bool {
        match filter {
            ControllerFilter::Any => true,
            ControllerFilter::You => event_player == source_ctrl,
            ControllerFilter::Opponent => event_player != source_ctrl,
            ControllerFilter::Player(pid) => event_player == pid,
        }
    }

    fn push_log(&mut self, text: String) {
        let seq = self.next_log_seq;
        self.next_log_seq += 1;
        self.log.push(LogEntry {
            seq,
            turn: self.turn_number,
            phase: self.phase,
            step: self.step,
            text,
        });
    }

    /// Re-apply `apply_layers` publicly (useful for tests or external state mutations).
    pub fn recalculate_layers(&mut self) {
        apply_layers(self);
    }

    /// Replay a recorded sequence of actions from an initial cloned state to verify determinism.
    pub fn replay_actions(
        initial: &GameState,
        actions: &[ActionRecord],
    ) -> CoreResult<GameState> {
        let mut state = initial.clone();
        for rec in actions {
            state.apply_action(rec.player_id, rec.action.clone())?;
        }
        Ok(state)
    }

    /// Helper to get a basic land card def by color name (Plains, Island, Swamp, Mountain, Forest).
    pub fn register_basic_lands(&mut self) -> [CardDefId; 5] {
        [
            self.register_card_def(CardDef::basic_land(
                "Plains",
                SubType::plains(),
                ManaColor::White,
            )),
            self.register_card_def(CardDef::basic_land(
                "Island",
                SubType::island(),
                ManaColor::Blue,
            )),
            self.register_card_def(CardDef::basic_land(
                "Swamp",
                SubType::swamp(),
                ManaColor::Black,
            )),
            self.register_card_def(CardDef::basic_land(
                "Mountain",
                SubType::mountain(),
                ManaColor::Red,
            )),
            self.register_card_def(CardDef::basic_land(
                "Forest",
                SubType::forest(),
                ManaColor::Green,
            )),
        ]
    }
}
