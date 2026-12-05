import {
  DEMO_CARDS,
  DEMO_PRESET_DECKS,
  findDemoCard,
} from '../data/demoCatalog';
import type {
  AiDifficulty,
  CardView,
  ClientMessage,
  CombatPairView,
  DeckList,
  GameLogEntry,
  GameView,
  LegalActionHint,
  LobbyState,
  ManaColor,
  ManaPoolView,
  PendingChoiceView,
  PermanentView,
  PlayerAction,
  PlayerView,
  ServerMessage,
  StackObjectView,
  TableView,
} from '../protocol/types';

type Listener = (msg: ServerMessage) => void;

const STEPS: { phase: string; step: string }[] = [
  { phase: 'beginning', step: 'untap' },
  { phase: 'beginning', step: 'upkeep' },
  { phase: 'beginning', step: 'draw' },
  { phase: 'precombat_main', step: 'main1' },
  { phase: 'combat', step: 'begin_combat' },
  { phase: 'combat', step: 'declare_attackers' },
  { phase: 'combat', step: 'declare_blockers' },
  { phase: 'combat', step: 'combat_damage' },
  { phase: 'combat', step: 'end_combat' },
  { phase: 'postcombat_main', step: 'main2' },
  { phase: 'ending', step: 'end_step' },
  { phase: 'ending', step: 'cleanup' },
];

interface InternalPlayer {
  player_id: string;
  name: string;
  is_ai: boolean;
  life: number;
  poison: number;
  has_lost: boolean;
  library: CardView[];
  hand: CardView[];
  battlefield: PermanentView[];
  graveyard: CardView[];
  exile: CardView[];
  command: CardView[];
  mana_pool: ManaPoolView;
  lands_played_this_turn: number;
  max_lands_per_turn: number;
}

interface InternalGame {
  game_id: string;
  table_id: string;
  turn_number: number;
  step_index: number;
  active_index: number;
  priority_index: number;
  players: InternalPlayer[];
  stack: StackObjectView[];
  combat: CombatPairView[];
  log: GameLogEntry[];
  next_seq: number;
  next_choice: number;
  game_over: boolean;
  winner_id: string | null;
  mulligan_pending: boolean;
  mulligan_count: number;
}

function emptyPool(): ManaPoolView {
  return { w: 0, u: 0, b: 0, r: 0, g: 0, c: 0 };
}

function totalMana(pool: ManaPoolView): number {
  return pool.w + pool.u + pool.b + pool.r + pool.g + pool.c;
}

function parseManaCost(cost: string): {
  generic: number;
  w: number;
  u: number;
  b: number;
  r: number;
  g: number;
  c: number;
} {
  const res = { generic: 0, w: 0, u: 0, b: 0, r: 0, g: 0, c: 0 };
  const matches = cost.match(/\{([^}]+)\}/g) ?? [];
  for (const raw of matches) {
    const sym = raw.slice(1, -1).toUpperCase();
    if (sym === 'W') res.w++;
    else if (sym === 'U') res.u++;
    else if (sym === 'B') res.b++;
    else if (sym === 'R') res.r++;
    else if (sym === 'G') res.g++;
    else if (sym === 'C') res.c++;
    else if (/^\d+$/.test(sym)) res.generic += Number(sym);
  }
  return res;
}

function canPayCost(pool: ManaPoolView, costStr: string): boolean {
  const cost = parseManaCost(costStr);
  if (
    pool.w < cost.w ||
    pool.u < cost.u ||
    pool.b < cost.b ||
    pool.r < cost.r ||
    pool.g < cost.g ||
    pool.c < cost.c
  ) {
    return false;
  }
  const rem =
    pool.w -
    cost.w +
    (pool.u - cost.u) +
    (pool.b - cost.b) +
    (pool.r - cost.r) +
    (pool.g - cost.g) +
    (pool.c - cost.c);
  return rem >= cost.generic;
}

function spendMana(pool: ManaPoolView, costStr: string): boolean {
  if (!canPayCost(pool, costStr)) return false;
  const cost = parseManaCost(costStr);
  pool.w -= cost.w;
  pool.u -= cost.u;
  pool.b -= cost.b;
  pool.r -= cost.r;
  pool.g -= cost.g;
  pool.c -= cost.c;
  let generic = cost.generic;
  const order: (keyof ManaPoolView)[] = ['c', 'w', 'u', 'b', 'r', 'g'];
  for (const k of order) {
    const take = Math.min(pool[k], generic);
    pool[k] -= take;
    generic -= take;
  }
  return true;
}

function cardNeedsTarget(card: CardView): boolean {
  const txt = card.rules_text.toLowerCase();
  return (
    txt.includes('target creature') ||
    txt.includes('any target') ||
    txt.includes('target spell') ||
    txt.includes('target player')
  );
}

function landColorFor(card: { name: string; subtypes: string[]; rules_text: string }): ManaColor {
  if (card.subtypes.includes('Plains') || card.name === 'Plains') return 'W';
  if (card.subtypes.includes('Island') || card.name === 'Island') return 'U';
  if (card.subtypes.includes('Swamp') || card.name === 'Swamp') return 'B';
  if (card.subtypes.includes('Mountain') || card.name === 'Mountain') return 'R';
  if (card.subtypes.includes('Forest') || card.name === 'Forest') return 'G';
  if (card.rules_text.includes('{G}')) return 'G';
  if (card.rules_text.includes('{R}')) return 'R';
  if (card.rules_text.includes('{W}')) return 'W';
  if (card.rules_text.includes('{U}')) return 'U';
  if (card.rules_text.includes('{B}')) return 'B';
  return 'C';
}

export class DemoEngine {
  private listeners = new Set<Listener>();
  private username = 'Planeswalker';
  private objectSeq = 100;
  private tableSeq = 3;
  private gameSeq = 1;
  private tables: TableView[] = [];
  private activeGame: InternalGame | null = null;
  private finishedGames = new Map<string, GameLogEntry[]>();

