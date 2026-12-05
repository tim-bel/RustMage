use mage_core::*;

fn make_lightning_bolt() -> CardDef {
    CardDef::instant(
        "Lightning Bolt",
        "{R}",
        "Lightning Bolt deals 3 damage to any target.",
        vec![TargetSpec::any_target()],
        vec![EffectSpec::DealDamage {
            amount: ValueSpec::Fixed(3),
            target: EffectTarget::FirstTarget,
        }],
    )
}

fn make_giant_growth() -> CardDef {
    CardDef::instant(
        "Giant Growth",
        "{G}",
        "Target creature gets +3/+3 until end of turn.",
        vec![TargetSpec::creature()],
        vec![EffectSpec::Pump {
            target: EffectTarget::FirstTarget,
            power: 3,
            toughness: 3,
            duration: Duration::UntilEndOfTurn,
        }],
    )
}

fn make_counterspell() -> CardDef {
    CardDef::instant(
        "Counterspell",
        "{U}{U}",
        "Counter target spell.",
        vec![TargetSpec::spell()],
        vec![EffectSpec::CounterSpell {
            target: EffectTarget::FirstTarget,
        }],
    )
}

fn make_unsummon() -> CardDef {
    CardDef::instant(
        "Unsummon",
        "{U}",
        "Return target creature to its owner's hand.",
        vec![TargetSpec::creature()],
        vec![EffectSpec::ReturnToHand {
            target: EffectTarget::FirstTarget,
        }],
    )
}

fn make_grizzly_bears() -> CardDef {
    CardDef::creature(
        "Grizzly Bears",
        "{1}{G}",
        2,
        2,
        vec![SubType::new("Bear")],
        vec![],
    )
}

fn pass_both(state: &mut GameState) {
    let first = state.priority_player().expect("priority player");
    state.apply_action(first, GameAction::PassPriority).unwrap();
    if let Some(second) = state.priority_player() {
        if matches!(
            state.pending_choice.as_ref().map(|c| &c.kind),
            Some(ChoiceKind::Priority)
        ) {
            state
                .apply_action(second, GameAction::PassPriority)
                .unwrap();
        }
    }
}

fn advance_to_step(state: &mut GameState, target_step: Step) {
    for _ in 0..40 {
        if state.step == target_step || state.game_over {
            return;
        }
        let choice = state.pending_choice.clone().expect("pending choice");
        match choice.kind {
            ChoiceKind::Priority => {
                state
                    .apply_action(choice.player_id, GameAction::PassPriority)
                    .unwrap();
            }
            ChoiceKind::DeclareAttackers { .. } => {
                state
                    .apply_action(
                        choice.player_id,
                        GameAction::DeclareAttackers { attackers: vec![] },
                    )
                    .unwrap();
            }
            ChoiceKind::DeclareBlockers { .. } => {
                state
                    .apply_action(
                        choice.player_id,
                        GameAction::DeclareBlockers { blockers: vec![] },
                    )
                    .unwrap();
            }
            _ => panic!("unexpected choice while advancing: {:?}", choice.kind),
        }
    }
    panic!(
        "failed to reach step {:?}, currently at {:?}",
        target_step, state.step
    );
}

fn setup_two_player_game(seed: u64, skip_mulligans: bool) -> (GameState, PlayerId, PlayerId) {
    let mut state = GameState::new(
        seed,
        GameConfig {
            starting_life: 20,
            starting_hand_size: 2,
            skip_mulligans,
            first_player_skips_draw: true,
        },
    );
    state.register_basic_lands();
    state.register_card_def(make_grizzly_bears());
    state.register_card_def(make_lightning_bolt());
    state.register_card_def(make_giant_growth());
    state.register_card_def(make_counterspell());
    state.register_card_def(make_unsummon());

    let p1 = state.add_player("Alice", false);
    let p2 = state.add_player("Bob", false);

    let deck = vec![
        "Mountain",
        "Forest",
        "Island",
        "Mountain",
        "Forest",
        "Island",
        "Grizzly Bears",
        "Lightning Bolt",
        "Giant Growth",
        "Counterspell",
    ];
    state.add_deck_by_names(p1, &deck).unwrap();
    state.add_deck_by_names(p2, &deck).unwrap();
    state.start_game().unwrap();
    (state, p1, p2)
}

