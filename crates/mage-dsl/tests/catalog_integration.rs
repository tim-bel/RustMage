use mage_dsl::{
    verify_card_pool, CardPool, CardSearchQuery, CardType, Color, ScriptAction, ScriptContext,
    ScriptEngine, SuperType,
};
use std::path::PathBuf;

fn workspace_data_sets() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../data/sets")
}

#[test]
fn curated_vertical_slice_loads_verifies_and_runs_scripts() {
    let curated_path = workspace_data_sets().join("curated/vertical_slice.toml");
    let cards = CardPool::load_file(&curated_path).expect("load curated vertical_slice.toml");
    assert!(
        cards.len() >= 35,
        "expected >=35 curated vertical-slice cards, got {}",
        cards.len()
    );

    let pool = CardPool::from_cards(cards);
    let report = verify_card_pool(&pool);
    assert!(report.is_ok(), "curated verify errors: {:?}", report.errors);
    assert_eq!(report.warnings.len(), 0, "curated verify warnings: {:?}", report.warnings);

    // Check iconic cards across all archetypes
    for name in [
        "Plains",
        "Island",
        "Swamp",
        "Mountain",
        "Forest",
        "Grizzly Bears",
        "Serra Angel",
        "Llanowar Elves",
        "Lightning Bolt",
        "Counterspell",
        "Giant Growth",
        "Swords to Plowshares",
        "Doom Blade",
        "Wrath of God",
        "Divination",
        "Sol Ring",
        "Pacifism",
        "Glorious Anthem",
        "Cryptic Command",
        "Fireball",
        "Night's Whisper",
    ] {
        assert!(
            pool.get_by_name(name).is_some(),
            "missing vertical-slice card: {name}"
        );
    }

    // Verify Rhai script hooks on Night's Whisper and Fireball actually execute
    let engine = ScriptEngine::new();
    let nw = pool.get_by_name("Night's Whisper").unwrap();
    let nw_script = nw.scripts.as_ref().unwrap().on_resolve.as_deref().unwrap();
    let actions = engine
        .execute(nw_script, ScriptContext::new("nw1", "alice", vec![], 0))
        .unwrap();
    assert_eq!(
        actions,
        vec![
            ScriptAction::DrawCards {
                player: "alice".into(),
                count: 2
            },
            ScriptAction::LoseLife {
                player: "alice".into(),
                amount: 2
            }
        ]
    );

    let fb = pool.get_by_name("Fireball").unwrap();
    let fb_script = fb.scripts.as_ref().unwrap().on_resolve.as_deref().unwrap();
    let fb_actions = engine
        .execute(
            fb_script,
            ScriptContext::new("fb1", "alice", vec!["bob".into(), "bear".into()], 7),
        )
        .unwrap();
    assert_eq!(
        fb_actions,
        vec![
            ScriptAction::DealDamage {
                target: "bob".into(),
                amount: 3
            },
            ScriptAction::DealDamage {
                target: "bear".into(),
                amount: 3
            }
        ]
    );
}

#[test]
fn full_migrated_catalog_loads_searches_and_verifies() {
    let data_dir = workspace_data_sets();
    let pool = CardPool::load_from_dir(&data_dir).expect("load full data/sets catalog");
    assert!(
        pool.len() >= 32_000,
        "expected >=32,000 migrated cards, got {}",
        pool.len()
    );
    assert!(
        pool.sets().len() >= 500,
        "expected >=500 sets, got {}",
        pool.sets().len()
    );

    // Curated override merges printings from XMage sets
    let bolt = pool.get_by_name("Lightning Bolt").expect("Lightning Bolt");
    assert_eq!(bolt.mana_cost, "{R}");
    assert_eq!(bolt.cmc, 1);
    assert!(
        !bolt.printings.is_empty(),
        "curated override should preserve XMage set printings"
    );

    // Search API test
    let angels = pool.search(&CardSearchQuery {
        text: Some("Serra".into()),
        colors: vec![Color::W],
        card_type: Some(CardType::Creature),
        subtype: Some("Angel".into()),
        cmc_min: Some(5),
        cmc_max: Some(5),
        limit: Some(25),
        ..Default::default()
    });
    assert!(angels.total >= 1);
    assert!(angels.cards.iter().any(|c| c.name == "Serra Angel"));

    // Basic lands present with Basic supertype
    let basics = pool.search(&CardSearchQuery {
        supertype: Some(SuperType::Basic),
        card_type: Some(CardType::Land),
        ..Default::default()
    });
    assert!(basics.total >= 5);

    // Full Mage.Verify-style pool verification
    let report = verify_card_pool(&pool);
    assert!(
        report.is_ok(),
        "full catalog verification had {} errors, first 5: {:?}",
        report.errors.len(),
        &report.errors[..report.errors.len().min(5)]
    );
    assert!(report.scripts_compiled >= 2);
}