  constructor() {
    const now = Math.floor(Date.now() / 1000);
    this.tables = [
      {
        table_id: 'table-1',
        name: 'Modern FNM — Playtest vs RustBot',
        host: 'Planeswalker',
        format: 'modern',
        status: 'ready',
        max_players: 2,
        seats: [
          {
            seat_index: 0,
            player_name: 'Planeswalker',
            is_ai: false,
            deck_ready: true,
          },
          {
            seat_index: 1,
            player_name: 'RustBot (Medium)',
            is_ai: true,
            ai_difficulty: 'medium',
            deck_ready: true,
          },
        ],
        created_at: now - 180,
      },
      {
        table_id: 'table-2',
        name: 'Standard Open Table — Casual',
        host: 'Kiora',
        format: 'standard',
        status: 'waiting',
        max_players: 2,
        seats: [
          {
            seat_index: 0,
            player_name: 'Kiora',
            is_ai: false,
            deck_ready: true,
          },
          {
            seat_index: 1,
            player_name: null,
            is_ai: false,
            deck_ready: false,
          },
        ],
        created_at: now - 420,
      },
      {
        table_id: 'table-3',
        name: 'Commander 4-Pod (Bracket 3)',
        host: 'Urza',
        format: 'commander',
        status: 'waiting',
        max_players: 4,
        seats: [
          { seat_index: 0, player_name: 'Urza', is_ai: false, deck_ready: true },
          { seat_index: 1, player_name: 'Teferi', is_ai: false, deck_ready: true },
          { seat_index: 2, player_name: null, is_ai: false, deck_ready: false },
          { seat_index: 3, player_name: null, is_ai: false, deck_ready: false },
        ],
        created_at: now - 690,
      },
    ];
  }

  subscribe(listener: Listener): () => void {
    this.listeners.add(listener);
    return () => this.listeners.delete(listener);
  }

  private emit(msg: ServerMessage) {
    for (const listener of this.listeners) {
      listener(msg);
    }
  }

  getLobbyState(): LobbyState {
    return {
      online_users: Array.from(
        new Set([this.username, 'Kiora', 'Urza', 'Teferi', 'RustBot'])
      ),
      tables: this.tables.map((t) => ({ ...t, seats: t.seats.map((s) => ({ ...s })) })),
    };
  }

  getReplay(gameId: string): GameLogEntry[] {
    if (this.activeGame && this.activeGame.game_id === gameId) {
      return [...this.activeGame.log];
    }
    return this.finishedGames.get(gameId) ?? [];
  }

  send(msg: ClientMessage) {
    switch (msg.type) {
      case 'authenticate': {
        this.username = msg.username.trim() || 'Planeswalker';
        if (this.tables[0]?.seats[0]) {
          this.tables[0].host = this.username;
          this.tables[0].seats[0].player_name = this.username;
        }
        this.emit({
          type: 'authenticated',
          session_id: `demo-session-${Date.now()}`,
          username: this.username,
        });
        this.emit({ type: 'lobby_state', lobby: this.getLobbyState() });
        break;
      }
      case 'get_lobby': {
        this.emit({ type: 'lobby_state', lobby: this.getLobbyState() });
        break;
      }
      case 'create_table': {
        this.tableSeq += 1;
        const id = `table-${this.tableSeq}`;
        const aiDiff: AiDifficulty = msg.ai_difficulty ?? 'medium';
        const seats = Array.from({ length: msg.max_players }, (_, idx) => {
          if (idx === 0) {
            return {
              seat_index: 0,
              player_name: this.username,
              is_ai: false,
              deck_ready: true,
            };
          }
          if (msg.vs_ai && idx === 1) {
            return {
              seat_index: 1,
              player_name: `RustBot (${aiDiff[0].toUpperCase()}${aiDiff.slice(1)})`,
              is_ai: true,
              ai_difficulty: aiDiff,
              deck_ready: true,
            };
          }
          return {
            seat_index: idx,
            player_name: null,
            is_ai: false,
            deck_ready: false,
          };
        });
        const table: TableView = {
          table_id: id,
          name: msg.name.trim() || `${msg.format.toUpperCase()} Match #${this.tableSeq}`,
          host: this.username,
          format: msg.format,
          status: msg.vs_ai ? 'ready' : 'waiting',
          max_players: msg.max_players,
          seats,
          created_at: Math.floor(Date.now() / 1000),
        };
        this.tables = [table, ...this.tables];
        this.emit({ type: 'table_updated', table });
        this.emit({ type: 'lobby_state', lobby: this.getLobbyState() });
        if (msg.vs_ai) {
          this.startDemoGame(table, msg.deck);
        }
        break;
      }
      case 'join_table': {
        const table = this.tables.find((t) => t.table_id === msg.table_id);
        if (!table) {
          this.emit({ type: 'error', code: 'not_found', message: 'Table not found.' });
          return;
        }
        const alreadySeated = table.seats.some((s) => s.player_name === this.username);
        if (!alreadySeated) {
          const open = table.seats.find((s) => !s.player_name);
          if (!open) {
            this.emit({ type: 'error', code: 'table_full', message: 'Table is full.' });
            return;
          }
          open.player_name = this.username;
          open.deck_ready = true;
        }
        if (table.seats.every((s) => Boolean(s.player_name))) {
          table.status = 'ready';
        }
        this.emit({ type: 'table_updated', table });
        this.emit({ type: 'lobby_state', lobby: this.getLobbyState() });
        break;
      }
      case 'leave_table': {
        const table = this.tables.find((t) => t.table_id === msg.table_id);
        if (table) {
          for (const seat of table.seats) {
            if (seat.player_name === this.username) {
              seat.player_name = null;
              seat.deck_ready = false;
            }
          }
          if (table.status === 'ready') table.status = 'waiting';
          this.emit({ type: 'table_updated', table });
          this.emit({ type: 'lobby_state', lobby: this.getLobbyState() });
        }
        break;
      }
      case 'submit_deck': {
        const table = this.tables.find((t) => t.table_id === msg.table_id);
        if (table) {
          const seat = table.seats.find((s) => s.player_name === this.username);
          if (seat) seat.deck_ready = true;
          this.emit({ type: 'table_updated', table });
        }
        break;
      }
      case 'start_table': {
        const table = this.tables.find((t) => t.table_id === msg.table_id);
        if (!table) {
          this.emit({ type: 'error', code: 'not_found', message: 'Table not found.' });
          return;
        }
        this.startDemoGame(table);
        break;
      }
      case 'spectate_game': {
        if (this.activeGame && this.activeGame.game_id === msg.game_id) {
          this.emit({
            type: 'game_state',
            game_id: this.activeGame.game_id,
            view: this.buildGameView(this.activeGame, this.activeGame.players[0].player_id),
          });
        } else {
          this.emit({
            type: 'error',
            code: 'no_game',
            message: 'Start a table first to launch an interactive demo match.',
          });
        }
        break;
      }
      case 'stop_spectating': {
        break;
      }
      case 'game_action': {
        if (!this.activeGame || this.activeGame.game_id !== msg.game_id) {
          this.emit({ type: 'error', code: 'no_game', message: 'No active game with that ID.' });
          return;
        }
        this.handleAction(this.activeGame, msg.action);
        break;
      }
      case 'chat': {
        this.emit({
          type: 'chat_message',
          channel: msg.channel,
          sender: this.username,
          text: msg.text,
          timestamp: Math.floor(Date.now() / 1000),
        });
        break;
      }
      case 'ping': {
        this.emit({ type: 'pong', seq: msg.seq });
        break;
      }
    }
  }