#[test]
fn mana_cost_and_pool_payment() {
    let cost = ManaCost::parse("{2}{R}{R}").unwrap();
    assert_eq!(cost.cmc(), 4);
    assert_eq!(cost.colors(), Color::RED);
    assert_eq!(cost.to_string(), "{2}{R}{R}");

    let hybrid = ManaCost::parse("{W/U}{U}{1}").unwrap();
    assert_eq!(hybrid.cmc(), 3);
    assert_eq!(hybrid.colors(), Color::WHITE | Color::BLUE);

    let mut pool = ManaPool::empty();
    pool.add(ManaColor::White, 1);
    pool.add(ManaColor::Blue, 1);
    pool.add(ManaColor::Red, 1);
    assert!(pool.can_pay(&hybrid, 0));
    pool.pay(&hybrid, 0).unwrap();
    assert_eq!(pool.total(), 0);

    // X spell cost
    let x_cost = ManaCost::parse("{X}{R}").unwrap();
    assert!(x_cost.has_x());
    assert_eq!(x_cost.cmc_with_x(5), 6);
    pool.add(ManaColor::Red, 4);
    assert!(pool.can_pay(&x_cost, 3));
    assert!(!pool.can_pay(&x_cost, 4));
    pool.pay(&x_cost, 3).unwrap();
    assert_eq!(pool.total(), 0);
}

#[test]
fn turn_phase_step_priority_and_land_limit() {
    let (mut state, p1, p2) = setup_two_player_game(42, true);
    assert_eq!(state.turn_number, 1);
    assert_eq!(state.active_player(), Some(p1));
    assert_eq!(state.step, Step::Upkeep);
    assert_eq!(state.players[p1].hand.len(), 2);

    // Advance to Precombat Main; P1 skipped draw on turn 1.
    advance_to_step(&mut state, Step::PrecombatMain);
    assert_eq!(state.players[p1].hand.len(), 2);

    // Give P1 two Mountains in hand and test land limit (1 per turn).
    let mtn_def = state.card_def_by_name("Mountain").unwrap();
    let m1 = state.add_card_to_zone(p1, mtn_def, Zone::Hand).unwrap();
    let m2 = state.add_card_to_zone(p1, mtn_def, Zone::Hand).unwrap();

    state
        .apply_action(p1, GameAction::PlayLand { object_id: m1 })
        .unwrap();
    assert_eq!(state.objects[m1].zone, Zone::Battlefield);

    let err = state
        .apply_action(p1, GameAction::PlayLand { object_id: m2 })
        .unwrap_err();
    assert_eq!(err, CoreError::LandLimitReached);

    // Tap Mountain for red mana; verify it empties upon step change (Rule 500.4).
    state
        .apply_action(
            p1,
            GameAction::TapForMana {
                object_id: m1,
                color: None,
            },
        )
        .unwrap();
    assert_eq!(state.players[p1].mana_pool.red, 1);
    pass_both(&mut state);
    assert_eq!(state.players[p1].mana_pool.total(), 0);

    // Advance all the way to Turn 2 (Bob's turn) -> Bob DOES draw on Turn 2.
    let bob_hand_before = state.players[p2].hand.len();
    while state.turn_number < 2 {
        advance_to_step(&mut state, Step::EndStep);
        pass_both(&mut state);
    }
    assert_eq!(state.turn_number, 2);
    assert_eq!(state.active_player(), Some(p2));
    advance_to_step(&mut state, Step::PrecombatMain);
    assert_eq!(state.players[p2].hand.len(), bob_hand_before + 1);
}