#[test]
fn vertical_slice_cards_play_end_to_end_in_mage_core() {
    use mage_core::{GameAction, GameConfig, GameState, TargetId, Zone};
    use mage_dsl::register_pool_in_game;

    let curated_path = workspace_data_sets().join("curated/vertical_slice.toml");
    let pool = CardPool::from_cards(CardPool::load_file(&curated_path).expect("load curated"));

    let mut state = GameState::new(
        42,
        GameConfig {
            starting_life: 20,
            starting_hand_size: 0,
            skip_mulligans: true,
            first_player_skips_draw: true,
        },
    );
    let registered = register_pool_in_game(&pool, &mut state);
    assert_eq!(registered, pool.len());

    let p1 = state.add_player("Alice", false);
    let p2 = state.add_player("Bob", false);

    // Give each player library cards so nobody decks out
    for _ in 0..10 {
        let m = state.card_def_by_name("Mountain").unwrap();
        state.add_card_to_library(p1, m).unwrap();
        let f = state.card_def_by_name("Forest").unwrap();
        state.add_card_to_library(p2, f).unwrap();
    }

    // Put Mountain, Lightning Bolt, Grizzly Bears, and Glorious Anthem into zones
    let mountain_def = state.card_def_by_name("Mountain").unwrap();
    let bolt_def = state.card_def_by_name("Lightning Bolt").unwrap();
    let bear_def = state.card_def_by_name("Grizzly Bears").unwrap();
    let anthem_def = state.card_def_by_name("Glorious Anthem").unwrap();

    let mountain_id = state.add_card_to_zone(p1, mountain_def, Zone::Hand).unwrap();
    let bolt_id = state.add_card_to_zone(p1, bolt_def, Zone::Hand).unwrap();
    let bear_id = state.add_card_to_zone(p1, bear_def, Zone::Battlefield).unwrap();
    let _anthem_id = state.add_card_to_zone(p1, anthem_def, Zone::Battlefield).unwrap();

    state.start_game().expect("start game");

    // Advance from Upkeep/Draw to Precombat Main by passing priority as needed
    for _ in 0..12 {
        if state.step == mage_core::Step::PrecombatMain {
            break;
        }
        let prio = state.priority_player().unwrap();
        state.apply_action(prio, GameAction::PassPriority).unwrap();
    }
    assert_eq!(state.step, mage_core::Step::PrecombatMain);

    // Glorious Anthem (+1/+1 static ability from vertical_slice.toml) buffs Grizzly Bears 2/2 -> 3/3!
    assert_eq!(state.objects[bear_id].effective.power, Some(3));
    assert_eq!(state.objects[bear_id].effective.toughness, Some(3));

    // Play Mountain, tap for {R}, cast Lightning Bolt at Bob, both pass -> Bob drops 20 -> 17!
    state
        .apply_action(p1, GameAction::PlayLand { object_id: mountain_id })
        .expect("play mountain");
    state
        .apply_action(
            p1,
            GameAction::TapForMana {
                object_id: mountain_id,
                color: Some(mage_core::ManaColor::Red),
            },
        )
        .expect("tap mountain");
    state
        .apply_action(
            p1,
            GameAction::CastSpell {
                object_id: bolt_id,
                targets: vec![TargetId::Player(p2)],
                x_value: 0,
                mode: None,
            },
        )
        .expect("cast lightning bolt");

    // Both players pass priority to resolve Lightning Bolt
    let p_a = state.priority_player().unwrap();
    state.apply_action(p_a, GameAction::PassPriority).unwrap();
    let p_b = state.priority_player().unwrap();
    state.apply_action(p_b, GameAction::PassPriority).unwrap();

    assert_eq!(state.players[p2].life, 17);
    assert!(state.stack.is_empty());
}