  private buildDeckCards(deck: DeckList, ownerId: string): CardView[] {
    const cards: CardView[] = [];
    for (const entry of deck.mainboard) {
      const cat = findDemoCard(entry.name) ?? DEMO_CARDS[0];
      for (let i = 0; i < entry.quantity; i++) {
        this.objectSeq += 1;
        cards.push({
          object_id: `obj-${this.objectSeq}`,
          name: cat.name,
          mana_cost: cat.mana_cost,
          cmc: cat.cmc,
          colors: [...cat.colors],
          card_types: [...cat.card_types],
          subtypes: [...cat.subtypes],
          supertypes: [...cat.supertypes],
          rules_text: cat.rules_text,
          keywords: [...cat.keywords],
          power: cat.power != null ? Number(cat.power) : null,
          toughness: cat.toughness != null ? Number(cat.toughness) : null,
          loyalty: cat.loyalty != null ? Number(cat.loyalty) : null,
          set_code: cat.set_code,
          owner_id: ownerId,
          controller_id: ownerId,
        });
      }
    }
    // Fisher-Yates shuffle
    for (let i = cards.length - 1; i > 0; i--) {
      const j = Math.floor(Math.random() * (i + 1));
      [cards[i], cards[j]] = [cards[j], cards[i]];
    }
    return cards;
  }

  private startDemoGame(table: TableView, playerDeck?: DeckList) {
    this.gameSeq += 1;
    const gameId = `demo-game-${this.gameSeq}`;
    const startingLife = table.format === 'commander' ? 40 : 20;
    const p1Deck = playerDeck && playerDeck.mainboard.length > 0 ? playerDeck : DEMO_PRESET_DECKS[0];
    const aiDeck = DEMO_PRESET_DECKS[1];

    const p1Lib = this.buildDeckCards(p1Deck, 'player-1');
    const p2Lib = this.buildDeckCards(aiDeck, 'player-2');

    // Guarantee at least 2 lands in opening 7 for smoother demo playability
    const drawBalanced = (lib: CardView[]): CardView[] => {
      const lands = lib.filter((c) => c.card_types.includes('Land'));
      const nonLands = lib.filter((c) => !c.card_types.includes('Land'));
      const hand: CardView[] = [];
      for (let i = 0; i < 3 && lands.length > 0; i++) {
        const idx = lib.indexOf(lands[i]);
        if (idx >= 0) hand.push(...lib.splice(idx, 1));
      }
      for (let i = 0; hand.length < 7 && nonLands.length > 0 && i < nonLands.length; i++) {
        const idx = lib.indexOf(nonLands[i]);
        if (idx >= 0) hand.push(...lib.splice(idx, 1));
      }
      while (hand.length < 7 && lib.length > 0) {
        hand.push(lib.shift()!);
      }
      return hand;
    };

    const p1Hand = drawBalanced(p1Lib);
    const p2Hand = drawBalanced(p2Lib);

    const oppName =
      table.seats.find((s) => s.player_name && s.player_name !== this.username)?.player_name ??
      'RustBot (Medium)';

    const game: InternalGame = {
      game_id: gameId,
      table_id: table.table_id,
      turn_number: 1,
      step_index: 3, // Precombat Main
      active_index: 0,
      priority_index: 0,
      players: [
        {
          player_id: 'player-1',
          name: this.username,
          is_ai: false,
          life: startingLife,
          poison: 0,
          has_lost: false,
          library: p1Lib,
          hand: p1Hand,
          battlefield: [],
          graveyard: [],
          exile: [],
          command: [],
          mana_pool: emptyPool(),
          lands_played_this_turn: 0,
          max_lands_per_turn: 1,
        },
        {
          player_id: 'player-2',
          name: oppName,
          is_ai: true,
          life: startingLife,
          poison: 0,
          has_lost: false,
          library: p2Lib,
          hand: p2Hand,
          battlefield: [],
          graveyard: [],
          exile: [],
          command: [],
          mana_pool: emptyPool(),
          lands_played_this_turn: 0,
          max_lands_per_turn: 1,
        },
      ],
      stack: [],
      combat: [],
      log: [],
      next_seq: 1,
      next_choice: 1,
      game_over: false,
      winner_id: null,
      mulligan_pending: true,
      mulligan_count: 0,
    };

    table.status = 'in_progress';
    table.game_id = gameId;
    this.activeGame = game;

    this.addLog(game, `Match started (${table.format.toUpperCase()}): ${this.username} vs ${oppName}.`);
    this.addLog(game, `${this.username} draws an opening hand of 7 cards.`);
    this.addLog(game, `${oppName} keeps an opening hand of 7 cards.`);

    this.emit({ type: 'table_updated', table });
    this.emit({
      type: 'game_started',
      game_id: gameId,
      table_id: table.table_id,
      viewer_player_id: 'player-1',
      view: this.buildGameView(game, 'player-1'),
    });
  }

  private addLog(game: InternalGame, text: string) {
    const step = STEPS[game.step_index];
    const entry: GameLogEntry = {
      seq: game.next_seq++,
      turn: game.turn_number,
      phase: `${step.phase} — ${step.step}`,
      text,
    };
    game.log.push(entry);
    this.emit({ type: 'game_event', game_id: game.game_id, entry });
  }