#[test]
fn stack_lifo_pump_saves_creature_from_bolt_and_counterspell_and_fizzle() {
    let (mut state, p1, p2) = setup_two_player_game(7, true);
    advance_to_step(&mut state, Step::PrecombatMain);

    let bears_def = state.card_def_by_name("Grizzly Bears").unwrap();
    let bolt_def = state.card_def_by_name("Lightning Bolt").unwrap();
    let growth_def = state.card_def_by_name("Giant Growth").unwrap();
    let counter_def = state.card_def_by_name("Counterspell").unwrap();
    let unsummon_def = state.card_def_by_name("Unsummon").unwrap();

    // Scenario 1: LIFO stack — Alice Bolts Bob's 2/2 Bear, Bob responds with Giant Growth -> Bear survives as 5/5 with 3 damage!
    let bear = state
        .add_card_to_zone(p2, bears_def, Zone::Battlefield)
        .unwrap();
    let bolt = state.add_card_to_zone(p1, bolt_def, Zone::Hand).unwrap();
    let growth = state.add_card_to_zone(p2, growth_def, Zone::Hand).unwrap();

    state.players[p1].mana_pool.add(ManaColor::Red, 1);
    state.players[p2].mana_pool.add(ManaColor::Green, 1);

    state
        .apply_action(
            p1,
            GameAction::CastSpell {
                object_id: bolt,
                targets: vec![TargetId::Object(bear)],
                x_value: 0,
                mode: None,
            },
        )
        .unwrap();
    // Alice passes priority to Bob
    state.apply_action(p1, GameAction::PassPriority).unwrap();
    // Bob casts Giant Growth targeting his Bear in response
    state
        .apply_action(
            p2,
            GameAction::CastSpell {
                object_id: growth,
                targets: vec![TargetId::Object(bear)],
                x_value: 0,
                mode: None,
            },
        )
        .unwrap();

    // Resolve Giant Growth (top of stack)
    pass_both(&mut state);
    assert_eq!(state.objects[bear].effective.power, Some(5));
    assert_eq!(state.objects[bear].effective.toughness, Some(5));
    // Resolve Lightning Bolt (deals 3 damage to 5/5 -> survives!)
    pass_both(&mut state);
    assert_eq!(state.objects[bear].zone, Zone::Battlefield);
    assert_eq!(state.objects[bear].damage_marked, 3);

    // Scenario 2: Counterspell counters Lightning Bolt
    let bolt2 = state.add_card_to_zone(p1, bolt_def, Zone::Hand).unwrap();
    let cs = state.add_card_to_zone(p2, counter_def, Zone::Hand).unwrap();
    state.players[p1].mana_pool.add(ManaColor::Red, 1);
    state.players[p2].mana_pool.add(ManaColor::Blue, 2);

    state
        .apply_action(
            p1,
            GameAction::CastSpell {
                object_id: bolt2,
                targets: vec![TargetId::Player(p2)],
                x_value: 0,
                mode: None,
            },
        )
        .unwrap();
    state.apply_action(p1, GameAction::PassPriority).unwrap();
    state
        .apply_action(
            p2,
            GameAction::CastSpell {
                object_id: cs,
                targets: vec![TargetId::Object(bolt2)],
                x_value: 0,
                mode: None,
            },
        )
        .unwrap();
    pass_both(&mut state); // Counterspell resolves -> Bolt2 countered!
    assert_eq!(state.objects[bolt2].zone, Zone::Graveyard);
    assert!(state.stack.is_empty());
    assert_eq!(state.players[p2].life, 20);

    // Scenario 3: Fizzling (Rule 608.2b) — Bolt targets Bear, Unsummon bounces Bear -> Bolt fizzles!
    let bolt3 = state.add_card_to_zone(p1, bolt_def, Zone::Hand).unwrap();
    let unsummon = state.add_card_to_zone(p2, unsummon_def, Zone::Hand).unwrap();
    state.players[p1].mana_pool.add(ManaColor::Red, 1);
    state.players[p2].mana_pool.add(ManaColor::Blue, 1);

    state
        .apply_action(
            p1,
            GameAction::CastSpell {
                object_id: bolt3,
                targets: vec![TargetId::Object(bear)],
                x_value: 0,
                mode: None,
            },
        )
        .unwrap();
    state.apply_action(p1, GameAction::PassPriority).unwrap();
    state
        .apply_action(
            p2,
            GameAction::CastSpell {
                object_id: unsummon,
                targets: vec![TargetId::Object(bear)],
                x_value: 0,
                mode: None,
            },
        )
        .unwrap();
    pass_both(&mut state); // Unsummon resolves -> Bear returns to hand
    assert_eq!(state.objects[bear].zone, Zone::Hand);

    // Resolve Bolt3 -> sole target is illegal -> must fizzle!
    state.apply_action(p1, GameAction::PassPriority).unwrap();
    let events = state.apply_action(p2, GameAction::PassPriority).unwrap();
    assert!(events
        .iter()
        .any(|e| matches!(e, GameEvent::SpellFizzled { object_id } if *object_id == bolt3)));
    assert_eq!(state.objects[bolt3].zone, Zone::Graveyard);
}

