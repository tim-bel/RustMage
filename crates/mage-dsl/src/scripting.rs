//! Sandboxed Rhai scripting runtime for custom card hooks (`Tier 3` & custom effects).

use rhai::{AST, Dynamic, Engine, Scope};
use serde::{Deserialize, Serialize};
use std::sync::{Arc, Mutex};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum ScriptError {
    #[error("Rhai syntax/compile error: {0}")]
    Compile(String),
    #[error("Rhai runtime error: {0}")]
    Runtime(String),
}

/// Pure, replay-safe action emitted by a Rhai card script.
/// The rules engine (`mage-core`) applies these actions to `GameState` without exposing
/// raw mutable pointers to the scripting VM.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ScriptAction {
    DealDamage { target: String, amount: i64 },
    DrawCards { player: String, count: i64 },
    GainLife { player: String, amount: i64 },
    LoseLife { player: String, amount: i64 },
    BoostCreature { target: String, power: i64, toughness: i64 },
    DestroyTarget { target: String },
    ExileTarget { target: String },
    CounterSpell { target: String },
    AddMana { player: String, mana: String },
    CreateToken { player: String, name: String, power: i64, toughness: i64 },
    AddCounter { target: String, counter: String, count: i64 },
    Scry { player: String, count: i64 },
    Mill { player: String, count: i64 },
    ReturnToHand { target: String },
    Log { message: String },
}

/// Execution context passed into Rhai card scripts as `ctx`.
#[derive(Debug, Clone, Default)]
pub struct ScriptContext {
    pub source_id: String,
    pub controller_id: String,
    pub targets: Vec<String>,
    pub x_value: i64,
    actions: Arc<Mutex<Vec<ScriptAction>>>,
}

impl ScriptContext {
    pub fn new(
        source_id: impl Into<String>,
        controller_id: impl Into<String>,
        targets: Vec<String>,
        x_value: i64,
    ) -> Self {
        Self {
            source_id: source_id.into(),
            controller_id: controller_id.into(),
            targets,
            x_value,
            actions: Arc::new(Mutex::new(Vec::new())),
        }
    }

    pub fn take_actions(&self) -> Vec<ScriptAction> {
        let mut guard = self.actions.lock().expect("script actions mutex poisoned");
        std::mem::take(&mut *guard)
    }

    fn push(&mut self, action: ScriptAction) {
        self.actions
            .lock()
            .expect("script actions mutex poisoned")
            .push(action);
    }

    pub fn first_target(&mut self) -> String {
        self.targets.first().cloned().unwrap_or_default()
    }

    pub fn target_count(&mut self) -> i64 {
        self.targets.len() as i64
    }

    pub fn target_at(&mut self, index: i64) -> String {
        if index < 0 {
            return String::new();
        }
        self.targets.get(index as usize).cloned().unwrap_or_default()
    }

    pub fn deal_damage(&mut self, target: String, amount: i64) {
        self.push(ScriptAction::DealDamage { target, amount });
    }

    pub fn draw_cards(&mut self, player: String, count: i64) {
        self.push(ScriptAction::DrawCards { player, count });
    }

    pub fn gain_life(&mut self, player: String, amount: i64) {
        self.push(ScriptAction::GainLife { player, amount });
    }

    pub fn lose_life(&mut self, player: String, amount: i64) {
        self.push(ScriptAction::LoseLife { player, amount });
    }

    pub fn boost_creature(&mut self, target: String, power: i64, toughness: i64) {
        self.push(ScriptAction::BoostCreature {
            target,
            power,
            toughness,
        });
    }

    pub fn destroy_target(&mut self, target: String) {
        self.push(ScriptAction::DestroyTarget { target });
    }

    pub fn exile_target(&mut self, target: String) {
        self.push(ScriptAction::ExileTarget { target });
    }

    pub fn counter_spell(&mut self, target: String) {
        self.push(ScriptAction::CounterSpell { target });
    }

    pub fn add_mana(&mut self, player: String, mana: String) {
        self.push(ScriptAction::AddMana { player, mana });
    }

    pub fn create_token(&mut self, player: String, name: String, power: i64, toughness: i64) {
        self.push(ScriptAction::CreateToken {
            player,
            name,
            power,
            toughness,
        });
    }

    pub fn add_counter(&mut self, target: String, counter: String, count: i64) {
        self.push(ScriptAction::AddCounter {
            target,
            counter,
            count,
        });
    }

    pub fn scry(&mut self, player: String, count: i64) {
        self.push(ScriptAction::Scry { player, count });
    }

    pub fn mill(&mut self, player: String, count: i64) {
        self.push(ScriptAction::Mill { player, count });
    }

    pub fn return_to_hand(&mut self, target: String) {
        self.push(ScriptAction::ReturnToHand { target });
    }