  private toPermanent(card: CardView): PermanentView {
    const isCreature = card.card_types.includes('Creature');
    const hasHaste = card.keywords.some((k) => k.toLowerCase() === 'haste');
    return {
      object_id: card.object_id,
      name: card.name,
      mana_cost: card.mana_cost,
      cmc: card.cmc,
      colors: [...card.colors],
      card_types: [...card.card_types],
      subtypes: [...card.subtypes],
      supertypes: [...card.supertypes],
      rules_text: card.rules_text,
      keywords: [...card.keywords],
      power: card.power ?? null,
      toughness: card.toughness ?? null,
      base_power: card.power ?? null,
      base_toughness: card.toughness ?? null,
      damage: 0,
      loyalty: card.loyalty ?? null,
      tapped: false,
      summoning_sick: isCreature && !hasHaste,
      attacking: false,
      blocking: false,
      counters: [],
      attached_to: null,
      attachments: [],
      owner_id: card.owner_id,
      controller_id: card.controller_id,
      is_token: false,
    };
  }

  private computeLegalActions(game: InternalGame, player: InternalPlayer): LegalActionHint[] {
    const hints: LegalActionHint[] = [];
    const step = STEPS[game.step_index];
    const isMain = step.step === 'main1' || step.step === 'main2';
    const isActive = game.players[game.active_index].player_id === player.player_id;
    const stackEmpty = game.stack.length === 0;

    // Mana abilities
    for (const perm of player.battlefield) {
      if (perm.tapped) continue;
      if (
        perm.card_types.includes('Land') ||
        perm.name === 'Sol Ring' ||
        (perm.name === 'Llanowar Elves' && !perm.summoning_sick)
      ) {
        hints.push({
          kind: 'tap_for_mana',
          object_id: perm.object_id,
          label: `Tap ${perm.name} for mana`,
          requires_target: false,
        });
      }
    }

    // Play lands & cast spells
    for (const card of player.hand) {
      if (card.card_types.includes('Land')) {
        if (isActive && isMain && stackEmpty && player.lands_played_this_turn < player.max_lands_per_turn) {
          hints.push({
            kind: 'play_land',
            object_id: card.object_id,
            label: `Play ${card.name}`,
            requires_target: false,
          });
        }
        continue;
      }
      const isInstantSpeed =
        card.card_types.includes('Instant') ||
        card.keywords.some((k) => k.toLowerCase() === 'flash');
      if (!isInstantSpeed && !(isActive && isMain && stackEmpty)) {
        continue;
      }
      // Allow casting if current pool OR untapped mana sources could cover it
      const availablePool = this.estimateMaxPool(player);
      if (canPayCost(availablePool, card.mana_cost)) {
        hints.push({
          kind: 'cast_spell',
          object_id: card.object_id,
          label: `Cast ${card.name}`,
          requires_target: cardNeedsTarget(card),
        });
      }
    }

    hints.push({
      kind: 'pass_priority',
      label: game.stack.length > 0 ? 'Resolve Top of Stack' : 'Pass Priority',
      requires_target: false,
    });
    return hints;
  }

  private estimateMaxPool(player: InternalPlayer): ManaPoolView {
    const pool = { ...player.mana_pool };
    for (const perm of player.battlefield) {
      if (perm.tapped) continue;
      if (perm.name === 'Sol Ring') {
        pool.c += 2;
      } else if (perm.card_types.includes('Land') || (perm.name === 'Llanowar Elves' && !perm.summoning_sick)) {
        const col = landColorFor(perm);
        if (col === 'W') pool.w += 1;
        else if (col === 'U') pool.u += 1;
        else if (col === 'B') pool.b += 1;
        else if (col === 'R') pool.r += 1;
        else if (col === 'G') pool.g += 1;
        else pool.c += 1;
      }
    }
    return pool;
  }

  private autoTapForCost(player: InternalPlayer, costStr: string): boolean {
    if (canPayCost(player.mana_pool, costStr)) {
      return spendMana(player.mana_pool, costStr);
    }
    const cost = parseManaCost(costStr);
    const sources = player.battlefield.filter(
      (p) =>
        !p.tapped &&
        (p.card_types.includes('Land') ||
          p.name === 'Sol Ring' ||
          (p.name === 'Llanowar Elves' && !p.summoning_sick))
    );
    const tapSource = (p: PermanentView) => {
      p.tapped = true;
      if (p.name === 'Sol Ring') {
        player.mana_pool.c += 2;
        return;
      }
      const c = landColorFor(p);
      if (c === 'W') player.mana_pool.w += 1;
      else if (c === 'U') player.mana_pool.u += 1;
      else if (c === 'B') player.mana_pool.b += 1;
      else if (c === 'R') player.mana_pool.r += 1;
      else if (c === 'G') player.mana_pool.g += 1;
      else player.mana_pool.c += 1;
    };

    // First tap matching colored mana sources
    const neededColors: { key: keyof ManaPoolView; col: ManaColor; count: number }[] = [
      { key: 'w', col: 'W', count: cost.w },
      { key: 'u', col: 'U', count: cost.u },
      { key: 'b', col: 'B', count: cost.b },
      { key: 'r', col: 'R', count: cost.r },
      { key: 'g', col: 'G', count: cost.g },
    ];
    for (const need of neededColors) {
      while (player.mana_pool[need.key] < need.count) {
        const src = sources.find((s) => !s.tapped && landColorFor(s) === need.col);
        if (!src) break;
        tapSource(src);
      }
    }
    // Then tap any remaining sources for generic
    for (const src of sources) {
      if (canPayCost(player.mana_pool, costStr)) break;
      if (!src.tapped) tapSource(src);
    }
    return spendMana(player.mana_pool, costStr);
  }