#[test]
fn combat_keywords_first_strike_trample_deathtouch_lifelink_flying_menace() {
    let (mut state, p1, p2) = setup_two_player_game(101, true);

    // Register custom keyword creatures
    let fs_def = state.register_card_def(CardDef::creature(
        "White Knight",
        "{W}{W}",
        2,
        2,
        vec![SubType::new("Knight")],
        vec![Keyword::FirstStrike, Keyword::Vigilance, Keyword::Haste],
    ));
    let bear_def = state.card_def_by_name("Grizzly Bears").unwrap();
    let dt_trample_def = state.register_card_def(CardDef::creature(
        "Venomous Wurm",
        "{3}{G}",
        5,
        5,
        vec![SubType::new("Wurm")],
        vec![
            Keyword::Deathtouch,
            Keyword::Trample,
            Keyword::Lifelink,
            Keyword::Haste,
        ],
    ));
    let flyer_def = state.register_card_def(CardDef::creature(
        "Wind Drake",
        "{2}{U}",
        2,
        2,
        vec![SubType::new("Drake")],
        vec![Keyword::Flying, Keyword::Haste],
    ));
    let menace_def = state.register_card_def(CardDef::creature(
        "Goblin Menace",
        "{1}{R}",
        2,
        2,
        vec![SubType::new("Goblin")],
        vec![Keyword::Menace, Keyword::Haste],
    ));

    let knight = state
        .add_card_to_zone(p1, fs_def, Zone::Battlefield)
        .unwrap();
    let wurm = state
        .add_card_to_zone(p1, dt_trample_def, Zone::Battlefield)
        .unwrap();
    let drake = state
        .add_card_to_zone(p1, flyer_def, Zone::Battlefield)
        .unwrap();
    let goblin = state
        .add_card_to_zone(p1, menace_def, Zone::Battlefield)
        .unwrap();

    let bob_bear1 = state
        .add_card_to_zone(p2, bear_def, Zone::Battlefield)
        .unwrap();
    let bob_bear2 = state
        .add_card_to_zone(p2, bear_def, Zone::Battlefield)
        .unwrap();
    let big_def = state.register_card_def(CardDef::creature(
        "Wall of Flesh",
        "{3}",
        1,
        6,
        vec![],
        vec![],
    ));
    let bob_big = state
        .add_card_to_zone(p2, big_def, Zone::Battlefield)
        .unwrap();

    advance_to_step(&mut state, Step::DeclareAttackers);
    state
        .apply_action(
            p1,
            GameAction::DeclareAttackers {
                attackers: vec![
                    (knight, TargetId::Player(p2)),
                    (wurm, TargetId::Player(p2)),
                    (drake, TargetId::Player(p2)),
                    (goblin, TargetId::Player(p2)),
                ],
            },
        )
        .unwrap();
    // Knight has Vigilance -> stays untapped! Wurm taps!
    assert!(!state.objects[knight].tapped);
    assert!(state.objects[wurm].tapped);

    pass_both(&mut state);
    assert_eq!(state.step, Step::DeclareBlockers);

    // Illegal block 1: ground bear cannot block Flying Drake
    assert!(state
        .apply_action(
            p2,
            GameAction::DeclareBlockers {
                blockers: vec![(bob_bear1, drake)],
            },
        )
        .is_err());

    // Illegal block 2: single blocker cannot block Menace Goblin
    assert!(state
        .apply_action(
            p2,
            GameAction::DeclareBlockers {
                blockers: vec![(bob_bear1, goblin)],
            },
        )
        .is_err());

    // Legal blocks: bear1 blocks Knight (First Strike), bob_big (1/6) blocks Wurm (5/5 Deathtouch + Trample + Lifelink)
    state
        .apply_action(
            p2,
            GameAction::DeclareBlockers {
                blockers: vec![(bob_bear1, knight), (bob_big, wurm)],
            },
        )
        .unwrap();
    let _ = bob_bear2;

    // Pass priority to enter FirstStrikeCombatDamage -> Knight kills bear1 BEFORE bear1 strikes back!
    pass_both(&mut state);
    assert_eq!(state.step, Step::FirstStrikeCombatDamage);
    assert_eq!(state.objects[bob_bear1].zone, Zone::Graveyard);
    assert_eq!(state.objects[knight].zone, Zone::Battlefield);
    assert_eq!(state.objects[knight].damage_marked, 0);

    // Pass priority to enter regular CombatDamage:
    // - Wurm (5/5 Deathtouch + Trample + Lifelink) assigns 1 lethal to 1/6 bob_big and 4 trample to Bob!
    // - Drake (2) + Goblin (2) are unblocked -> 4 more damage to Bob (total 8 damage to Bob -> life 12).
    // - Alice gains 5 life from Wurm's Lifelink -> life 25!
    // - bob_big dies to Deathtouch!
    pass_both(&mut state);
    assert_eq!(state.step, Step::CombatDamage);
    assert_eq!(state.objects[bob_big].zone, Zone::Graveyard);
    assert_eq!(state.players[p2].life, 12);
    assert_eq!(state.players[p1].life, 25);
}