    pub fn log(&mut self, message: String) {
        self.push(ScriptAction::Log { message });
    }
}

/// Sandboxed Rhai engine configured for MTG card scripts.
pub struct ScriptEngine {
    engine: Engine,
}

impl Default for ScriptEngine {
    fn default() -> Self {
        Self::new()
    }
}

impl ScriptEngine {
    pub fn new() -> Self {
        let mut engine = Engine::new();
        engine.set_max_operations(10_000);
        engine.set_max_expr_depths(64, 32);
        engine.set_max_call_levels(16);

        engine
            .register_type_with_name::<ScriptContext>("ScriptContext")
            .register_get("source_id", |ctx: &mut ScriptContext| ctx.source_id.clone())
            .register_get("controller", |ctx: &mut ScriptContext| {
                ctx.controller_id.clone()
            })
            .register_get("x_value", |ctx: &mut ScriptContext| ctx.x_value)
            .register_fn("first_target", ScriptContext::first_target)
            .register_fn("target_count", ScriptContext::target_count)
            .register_fn("target_at", ScriptContext::target_at)
            .register_fn("deal_damage", ScriptContext::deal_damage)
            .register_fn("draw_cards", ScriptContext::draw_cards)
            .register_fn("gain_life", ScriptContext::gain_life)
            .register_fn("lose_life", ScriptContext::lose_life)
            .register_fn("boost_creature", ScriptContext::boost_creature)
            .register_fn("destroy_target", ScriptContext::destroy_target)
            .register_fn("exile_target", ScriptContext::exile_target)
            .register_fn("counter_spell", ScriptContext::counter_spell)
            .register_fn("add_mana", ScriptContext::add_mana)
            .register_fn("create_token", ScriptContext::create_token)
            .register_fn("add_counter", ScriptContext::add_counter)
            .register_fn("scry", ScriptContext::scry)
            .register_fn("mill", ScriptContext::mill)
            .register_fn("return_to_hand", ScriptContext::return_to_hand)
            .register_fn("log", ScriptContext::log);

        Self { engine }
    }

    /// Compile and syntax-check a Rhai card script without executing it.
    pub fn compile(&self, script: &str) -> Result<AST, ScriptError> {
        self.engine
            .compile(script)
            .map_err(|e| ScriptError::Compile(e.to_string()))
    }

    /// Execute a Rhai script with the provided context and return emitted actions.
    pub fn execute(&self, script: &str, ctx: ScriptContext) -> Result<Vec<ScriptAction>, ScriptError> {
        let ast = self.compile(script)?;
        self.execute_ast(&ast, ctx)
    }

    /// Execute a precompiled Rhai AST with the provided context.
    pub fn execute_ast(&self, ast: &AST, ctx: ScriptContext) -> Result<Vec<ScriptAction>, ScriptError> {
        let shared_actions = Arc::clone(&ctx.actions);
        let mut scope = Scope::new();
        scope.push("ctx", ctx);
        self.engine
            .run_ast_with_scope(&mut scope, ast)
            .map_err(|e| ScriptError::Runtime(e.to_string()))?;
        let _ = Dynamic::UNIT;
        let mut guard = shared_actions
            .lock()
            .expect("script actions mutex poisoned");
        Ok(std::mem::take(&mut *guard))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn executes_night_whisper_and_fireball_scripts() {
        let engine = ScriptEngine::new();

        let ctx = ScriptContext::new("card_1", "p1", vec![], 0);
        let actions = engine
            .execute(
                r#"
                ctx.draw_cards(ctx.controller, 2);
                ctx.lose_life(ctx.controller, 2);
                "#,
                ctx,
            )
            .unwrap();
        assert_eq!(
            actions,
            vec![
                ScriptAction::DrawCards {
                    player: "p1".into(),
                    count: 2
                },
                ScriptAction::LoseLife {
                    player: "p1".into(),
                    amount: 2
                },
            ]
        );

        // Fireball: X damage divided evenly rounded down among targets
        let fb_ctx = ScriptContext::new("fb_1", "p1", vec!["p2".into(), "c1".into()], 5);
        let fb_actions = engine
            .execute(
                r#"
                let n = ctx.target_count();
                if n > 0 {
                    let per = ctx.x_value / n;
                    if per > 0 {
                        for i in 0..n {
                            ctx.deal_damage(ctx.target_at(i), per);
                        }
                    }
                }
                "#,
                fb_ctx,
            )
            .unwrap();
        assert_eq!(
            fb_actions,
            vec![
                ScriptAction::DealDamage {
                    target: "p2".into(),
                    amount: 2
                },
                ScriptAction::DealDamage {
                    target: "c1".into(),
                    amount: 2
                },
            ]
        );
    }

    #[test]
    fn rejects_invalid_syntax() {
        let engine = ScriptEngine::new();
        assert!(engine.compile("let x = ;").is_err());
    }
}