  private buildPendingChoice(game: InternalGame, viewerId: string): PendingChoiceView | null {
    if (game.game_over) return null;
    const viewer = game.players.find((p) => p.player_id === viewerId);
    if (!viewer) return null;

    if (game.mulligan_pending) {
      return {
        type: 'mulligan',
        choice_id: `choice-mull-${game.mulligan_count}`,
        player_id: viewerId,
        mulligan_count: game.mulligan_count,
        cards_to_bottom: game.mulligan_count,
      };
    }

    const step = STEPS[game.step_index];
    const active = game.players[game.active_index];
    const priorityPlayer = game.players[game.priority_index];

    if (step.step === 'declare_attackers' && active.player_id === viewerId && game.combat.length === 0) {
      const eligible = viewer.battlefield
        .filter((p) => p.card_types.includes('Creature') && !p.tapped && !p.summoning_sick)
        .map((p) => p.object_id);
      if (eligible.length > 0) {
        return {
          type: 'declare_attackers',
          choice_id: `choice-atk-${game.next_choice}`,
          player_id: viewerId,
          eligible_attacker_ids: eligible,
          valid_defender_ids: game.players
            .filter((p) => p.player_id !== viewerId)
            .map((p) => p.player_id),
        };
      }
    }

    if (step.step === 'declare_blockers' && active.player_id !== viewerId && game.combat.length > 0) {
      const eligible = viewer.battlefield
        .filter((p) => p.card_types.includes('Creature') && !p.tapped)
        .map((p) => p.object_id);
      if (eligible.length > 0) {
        return {
          type: 'declare_blockers',
          choice_id: `choice-blk-${game.next_choice}`,
          player_id: viewerId,
          eligible_blocker_ids: eligible,
          attacker_ids: game.combat.map((c) => c.attacker_id),
        };
      }
    }

    if (priorityPlayer.player_id !== viewerId) return null;
    return {
      type: 'priority',
      choice_id: `choice-prio-${game.next_choice}`,
      player_id: viewerId,
      legal_actions: this.computeLegalActions(game, viewer),
    };
  }

  private buildGameView(game: InternalGame, viewerId: string): GameView {
    const step = STEPS[game.step_index];
    const players: PlayerView[] = game.players.map((p) => {
      const isViewer = p.player_id === viewerId;
      return {
        player_id: p.player_id,
        name: p.name,
        is_ai: p.is_ai,
        life: p.life,
        poison: p.poison,
        has_lost: p.has_lost,
        library_count: p.library.length,
        hand_count: p.hand.length,
        hand: isViewer ? p.hand.map((c) => ({ ...c })) : [],
        battlefield: p.battlefield.map((b) => ({ ...b, counters: [...b.counters] })),
        graveyard: p.graveyard.map((c) => ({ ...c })),
        exile: p.exile.map((c) => ({ ...c })),
        command: p.command.map((c) => ({ ...c })),
        mana_pool: { ...p.mana_pool },
        lands_played_this_turn: p.lands_played_this_turn,
        max_lands_per_turn: p.max_lands_per_turn,
      };
    });

    return {
      game_id: game.game_id,
      turn_number: game.turn_number,
      phase: step.phase,
      step: step.step,
      active_player_id: game.players[game.active_index].player_id,
      priority_player_id: game.game_over ? null : game.players[game.priority_index].player_id,
      viewer_player_id: viewerId,
      players,
      stack: game.stack.map((s) => ({ ...s, targets: [...s.targets] })),
      combat: game.combat.map((c) => ({ ...c, blocker_ids: [...c.blocker_ids] })),
      pending_choice: this.buildPendingChoice(game, viewerId),
      game_over: game.game_over,
      winner_id: game.winner_id,
      log: [...game.log],
    };
  }