#[test]
fn layers_seven_layer_pipeline_timestamps_and_dependencies() {
    let (mut state, p1, _p2) = setup_two_player_game(12, true);
    let bear_def = state.card_def_by_name("Grizzly Bears").unwrap();
    let bear = state
        .add_card_to_zone(p1, bear_def, Zone::Battlefield)
        .unwrap();

    // Put a +1/+1 counter on Bear (Layer 7d)
    state.objects[bear].add_counters(CounterType::PlusOnePlusOne, 1);

    // Add Layer 7c (+3/+0) BEFORE Layer 7b (SetBasePt 1/1) by timestamp -> Layer 7b MUST still run before 7c!
    let ts1 = state.next_timestamp();
    state.add_continuous_effect(ContinuousEffect {
        source_id: None,
        controller_id: p1,
        timestamp: ts1,
        duration: Duration::UntilEndOfTurn,
        target: ContinuousTarget::Single(bear),
        kind: ContinuousEffectKind::ModifyPt {
            power: 3,
            toughness: 0,
        },
        created_turn: 1,
        dependency_group: None,
        depends_on: None,
    });
    let ts2 = state.next_timestamp();
    state.add_continuous_effect(ContinuousEffect {
        source_id: None,
        controller_id: p1,
        timestamp: ts2,
        duration: Duration::UntilEndOfTurn,
        target: ContinuousTarget::Single(bear),
        kind: ContinuousEffectKind::SetBasePt {
            power: 1,
            toughness: 1,
        },
        created_turn: 1,
        dependency_group: None,
        depends_on: None,
    });
    // Layer 7e: Switch P/T
    let ts3 = state.next_timestamp();
    state.add_continuous_effect(ContinuousEffect {
        source_id: None,
        controller_id: p1,
        timestamp: ts3,
        duration: Duration::UntilEndOfTurn,
        target: ContinuousTarget::Single(bear),
        kind: ContinuousEffectKind::SwitchPt,
        created_turn: 1,
        dependency_group: None,
        depends_on: None,
    });

    // Expected: 1/1 (7b) -> 4/1 (7c) -> 5/2 (7d counter) -> 2/5 (7e switch)!
    assert_eq!(state.objects[bear].effective.power, Some(2));
    assert_eq!(state.objects[bear].effective.toughness, Some(5));

    // Dependency ordering within Layer 4:
    // Effect A (earlier timestamp, depends_on = "blood_moon") sets subtypes to [Forest]
    // Effect B (later timestamp, dependency_group = "blood_moon") sets subtypes to [Mountain]
    // Because A depends on B, B runs first ([Mountain]), then A runs second ([Forest]) despite A having earlier timestamp!
    let land_def = state.card_def_by_name("Plains").unwrap();
    let land = state
        .add_card_to_zone(p1, land_def, Zone::Battlefield)
        .unwrap();

    let ts_a = state.next_timestamp();
    state.add_continuous_effect(ContinuousEffect {
        source_id: None,
        controller_id: p1,
        timestamp: ts_a,
        duration: Duration::EndOfGame,
        target: ContinuousTarget::Single(land),
        kind: ContinuousEffectKind::SetSubTypes(vec![SubType::forest()]),
        created_turn: 1,
        dependency_group: None,
        depends_on: Some("blood_moon".into()),
    });
    let ts_b = state.next_timestamp();
    state.add_continuous_effect(ContinuousEffect {
        source_id: None,
        controller_id: p1,
        timestamp: ts_b,
        duration: Duration::EndOfGame,
        target: ContinuousTarget::Single(land),
        kind: ContinuousEffectKind::SetSubTypes(vec![SubType::mountain()]),
        created_turn: 1,
        dependency_group: Some("blood_moon".into()),
        depends_on: None,
    });

    assert_eq!(state.objects[land].effective.subtypes, vec![SubType::forest()]);
}

#[test]
fn state_based_actions_toughness_indestructible_legend_rule_poison_and_empty_draw() {
    let (mut state, p1, p2) = setup_two_player_game(55, true);
    advance_to_step(&mut state, Step::PrecombatMain);

    // Indestructible creature survives lethal damage, but DIES to 0 toughness (Rule 704.5f)!
    let ind_def = state.register_card_def(CardDef::creature(
        "Darksteel Myr",
        "{3}",
        0,
        2,
        vec![SubType::new("Myr")],
        vec![Keyword::Indestructible],
    ));
    let myr = state
        .add_card_to_zone(p1, ind_def, Zone::Battlefield)
        .unwrap();
    state.deal_damage(None, TargetId::Object(myr), 5, false);
    state.check_sbas_and_triggers();
    assert_eq!(state.objects[myr].zone, Zone::Battlefield);

    let ts = state.next_timestamp();
    state.add_continuous_effect(ContinuousEffect {
        source_id: None,
        controller_id: p2,
        timestamp: ts,
        duration: Duration::UntilEndOfTurn,
        target: ContinuousTarget::Single(myr),
        kind: ContinuousEffectKind::ModifyPt {
            power: -2,
            toughness: -2,
        },
        created_turn: 1,
        dependency_group: None,
        depends_on: None,
    });
    state.check_sbas_and_triggers();
    assert_eq!(state.objects[myr].zone, Zone::Graveyard);

    // +1/+1 and -1/-1 counter annihilation (Rule 704.5q)
    let bear_def = state.card_def_by_name("Grizzly Bears").unwrap();
    let bear = state
        .add_card_to_zone(p1, bear_def, Zone::Battlefield)
        .unwrap();
    state.objects[bear].add_counters(CounterType::PlusOnePlusOne, 3);
    state.objects[bear].add_counters(CounterType::MinusOneMinusOne, 2);
    state.check_sbas_and_triggers();
    assert_eq!(state.objects[bear].counter_count(&CounterType::PlusOnePlusOne), 1);
    assert_eq!(state.objects[bear].counter_count(&CounterType::MinusOneMinusOne), 0);

    // Legend Rule (Rule 704.5j): two legendary creatures with same name -> non-blocking choice!
    let mut legend_def = CardDef::creature("Isamaru", "{W}", 2, 2, vec![SubType::new("Dog")], vec![]);
    legend_def.supertypes = SuperType::LEGENDARY;
    let legend_id = state.register_card_def(legend_def);
    let l1 = state
        .add_card_to_zone(p1, legend_id, Zone::Battlefield)
        .unwrap();
    let l2 = state
        .add_card_to_zone(p1, legend_id, Zone::Battlefield)
        .unwrap();

    state.pending_choice = None;
    state.check_sbas_and_triggers();
    let choice = state.pending_choice.clone().expect("legend rule choice");
    assert_eq!(choice.player_id, p1);
    assert!(matches!(
        choice.kind,
        ChoiceKind::ChooseObjects {
            reason: ObjectChoiceReason::LegendRuleKeep { .. },
            ..
        }
    ));
    state
        .apply_action(
            p1,
            GameAction::SubmitChoice {
                choice_id: choice.id,
                response: ChoiceResponse::Objects(vec![l1]),
            },
        )
        .unwrap();
    assert_eq!(state.objects[l1].zone, Zone::Battlefield);
    assert_eq!(state.objects[l2].zone, Zone::Graveyard);

    // Empty library draw loss (Rule 704.5b)
    let mut empty_draw_state = state.clone();
    empty_draw_state.players[p2].library.clear();
    empty_draw_state.draw_cards(p2, 1);
    empty_draw_state.check_sbas_and_triggers();
    assert!(empty_draw_state.players[p2].has_lost);
    assert!(empty_draw_state.game_over);
    assert_eq!(empty_draw_state.winner, Some(p1));

    // 0 life loss (Rule 704.5a)
    let mut zero_life_state = state.clone();
    zero_life_state.players[p2].life = 0;
    zero_life_state.check_sbas_and_triggers();
    assert!(zero_life_state.players[p2].has_lost);
    assert_eq!(zero_life_state.winner, Some(p1));

    // 10 poison loss (Rule 704.5c)
    let mut poison_state = state.clone();
    poison_state.players[p2].poison = 10;
    poison_state.check_sbas_and_triggers();
    assert!(poison_state.players[p2].has_lost);
    assert_eq!(poison_state.winner, Some(p1));
}

