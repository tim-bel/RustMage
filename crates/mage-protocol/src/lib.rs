//! Client/server JSON protocol types and hidden-zone `GameView` redaction.

pub mod catalog;
pub mod convert;
pub mod lobby;
pub mod messages;
pub mod types;
pub mod views;

pub use convert::{phase_to_wire, step_to_wire};
pub use lobby::*;
pub use messages::*;
pub use types::*;
pub use views::*;

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_card(id: &str, name: &str, owner: &str) -> CardView {
        CardView {
            object_id: id.to_string(),
            name: name.to_string(),
            mana_cost: "{R}".to_string(),
            cmc: 1,
            colors: vec![ManaColor::R],
            card_types: vec!["Instant".to_string()],
            subtypes: vec![],
            supertypes: vec![],
            rules_text: "Lightning Bolt deals 3 damage to any target.".to_string(),
            keywords: vec![],
            power: None,
            toughness: None,
            loyalty: None,
            set_code: Some("M11".to_string()),
            owner_id: owner.to_string(),
            controller_id: owner.to_string(),
        }
    }

    fn sample_unredacted_game() -> GameView {
        GameView {
            game_id: "game-1".to_string(),
            turn_number: 1,
            phase: "precombat_main".to_string(),
            step: "main1".to_string(),
            active_player_id: "p1".to_string(),
            priority_player_id: Some("p1".to_string()),
            viewer_player_id: None,
            players: vec![
                PlayerView {
                    player_id: "p1".to_string(),
                    name: "Alice".to_string(),
                    is_ai: false,
                    life: 20,
                    poison: 0,
                    has_lost: false,
                    library_count: 53,
                    hand_count: 1,
                    hand: vec![sample_card("c1", "Lightning Bolt", "p1")],
                    battlefield: vec![],
                    graveyard: vec![],
                    exile: vec![],
                    command: vec![],
                    mana_pool: ManaPoolView::default(),
                    lands_played_this_turn: 0,
                    max_lands_per_turn: 1,
                },
                PlayerView {
                    player_id: "p2".to_string(),
                    name: "Bot".to_string(),
                    is_ai: true,
                    life: 20,
                    poison: 0,
                    has_lost: false,
                    library_count: 53,
                    hand_count: 1,
                    hand: vec![sample_card("c2", "Counterspell", "p2")],
                    battlefield: vec![],
                    graveyard: vec![],
                    exile: vec![],
                    command: vec![],
                    mana_pool: ManaPoolView::default(),
                    lands_played_this_turn: 0,
                    max_lands_per_turn: 1,
                },
            ],
            stack: vec![],
            combat: vec![],
            pending_choice: Some(PendingChoiceView::Priority {
                choice_id: "ch-1".to_string(),
                player_id: "p1".to_string(),
                legal_actions: vec![LegalActionHint {
                    kind: "cast_spell".to_string(),
                    object_id: Some("c1".to_string()),
                    ability_index: None,
                    label: "Cast Lightning Bolt".to_string(),
                    requires_target: true,
                }],
            }),
            game_over: false,
            winner_id: None,
            log: vec![GameLogEntry {
                seq: 1,
                turn: 1,
                phase: "precombat_main".to_string(),
                text: "Game started.".to_string(),
            }],
        }
    }

    #[test]
    fn redacts_opponent_hand_and_pending_choice() {
        let full = sample_unredacted_game();

        // View for p1: sees own hand & own pending choice, opponent hand is empty.
        let p1_view = full.redacted_for(Some("p1"));
        assert_eq!(p1_view.viewer_player_id.as_deref(), Some("p1"));
        assert_eq!(p1_view.players[0].hand.len(), 1);
        assert_eq!(p1_view.players[0].hand_count, 1);
        assert!(p1_view.players[1].hand.is_empty());
        assert_eq!(p1_view.players[1].hand_count, 1);
        assert!(p1_view.pending_choice.is_some());

        // View for p2: sees own hand, p1 hand & p1 pending choice redacted.
        let p2_view = full.redacted_for(Some("p2"));
        assert_eq!(p2_view.viewer_player_id.as_deref(), Some("p2"));
        assert!(p2_view.players[0].hand.is_empty());
        assert_eq!(p2_view.players[0].hand_count, 1);
        assert_eq!(p2_view.players[1].hand.len(), 1);
        assert!(p2_view.pending_choice.is_none());

        // Spectator view: both hands & pending choice redacted.
        let spec_view = full.redacted_for(None);
        assert!(spec_view.viewer_player_id.is_none());
        assert!(spec_view.players[0].hand.is_empty());
        assert!(spec_view.players[1].hand.is_empty());
        assert!(spec_view.pending_choice.is_none());
    }

    #[test]
    fn client_and_server_messages_json_tag_roundtrip() {
        let auth = ClientMessage::Authenticate {
            username: "Planeswalker".to_string(),
        };
        let json = serde_json::to_string(&auth).unwrap();
        assert!(json.contains(r#""type":"authenticate""#));
        assert_eq!(serde_json::from_str::<ClientMessage>(&json).unwrap(), auth);

        let get_lobby = ClientMessage::GetLobby;
        let json_lobby = serde_json::to_string(&get_lobby).unwrap();
        assert_eq!(json_lobby, r#"{"type":"get_lobby"}"#);
        assert_eq!(
            serde_json::from_str::<ClientMessage>(&json_lobby).unwrap(),
            get_lobby
        );

        let stop_spec = ClientMessage::StopSpectating {
            game_id: "g-42".to_string(),
        };
        let json_stop = serde_json::to_string(&stop_spec).unwrap();
        assert_eq!(json_stop, r#"{"type":"stop_spectating","game_id":"g-42"}"#);
        assert_eq!(
            serde_json::from_str::<ClientMessage>(&json_stop).unwrap(),
            stop_spec
        );

        let action = ClientMessage::GameAction {
            game_id: "g1".to_string(),
            action: PlayerAction::CastSpell {
                object_id: "c1".to_string(),
                targets: vec!["p2".to_string()],
                x_value: None,
                mode: None,
            },
        };
        let action_json = serde_json::to_string(&action).unwrap();
        assert!(action_json.contains(r#""type":"game_action""#));
        assert!(action_json.contains(r#""type":"cast_spell""#));
        assert_eq!(
            serde_json::from_str::<ClientMessage>(&action_json).unwrap(),
            action
        );

        let server = ServerMessage::GameState {
            game_id: "game-1".to_string(),
            view: sample_unredacted_game().redacted_for(Some("p1")),
        };
        let server_json = serde_json::to_string(&server).unwrap();
        assert!(server_json.contains(r#""type":"game_state""#));
        assert!(server_json.contains(r#""type":"priority""#));
        assert_eq!(
            serde_json::from_str::<ServerMessage>(&server_json).unwrap(),
            server
        );
    }

    #[test]
    fn from_state_strictly_redacts_hidden_zones() {
        let cfg = mage_core::GameConfig {
            skip_mulligans: true,
            ..Default::default()
        };
        let mut state = mage_core::GameState::new(42, cfg);
        state.register_basic_lands();
        let p1 = state.add_player("Alice", false);
        let p2 = state.add_player("Bob", true);
        let deck: Vec<&str> = vec!["Mountain"; 20];
        state.add_deck_by_names(p1, &deck).unwrap();
        state.add_deck_by_names(p2, &deck).unwrap();
        state.start_game().unwrap();

        let p1_view = GameView::from_state("g-live", &state, Some(p1));
        assert_eq!(p1_view.players[0].hand.len(), 7);
        assert_eq!(p1_view.players[0].hand_count, 7);
        assert_eq!(p1_view.players[0].library_count, 13);
        assert!(p1_view.players[1].hand.is_empty());
        assert_eq!(p1_view.players[1].hand_count, 7);
        assert_eq!(p1_view.players[1].library_count, 13);

        let p2_view = GameView::from_state("g-live", &state, Some(p2));
        assert!(p2_view.players[0].hand.is_empty());
        assert_eq!(p2_view.players[1].hand.len(), 7);

        let spec_view = GameView::from_state("g-live", &state, None);
        assert!(spec_view.players[0].hand.is_empty());
        assert!(spec_view.players[1].hand.is_empty());
        assert!(spec_view.pending_choice.is_none());
    }
}