  private handleAction(game: InternalGame, action: PlayerAction) {
    if (game.game_over) return;
    const p1 = game.players[0];
    const p2 = game.players[1];

    switch (action.type) {
      case 'concede': {
        p1.has_lost = true;
        this.finishGame(game, p2.player_id, p2.name, `${p1.name} conceded the match.`);
        return;
      }
      case 'submit_choice': {
        if (action.response.type === 'mulligan' && game.mulligan_pending) {
          if (action.response.keep) {
            for (const bottomId of action.response.bottom_card_ids) {
              const idx = p1.hand.findIndex((c) => c.object_id === bottomId);
              if (idx >= 0) {
                p1.library.push(p1.hand.splice(idx, 1)[0]);
              }
            }
            game.mulligan_pending = false;
            this.addLog(game, `${p1.name} keeps a hand of ${p1.hand.length} cards.`);
          } else {
            game.mulligan_count += 1;
            p1.library.push(...p1.hand.splice(0));
            for (let i = p1.library.length - 1; i > 0; i--) {
              const j = Math.floor(Math.random() * (i + 1));
              [p1.library[i], p1.library[j]] = [p1.library[j], p1.library[i]];
            }
            for (let i = 0; i < 7 && p1.library.length > 0; i++) {
              p1.hand.push(p1.library.shift()!);
            }
            this.addLog(game, `${p1.name} takes a London mulligan (#${game.mulligan_count}).`);
          }
        }
        break;
      }
      case 'play_land': {
        const idx = p1.hand.findIndex((c) => c.object_id === action.object_id);
        if (idx < 0 || p1.lands_played_this_turn >= p1.max_lands_per_turn) {
          this.emit({ type: 'error', code: 'illegal_action', message: 'Cannot play that land right now.' });
          return;
        }
        const [card] = p1.hand.splice(idx, 1);
        p1.battlefield.push(this.toPermanent(card));
        p1.lands_played_this_turn += 1;
        this.addLog(game, `${p1.name} plays ${card.name}.`);
        break;
      }
      case 'tap_for_mana': {
        const perm = p1.battlefield.find((b) => b.object_id === action.object_id);
        if (!perm || perm.tapped) return;
        perm.tapped = true;
        if (perm.name === 'Sol Ring') {
          p1.mana_pool.c += 2;
          this.addLog(game, `${p1.name} taps Sol Ring for {C}{C}.`);
        } else {
          const color = action.color ?? landColorFor(perm);
          if (color === 'W') p1.mana_pool.w += 1;
          else if (color === 'U') p1.mana_pool.u += 1;
          else if (color === 'B') p1.mana_pool.b += 1;
          else if (color === 'R') p1.mana_pool.r += 1;
          else if (color === 'G') p1.mana_pool.g += 1;
          else p1.mana_pool.c += 1;
          this.addLog(game, `${p1.name} taps ${perm.name} for {${color}}.`);
        }
        break;
      }
      case 'cast_spell': {
        const idx = p1.hand.findIndex((c) => c.object_id === action.object_id);
        if (idx < 0) return;
        const card = p1.hand[idx];
        if (!this.autoTapForCost(p1, card.mana_cost)) {
          this.emit({
            type: 'error',
            code: 'insufficient_mana',
            message: `Not enough mana to cast ${card.name} (${card.mana_cost}).`,
          });
          return;
        }
        p1.hand.splice(idx, 1);
        const targets = action.targets.length > 0 ? action.targets : cardNeedsTarget(card) ? [p2.player_id] : [];
        game.stack.push({
          object_id: card.object_id,
          source_object_id: card.object_id,
          name: card.name,
          controller_id: p1.player_id,
          is_ability: false,
          rules_text: card.rules_text,
          mana_cost: card.mana_cost,
          targets,
        });
        this.addLog(
          game,
          `${p1.name} casts ${card.name}${targets.length ? ` targeting ${this.describeTarget(game, targets[0])}` : ''}.`
        );
        break;
      }
      case 'declare_attackers': {
        game.combat = [];
        for (const pair of action.attackers) {
          const perm = p1.battlefield.find((b) => b.object_id === pair.attacker_id);
          if (perm && !perm.tapped && !perm.summoning_sick) {
            if (!perm.keywords.some((k) => k.toLowerCase() === 'vigilance')) {
              perm.tapped = true;
            }
            perm.attacking = true;
            game.combat.push({
              attacker_id: perm.object_id,
              defender_id: pair.defender_id,
              blocker_ids: [],
            });
          }
        }
        if (game.combat.length > 0) {
          this.addLog(game, `${p1.name} declares ${game.combat.length} attacker(s).`);
          // AI declares simple blockers
          this.aiDeclareBlockers(game, p2);
          game.step_index = 6; // Declare Blockers
        } else {
          this.addLog(game, `${p1.name} attacks with no creatures.`);
          game.step_index = 9; // Main 2
        }
        break;
      }
      case 'declare_blockers': {
        for (const b of action.blockers) {
          const pair = game.combat.find((c) => c.attacker_id === b.attacker_id);
          const blocker = p1.battlefield.find((p) => p.object_id === b.blocker_id);
          if (pair && blocker && !blocker.tapped) {
            blocker.blocking = true;
            pair.blocker_ids.push(blocker.object_id);
          }
        }
        this.addLog(game, `${p1.name} declares ${action.blockers.length} blocker(s).`);
        this.resolveCombatDamage(game);
        game.step_index = 9; // Main 2
        break;
      }
      case 'pass_priority': {
        if (game.stack.length > 0) {
          this.resolveTopOfStack(game);
        } else {
          this.advanceStep(game);
        }
        break;
      }
      case 'activate_ability': {
        this.addLog(game, `${p1.name} activates ability #${action.ability_index}.`);
        break;
      }
    }

    this.checkStateBasedActions(game);
    game.next_choice += 1;

    if (!game.game_over) {
      this.emit({
        type: 'game_state',
        game_id: game.game_id,
        view: this.buildGameView(game, 'player-1'),
      });
    }
  }

  private describeTarget(game: InternalGame, id: string): string {
    const pl = game.players.find((p) => p.player_id === id);
    if (pl) return pl.name;
    for (const p of game.players) {
      const perm = p.battlefield.find((b) => b.object_id === id);
      if (perm) return perm.name;
    }
    const stk = game.stack.find((s) => s.object_id === id);
    if (stk) return stk.name;
    return id;
  }