#[test]
fn triggers_replacement_effects_and_watchers() {
    let (mut state, p1, p2) = setup_two_player_game(88, true);
    advance_to_step(&mut state, Step::PrecombatMain);

    // ETB trigger: Elvish Visionary draws a card on ETB
    let mut visionary = CardDef::creature("Elvish Visionary", "{1}{G}", 1, 1, vec![SubType::new("Elf")], vec![]);
    visionary.triggered_abilities.push(TriggeredAbilityDef {
        condition: TriggerCondition::EntersBattlefield {
            filter: ObjectFilter::any(),
            self_only: true,
        },
        targets: vec![],
        effects: vec![EffectSpec::DrawCards {
            count: ValueSpec::Fixed(1),
            player: PlayerTarget::Controller,
        }],
        description: "When Elvish Visionary enters the battlefield, draw a card.".into(),
        optional: false,
    });
    // Dies trigger: deals 2 damage to each opponent when it dies
    visionary.triggered_abilities.push(TriggeredAbilityDef {
        condition: TriggerCondition::Dies {
            filter: ObjectFilter::any(),
            self_only: true,
        },
        targets: vec![],
        effects: vec![EffectSpec::DealDamage {
            amount: ValueSpec::Fixed(2),
            target: EffectTarget::EachOpponent,
        }],
        description: "When this dies, deal 2 damage to each opponent.".into(),
        optional: false,
    });
    let vis_def = state.register_card_def(visionary);
    let vis = state.add_card_to_zone(p1, vis_def, Zone::Hand).unwrap();

    // Register a Furnace of Rath damage doubler replacement effect
    state.add_replacement_effect(
        None,
        p1,
        Duration::EndOfGame,
        ReplacementEffectKind::MultiplyDamage {
            factor: 2,
            target_filter: None,
        },
    );

    let hand_before = state.players[p1].hand.len();
    state.players[p1].mana_pool.add(ManaColor::Green, 2);
    state
        .apply_action(
            p1,
            GameAction::CastSpell {
                object_id: vis,
                targets: vec![],
                x_value: 0,
                mode: None,
            },
        )
        .unwrap();

    // Resolve Visionary onto battlefield -> ETB trigger goes on stack!
    pass_both(&mut state);
    assert_eq!(state.objects[vis].zone, Zone::Battlefield);
    assert_eq!(state.stack.len(), 1);
    // Resolve ETB draw trigger -> Alice draws 1 card!
    pass_both(&mut state);
    assert_eq!(state.players[p1].hand.len(), hand_before); // -1 cast, +1 drawn

    // Destroy Visionary -> Dies trigger goes on stack -> deals 2 * 2 (Furnace!) = 4 damage to Bob!
    state.destroy_permanent(vis, true);
    state.check_sbas_and_triggers();
    assert_eq!(state.stack.len(), 1);
    pass_both(&mut state);
    assert_eq!(state.players[p2].life, 16);

    // Check watchers recorded spells cast, creatures died, damage dealt!
    let spells_cast = state
        .watchers
        .values()
        .find_map(|w| match &w.kind {
            WatcherKind::SpellsCast { total, .. } => Some(*total),
            _ => None,
        })
        .unwrap();
    let creatures_died = state
        .watchers
        .values()
        .find_map(|w| match &w.kind {
            WatcherKind::CreaturesDied { objects } => Some(objects.len()),
            _ => None,
        })
        .unwrap();
    let dmg_to_bob = state
        .watchers
        .values()
        .find_map(|w| match &w.kind {
            WatcherKind::DamageDealt { to_players, .. } => to_players.get(&p2).copied(),
            _ => None,
        })
        .unwrap();
    assert_eq!(spells_cast, 1);
    assert_eq!(creatures_died, 1);
    assert_eq!(dmg_to_bob, 4);

    // ExileInsteadOfGraveyard replacement effect
    state.add_replacement_effect(
        None,
        p2,
        Duration::EndOfGame,
        ReplacementEffectKind::ExileInsteadOfGraveyard {
            filter: ObjectFilter::creature(),
        },
    );
    let bear_def = state.card_def_by_name("Grizzly Bears").unwrap();
    let bear = state
        .add_card_to_zone(p1, bear_def, Zone::Battlefield)
        .unwrap();
    state.destroy_permanent(bear, true);
    assert_eq!(state.objects[bear].zone, Zone::Exile);
}