  private resolveTopOfStack(game: InternalGame) {
    const item = game.stack.pop();
    if (!item) return;
    const controller = game.players.find((p) => p.player_id === item.controller_id)!;
    const opponent = game.players.find((p) => p.player_id !== item.controller_id)!;
    const cat = findDemoCard(item.name);

    if (cat && !cat.card_types.includes('Instant') && !cat.card_types.includes('Sorcery')) {
      const cardView: CardView = {
        object_id: item.object_id,
        name: cat.name,
        mana_cost: cat.mana_cost,
        cmc: cat.cmc,
        colors: [...cat.colors],
        card_types: [...cat.card_types],
        subtypes: [...cat.subtypes],
        supertypes: [...cat.supertypes],
        rules_text: cat.rules_text,
        keywords: [...cat.keywords],
        power: cat.power != null ? Number(cat.power) : null,
        toughness: cat.toughness != null ? Number(cat.toughness) : null,
        loyalty: cat.loyalty != null ? Number(cat.loyalty) : null,
        set_code: cat.set_code,
        owner_id: controller.player_id,
        controller_id: controller.player_id,
      };
      controller.battlefield.push(this.toPermanent(cardView));
      this.addLog(game, `${item.name} resolves and enters the battlefield.`);
      return;
    }

    // Resolve instant/sorcery effects
    const targetId = item.targets[0];
    if (item.name === 'Lightning Bolt' || item.name === 'Lightning Strike' || item.name === 'Lightning Helix') {
      const targetPlayer = game.players.find((p) => p.player_id === targetId);
      if (targetPlayer) {
        targetPlayer.life -= 3;
        this.addLog(game, `${item.name} deals 3 damage to ${targetPlayer.name} (${targetPlayer.life} life).`);
      } else {
        for (const p of game.players) {
          const perm = p.battlefield.find((b) => b.object_id === targetId);
          if (perm) {
            perm.damage += 3;
            this.addLog(game, `${item.name} deals 3 damage to ${perm.name}.`);
          }
        }
      }
      if (item.name === 'Lightning Helix') {
        controller.life += 3;
        this.addLog(game, `${controller.name} gains 3 life (${controller.life} life).`);
      }
    } else if (item.name === 'Giant Growth') {
      for (const p of game.players) {
        const perm = p.battlefield.find((b) => b.object_id === targetId);
        if (perm && perm.power != null && perm.toughness != null) {
          perm.power += 3;
          perm.toughness += 3;
          this.addLog(game, `${perm.name} gets +3/+3 until end of turn.`);
        }
      }
    } else if (item.name === 'Swords to Plowshares') {
      for (const p of game.players) {
        const idx = p.battlefield.findIndex((b) => b.object_id === targetId);
        if (idx >= 0) {
          const [removed] = p.battlefield.splice(idx, 1);
          p.life += removed.power ?? 0;
          p.exile.push(this.permanentToCard(removed));
          this.addLog(game, `${removed.name} is exiled; ${p.name} gains ${removed.power ?? 0} life.`);
        }
      }
    } else if (item.name === 'Doom Blade') {
      for (const p of game.players) {
        const idx = p.battlefield.findIndex((b) => b.object_id === targetId);
        if (idx >= 0) {
          const [removed] = p.battlefield.splice(idx, 1);
          p.graveyard.push(this.permanentToCard(removed));
          this.addLog(game, `${removed.name} is destroyed.`);
        }
      }
    } else if (item.name === 'Wrath of God') {
      let destroyed = 0;
      for (const p of game.players) {
        const keep: PermanentView[] = [];
        for (const perm of p.battlefield) {
          if (perm.card_types.includes('Creature')) {
            p.graveyard.push(this.permanentToCard(perm));
            destroyed++;
          } else {
            keep.push(perm);
          }
        }
        p.battlefield = keep;
      }
      this.addLog(game, `Wrath of God destroys ${destroyed} creature(s).`);
    } else if (item.name === 'Counterspell') {
      const countered = game.stack.pop();
      if (countered) {
        this.addLog(game, `Counterspell counters ${countered.name}!`);
      } else {
        this.addLog(game, `Counterspell resolves with no remaining target.`);
      }
    } else if (item.name === 'Divination' || item.name === 'Opt' || item.name === 'Brainstorm') {
      const count = item.name === 'Opt' ? 1 : item.name === 'Divination' ? 2 : 3;
      for (let i = 0; i < count && controller.library.length > 0; i++) {
        controller.hand.push(controller.library.shift()!);
      }
      this.addLog(game, `${item.name} resolves: ${controller.name} draws ${count} card(s).`);
    } else if (item.name === 'Dark Ritual') {
      controller.mana_pool.b += 3;
      this.addLog(game, `Dark Ritual adds {B}{B}{B} to ${controller.name}'s mana pool.`);
    } else {
      opponent.life -= 2;
      this.addLog(game, `${item.name} resolves.`);
    }

    if (cat) {
      controller.graveyard.push({
        object_id: item.object_id,
        name: cat.name,
        mana_cost: cat.mana_cost,
        cmc: cat.cmc,
        colors: [...cat.colors],
        card_types: [...cat.card_types],
        subtypes: [...cat.subtypes],
        supertypes: [...cat.supertypes],
        rules_text: cat.rules_text,
        keywords: [...cat.keywords],
        power: cat.power != null ? Number(cat.power) : null,
        toughness: cat.toughness != null ? Number(cat.toughness) : null,
        loyalty: cat.loyalty != null ? Number(cat.loyalty) : null,
        set_code: cat.set_code,
        owner_id: controller.player_id,
        controller_id: controller.player_id,
      });
    }
  }

  private permanentToCard(p: PermanentView): CardView {
    return {
      object_id: p.object_id,
      name: p.name,
      mana_cost: p.mana_cost,
      cmc: p.cmc,
      colors: [...p.colors],
      card_types: [...p.card_types],
      subtypes: [...p.subtypes],
      supertypes: [...p.supertypes],
      rules_text: p.rules_text,
      keywords: [...p.keywords],
      power: p.base_power ?? p.power ?? null,
      toughness: p.base_toughness ?? p.toughness ?? null,
      loyalty: p.loyalty ?? null,
      set_code: null,
      owner_id: p.owner_id,
      controller_id: p.controller_id,
    };
  }

  private aiDeclareBlockers(game: InternalGame, ai: InternalPlayer) {
    const untapped = ai.battlefield.filter((p) => p.card_types.includes('Creature') && !p.tapped);
    let idx = 0;
    for (const pair of game.combat) {
      if (idx >= untapped.length) break;
      const blocker = untapped[idx++];
      blocker.blocking = true;
      pair.blocker_ids.push(blocker.object_id);
      this.addLog(game, `${ai.name} blocks with ${blocker.name}.`);
    }
  }

  private resolveCombatDamage(game: InternalGame) {
    const attackerPlayer = game.players[game.active_index];
    const defenderPlayer = game.players[1 - game.active_index];

    for (const pair of game.combat) {
      const attacker = attackerPlayer.battlefield.find((p) => p.object_id === pair.attacker_id);
      if (!attacker) continue;
      const atkPow = attacker.power ?? 0;

      if (pair.blocker_ids.length === 0) {
        defenderPlayer.life -= atkPow;
        if (attacker.keywords.includes('Lifelink')) attackerPlayer.life += atkPow;
        this.addLog(
          game,
          `${attacker.name} deals ${atkPow} unblocked combat damage to ${defenderPlayer.name} (${defenderPlayer.life} life).`
        );
      } else {
        const blocker = defenderPlayer.battlefield.find((p) => p.object_id === pair.blocker_ids[0]);
        if (blocker) {
          const blkPow = blocker.power ?? 0;
          blocker.damage += atkPow;
          attacker.damage += blkPow;
          this.addLog(
            game,
            `Combat: ${attacker.name} (${atkPow}/${attacker.toughness}) clashes with ${blocker.name} (${blkPow}/${blocker.toughness}).`
          );
        }
      }
      attacker.attacking = false;
    }
    for (const p of defenderPlayer.battlefield) {
      p.blocking = false;
    }
    game.combat = [];
  }

  private advanceStep(game: InternalGame) {
    // Empty mana pools between steps
    for (const p of game.players) {
      if (totalMana(p.mana_pool) > 0) p.mana_pool = emptyPool();
    }

    const current = STEPS[game.step_index];
    if (current.step === 'declare_blockers' && game.combat.length > 0) {
      this.resolveCombatDamage(game);
    }

    game.step_index += 1;

    // Skip Begin Combat / End Combat smoothly for snappy play
    if (game.step_index === 4) game.step_index = 5;
    if (game.step_index === 5) {
      const active = game.players[game.active_index];
      const hasAttackers = active.battlefield.some(
        (p) => p.card_types.includes('Creature') && !p.tapped && !p.summoning_sick
      );
      if (!hasAttackers) {
        game.step_index = 9; // Jump to Main 2
      }
    }
    if (game.step_index === 7 || game.step_index === 8) {
      game.step_index = 9;
    }

    if (game.step_index >= STEPS.length - 1) {
      // End of turn cleanup
      for (const p of game.players) {
        for (const perm of p.battlefield) {
          perm.damage = 0;
          perm.attacking = false;
          perm.blocking = false;
          if (perm.base_power != null) perm.power = perm.base_power;
          if (perm.base_toughness != null) perm.toughness = perm.base_toughness;
        }
      }
      game.active_index = 1 - game.active_index;
      game.priority_index = game.active_index;
      game.turn_number += 1;
      game.step_index = 3; // Untap + Draw -> Main 1
      const active = game.players[game.active_index];
      active.lands_played_this_turn = 0;
      for (const perm of active.battlefield) {
        perm.tapped = false;
        perm.summoning_sick = false;
      }
      if (active.library.length > 0) {
        active.hand.push(active.library.shift()!);
        this.addLog(game, `--- Turn ${game.turn_number}: ${active.name} untaps and draws a card. ---`);
      } else {
        active.has_lost = true;
        const winner = game.players[1 - game.active_index];
        this.finishGame(game, winner.player_id, winner.name, `${active.name} attempted to draw from an empty library.`);
        return;
      }

      if (active.is_ai) {
        this.runAiTurn(game, active);
      }
    }
  }

  private runAiTurn(game: InternalGame, ai: InternalPlayer) {
    const human = game.players[0];

    // 1. Play a land if available
    const landIdx = ai.hand.findIndex((c) => c.card_types.includes('Land'));
    if (landIdx >= 0) {
      const [land] = ai.hand.splice(landIdx, 1);
      ai.battlefield.push(this.toPermanent(land));
      ai.lands_played_this_turn += 1;
      this.addLog(game, `${ai.name} plays ${land.name}.`);
    }

    // 2. Cast affordable creatures or draw spells
    for (let attempt = 0; attempt < 2; attempt++) {
      const pool = this.estimateMaxPool(ai);
      const castIdx = ai.hand.findIndex(
        (c) =>
          !c.card_types.includes('Land') &&
          c.name !== 'Counterspell' &&
          c.name !== 'Wrath of God' &&
          canPayCost(pool, c.mana_cost)
      );
      if (castIdx < 0) break;
      const card = ai.hand[castIdx];
      if (!this.autoTapForCost(ai, card.mana_cost)) break;
      ai.hand.splice(castIdx, 1);
      const targets: string[] = [];
      if (cardNeedsTarget(card)) {
        const humanCreature = human.battlefield.find((p) => p.card_types.includes('Creature'));
        targets.push(humanCreature ? humanCreature.object_id : human.player_id);
      }
      game.stack.push({
        object_id: card.object_id,
        source_object_id: card.object_id,
        name: card.name,
        controller_id: ai.player_id,
        is_ability: false,
        rules_text: card.rules_text,
        mana_cost: card.mana_cost,
        targets,
      });
      this.addLog(game, `${ai.name} casts ${card.name}.`);
      this.resolveTopOfStack(game);
      this.checkStateBasedActions(game);
      if (game.game_over) return;
    }

    // 3. Attack with ready creatures
    const attackers = ai.battlefield.filter(
      (p) => p.card_types.includes('Creature') && !p.tapped && !p.summoning_sick
    );
    if (attackers.length > 0) {
      game.combat = [];
      for (const atk of attackers) {
        if (!atk.keywords.includes('Vigilance')) atk.tapped = true;
        atk.attacking = true;
        game.combat.push({
          attacker_id: atk.object_id,
          defender_id: human.player_id,
          blocker_ids: [],
        });
      }
      this.addLog(game, `${ai.name} attacks with ${attackers.map((a) => a.name).join(', ')}.`);
      const humanHasBlockers = human.battlefield.some(
        (p) => p.card_types.includes('Creature') && !p.tapped
      );
      if (humanHasBlockers) {
        game.step_index = 6; // Pause for human Declare Blockers!
        game.priority_index = 0;
        return;
      }
      this.resolveCombatDamage(game);
      this.checkStateBasedActions(game);
      if (game.game_over) return;
    }

    // 4. Pass back to human's turn
    this.addLog(game, `${ai.name} ends their turn.`);
    game.step_index = STEPS.length - 1;
    this.advanceStep(game);
  }

  private checkStateBasedActions(game: InternalGame) {
    for (const p of game.players) {
      const survivors: PermanentView[] = [];
      for (const perm of p.battlefield) {
        if (
          perm.card_types.includes('Creature') &&
          perm.toughness != null &&
          (perm.toughness <= 0 || perm.damage >= perm.toughness)
        ) {
          p.graveyard.push(this.permanentToCard(perm));
          this.addLog(game, `${perm.name} dies (lethal damage / 0 toughness).`);
        } else {
          survivors.push(perm);
        }
      }
      p.battlefield = survivors;
      if (p.life <= 0 || p.poison >= 10) {
        p.has_lost = true;
      }
    }

    const losers = game.players.filter((p) => p.has_lost);
    if (losers.length > 0) {
      const winner = game.players.find((p) => !p.has_lost) ?? null;
      this.finishGame(
        game,
        winner?.player_id ?? null,
        winner?.name ?? null,
        winner ? `${winner.name} wins the match!` : 'Match ended in a draw.'
      );
    }
  }

  private finishGame(
    game: InternalGame,
    winnerId: string | null,
    winnerName: string | null,
    reason: string
  ) {
    game.game_over = true;
    game.winner_id = winnerId;
    this.addLog(game, `GAME OVER: ${reason}`);
    this.finishedGames.set(game.game_id, [...game.log]);
    const table = this.tables.find((t) => t.table_id === game.table_id);
    if (table) {
      table.status = 'finished';
      this.emit({ type: 'table_updated', table });
    }
    this.emit({
      type: 'game_over',
      game_id: game.game_id,
      winner_id: winnerId,
      winner_name: winnerName,
      reason,
      view: this.buildGameView(game, 'player-1'),
    });
  }
}