#[test]
fn mulligan_and_clone_isolation_and_deterministic_replay() {
    // 1. London Mulligan test
    let (mut state, p1, p2) = setup_two_player_game(999, false);
    let c1 = state.pending_choice.clone().expect("p1 mulligan");
    assert_eq!(c1.player_id, p1);
    // P1 mulligans once
    state
        .apply_action(
            p1,
            GameAction::SubmitChoice {
                choice_id: c1.id,
                response: ChoiceResponse::Mulligan {
                    keep: false,
                    bottom_cards: vec![],
                },
            },
        )
        .unwrap();
    let c2 = state.pending_choice.clone().expect("p1 second mulligan");
    assert!(matches!(
        c2.kind,
        ChoiceKind::Mulligan {
            mulligan_count: 1,
            cards_to_bottom: 1
        }
    ));
    let bottom = state.players[p1].hand[0];
    state
        .apply_action(
            p1,
            GameAction::SubmitChoice {
                choice_id: c2.id,
                response: ChoiceResponse::Mulligan {
                    keep: true,
                    bottom_cards: vec![bottom],
                },
            },
        )
        .unwrap();
    assert_eq!(state.players[p1].hand.len(), 1);
    // P2 keeps without mulligan
    let c3 = state.pending_choice.clone().expect("p2 mulligan");
    state
        .apply_action(
            p2,
            GameAction::SubmitChoice {
                choice_id: c3.id,
                response: ChoiceResponse::Mulligan {
                    keep: true,
                    bottom_cards: vec![],
                },
            },
        )
        .unwrap();
    assert_eq!(state.turn_number, 1);

    // 2. GameState::clone() complete isolation + deterministic replay
    let initial_snapshot = state.clone();
    advance_to_step(&mut state, Step::PrecombatMain);
    let bolt_def = state.card_def_by_name("Lightning Bolt").unwrap();
    let bolt = state.add_card_to_zone(p1, bolt_def, Zone::Hand).unwrap();
    state.players[p1].mana_pool.add(ManaColor::Red, 1);

    let mut branch_a = state.clone();
    let mut branch_b = state.clone();

    // Branch A casts Bolt at Bob and resolves it -> Bob at 17 life
    branch_a
        .apply_action(
            p1,
            GameAction::CastSpell {
                object_id: bolt,
                targets: vec![TargetId::Player(p2)],
                x_value: 0,
                mode: None,
            },
        )
        .unwrap();
    pass_both(&mut branch_a);

    // Branch B concedes as Alice -> Bob wins, life stays 20!
    branch_b.apply_action(p1, GameAction::Concede).unwrap();

    // Original `state` must be 100% untouched!
    assert_eq!(state.players[p2].life, 20);
    assert!(!state.game_over);
    assert_eq!(state.objects[bolt].zone, Zone::Hand);

    // Branches diverged cleanly with zero shared mutable state!
    assert_eq!(branch_a.players[p2].life, 17);
    assert!(!branch_a.game_over);
    assert!(branch_b.game_over);
    assert_eq!(branch_b.winner, Some(p2));

    // Deterministic replay from `initial_snapshot` with identical seed & actions
    let mut replay_base = initial_snapshot.clone();
    let extra_actions_start = replay_base.action_log.len();
    advance_to_step(&mut replay_base, Step::PrecombatMain);
    let recorded = replay_base.action_log[extra_actions_start..].to_vec();
    let replayed = GameState::replay_actions(&initial_snapshot, &recorded).unwrap();
    assert_eq!(replayed.turn_number, replay_base.turn_number);
    assert_eq!(replayed.step, replay_base.step);
    assert_eq!(replayed.to_json().unwrap(), replay_base.to_json().unwrap());
}

#[test]
fn hexproof_shroud_and_filters_and_id_roundtrip() {
    let (mut state, p1, p2) = setup_two_player_game(33, true);
    assert_eq!(parse_player_id(&player_id_to_string(p1)), Some(p1));

    let hex_def = state.register_card_def(CardDef::creature(
        "Gladecover Scout",
        "{G}",
        1,
        1,
        vec![SubType::new("Elf")],
        vec![Keyword::Hexproof],
    ));
    let scout = state
        .add_card_to_zone(p2, hex_def, Zone::Battlefield)
        .unwrap();
    assert_eq!(parse_object_id(&object_id_to_string(scout)), Some(scout));
    assert_eq!(
        TargetId::parse_str(&TargetId::Object(scout).to_string()),
        Some(TargetId::Object(scout))
    );

    let spec = TargetSpec::creature();
    // Alice cannot target Bob's Hexproof creature, but Bob CAN target his own Hexproof creature!
    assert!(!matches_target(&state, TargetId::Object(scout), p1, None, &spec));
    assert!(matches_target(&state, TargetId::Object(scout), p2, None, &spec));

    // Filter test: Elf creature opponent controls with power <= 1
    let filter = ObjectFilter::creature()
        .with_controller(ControllerFilter::Opponent)
        .with_subtype("Elf")
        .with_power(Comparison::AtMost(1));
    assert!(matches_object(&state, scout, p1, None, &filter));
    assert!(!matches_object(&state, scout, p2, None, &filter));
}

#[test]
fn cleanup_discard_and_activated_ability_and_double_strike() {
    let (mut state, p1, p2) = setup_two_player_game(77, true);

    // 1. Activated ability: Prodigal Pyromancer ({T}: Deal 1 damage to any target)
    let mut pyro = CardDef::creature(
        "Prodigal Pyromancer",
        "{2}{R}",
        1,
        1,
        vec![SubType::new("Wizard")],
        vec![Keyword::Haste],
    );
    pyro.activated_abilities.push(ActivatedAbilityDef {
        cost: Cost::Tap,
        timing: Timing::Instant,
        targets: vec![TargetSpec::any_target()],
        effects: vec![EffectSpec::DealDamage {
            amount: ValueSpec::Fixed(1),
            target: EffectTarget::FirstTarget,
        }],
        description: "{T}: Deal 1 damage to any target.".into(),
        is_mana_ability: false,
    });
    let pyro_def = state.register_card_def(pyro);
    let pyro_id = state
        .add_card_to_zone(p1, pyro_def, Zone::Battlefield)
        .unwrap();

    // Double Strike attacker (2/2 -> deals 2 in First Strike + 2 in Regular = 4 damage)
    let ds_def = state.register_card_def(CardDef::creature(
        "Fencing Ace",
        "{1}{W}",
        2,
        2,
        vec![SubType::new("Human")],
        vec![Keyword::DoubleStrike, Keyword::Haste],
    ));
    let ace = state
        .add_card_to_zone(p1, ds_def, Zone::Battlefield)
        .unwrap();

    advance_to_step(&mut state, Step::PrecombatMain);
    state
        .apply_action(
            p1,
            GameAction::ActivateAbility {
                object_id: pyro_id,
                ability_index: 0,
                targets: vec![TargetId::Player(p2)],
            },
        )
        .unwrap();
    pass_both(&mut state);
    assert_eq!(state.players[p2].life, 19);
    assert!(state.objects[pyro_id].tapped);

    advance_to_step(&mut state, Step::DeclareAttackers);
    state
        .apply_action(
            p1,
            GameAction::DeclareAttackers {
                attackers: vec![(ace, TargetId::Player(p2))],
            },
        )
        .unwrap();
    // Pass through DeclareAttackers -> DeclareBlockers (priority) -> FirstStrike -> CombatDamage
    pass_both(&mut state);
    assert_eq!(state.step, Step::DeclareBlockers);
    pass_both(&mut state);
    assert_eq!(state.step, Step::FirstStrikeCombatDamage);
    assert_eq!(state.players[p2].life, 17);
    pass_both(&mut state);
    assert_eq!(state.step, Step::CombatDamage);
    assert_eq!(state.players[p2].life, 15);

    // 2. Cleanup discard when hand exceeds max_hand_size (7)
    let mtn_def = state.card_def_by_name("Mountain").unwrap();
    while state.players[p1].hand.len() < 9 {
        state.add_card_to_zone(p1, mtn_def, Zone::Hand).unwrap();
    }
    advance_to_step(&mut state, Step::EndStep);
    pass_both(&mut state);
    assert_eq!(state.step, Step::Cleanup);
    let choice = state.pending_choice.clone().expect("cleanup discard choice");
    assert_eq!(choice.player_id, p1);
    let discard_two = state.players[p1].hand[..2].to_vec();
    state
        .apply_action(
            p1,
            GameAction::SubmitChoice {
                choice_id: choice.id,
                response: ChoiceResponse::Objects(discard_two),
            },
        )
        .unwrap();
    assert_eq!(state.players[p1].hand.len(), 7);
    assert_eq!(state.turn_number, 2);
}
