// 1:1 mirror of `crates/mage-protocol` wire contract (board #9).
// All tagged enums use `#[serde(tag = "type", rename_all = "snake_case")]`.
// All struct fields use `snake_case`, and all IDs are strings.

export type ManaColor = 'W' | 'U' | 'B' | 'R' | 'G' | 'C';

export type DeckFormat =
  | 'standard'
  | 'modern'
  | 'commander'
  | 'limited'
  | 'freeform';

export type AiDifficulty = 'easy' | 'medium' | 'hard';

export type TableStatus = 'waiting' | 'ready' | 'in_progress' | 'finished';

export interface ManaPoolView {
  w: number;
  u: number;
  b: number;
  r: number;
  g: number;
  c: number;
}

export interface CounterView {
  kind: string;
  count: number;
}

export interface CardView {
  object_id: string;
  name: string;
  mana_cost: string;
  cmc: number;
  colors: ManaColor[];
  card_types: string[];
  subtypes: string[];
  supertypes: string[];
  rules_text: string;
  keywords: string[];
  power?: number | null;
  toughness?: number | null;
  loyalty?: number | null;
  set_code?: string | null;
  owner_id: string;
  controller_id: string;
}

export interface PermanentView {
  object_id: string;
  name: string;
  mana_cost: string;
  cmc: number;
  colors: ManaColor[];
  card_types: string[];
  subtypes: string[];
  supertypes: string[];
  rules_text: string;
  keywords: string[];
  power?: number | null;
  toughness?: number | null;
  base_power?: number | null;
  base_toughness?: number | null;
  damage: number;
  loyalty?: number | null;
  tapped: boolean;
  summoning_sick: boolean;
  attacking: boolean;
  blocking: boolean;
  counters: CounterView[];
  attached_to?: string | null;
  attachments: string[];
  owner_id: string;
  controller_id: string;
  is_token: boolean;
}

export interface StackObjectView {
  object_id: string;
  source_object_id?: string | null;
  name: string;
  controller_id: string;
  is_ability: boolean;
  rules_text: string;
  mana_cost: string;
  targets: string[];
}

export interface CombatPairView {
  attacker_id: string;
  defender_id: string;
  blocker_ids: string[];
}

export interface GameLogEntry {
  seq: number;
  turn: number;
  phase: string;
  text: string;
}

export interface LegalActionHint {
  kind: string;
  object_id?: string | null;
  ability_index?: number | null;
  label: string;
  requires_target: boolean;
}

export type PendingChoiceView =
  | {
      type: 'priority';
      choice_id: string;
      player_id: string;
      legal_actions: LegalActionHint[];
    }
  | {
      type: 'mulligan';
      choice_id: string;
      player_id: string;
      mulligan_count: number;
      cards_to_bottom: number;
    }
  | {
      type: 'declare_attackers';
      choice_id: string;
      player_id: string;
      eligible_attacker_ids: string[];
      valid_defender_ids: string[];
    }
  | {
      type: 'declare_blockers';
      choice_id: string;
      player_id: string;
      eligible_blocker_ids: string[];
      attacker_ids: string[];
    }
  | {
      type: 'choose_targets';
      choice_id: string;
      player_id: string;
      prompt: string;
      min: number;
      max: number;
      valid_target_ids: string[];
    }
  | {
      type: 'choose_objects';
      choice_id: string;
      player_id: string;
      prompt: string;
      min: number;
      max: number;
      candidate_ids: string[];
    }
  | {
      type: 'choose_yes_no';
      choice_id: string;
      player_id: string;
      prompt: string;
    }
  | {
      type: 'choose_option';
      choice_id: string;
      player_id: string;
      prompt: string;
      options: string[];
    }
  | {
      type: 'choose_color';
      choice_id: string;
      player_id: string;
      prompt: string;
    }
  | {
      type: 'choose_number';
      choice_id: string;
      player_id: string;
      prompt: string;
      min: number;
      max: number;
    };

export interface PlayerView {
  player_id: string;
  name: string;
  is_ai: boolean;
  life: number;
  poison: number;
  has_lost: boolean;
  library_count: number;
  hand_count: number;
  hand: CardView[]; // Empty array [] when redacted for opponents
  battlefield: PermanentView[];
  graveyard: CardView[];
  exile: CardView[];
  command: CardView[];
  mana_pool: ManaPoolView;
  lands_played_this_turn: number;
  max_lands_per_turn: number;
}

export interface GameView {
  game_id: string;
  turn_number: number;
  phase: string;
  step: string;
  active_player_id: string;
  priority_player_id?: string | null;
  viewer_player_id?: string | null;
  players: PlayerView[];
  stack: StackObjectView[];
  combat: CombatPairView[];
  pending_choice?: PendingChoiceView | null;
  game_over: boolean;
  winner_id?: string | null;
  log: GameLogEntry[];
}

export interface TableSeatView {
  seat_index: number;
  player_name?: string | null;
  is_ai: boolean;
  ai_difficulty?: AiDifficulty | null;
  deck_ready: boolean;
}

export interface TableView {
  table_id: string;
  name: string;
  host: string;
  format: DeckFormat;
  status: TableStatus;
  max_players: number;
  seats: TableSeatView[];
  game_id?: string | null;
  created_at: number;
}

export interface LobbyState {
  online_users: string[];
  tables: TableView[];
}

export interface DeckCardEntry {
  name: string;
  quantity: number;
  set_code?: string;
}

export interface DeckList {
  name: string;
  format: DeckFormat;
  mainboard: DeckCardEntry[];
  sideboard: DeckCardEntry[];
  commander?: string;
}

export interface CardCatalogEntry {
  id: string;
  name: string;
  set_code: string;
  collector_number: string;
  mana_cost: string;
  cmc: number;
  colors: ManaColor[];
  card_types: string[];
  subtypes: string[];
  supertypes: string[];
  rules_text: string;
  keywords: string[];
  power?: string | null;
  toughness?: string | null;
  loyalty?: string | null;
  rarity: string;
  tier: number;
}

// --- WebSocket Messages ---

export type ChoiceResponse =
  | { type: 'yes_no'; accepted: boolean }
  | { type: 'select_objects'; object_ids: string[] }
  | { type: 'select_targets'; target_ids: string[] }
  | { type: 'select_option'; index: number }
  | { type: 'choose_color'; color: ManaColor }
  | { type: 'choose_number'; value: number }
  | { type: 'mulligan'; keep: boolean; bottom_card_ids: string[] };

export type PlayerAction =
  | { type: 'pass_priority' }
  | { type: 'play_land'; object_id: string }
  | {
      type: 'cast_spell';
      object_id: string;
      targets: string[];
      x_value?: number;
      mode?: number;
    }
  | {
      type: 'activate_ability';
      object_id: string;
      ability_index: number;
      targets: string[];
    }
  | { type: 'tap_for_mana'; object_id: string; color?: ManaColor }
  | {
      type: 'declare_attackers';
      attackers: { attacker_id: string; defender_id: string }[];
    }
  | {
      type: 'declare_blockers';
      blockers: { blocker_id: string; attacker_id: string }[];
    }
  | { type: 'submit_choice'; choice_id: string; response: ChoiceResponse }
  | { type: 'concede' };

export type ClientMessage =
  | { type: 'authenticate'; username: string }
  | {
      type: 'connect_remote';
      host: string;
      port: number;
      username: string;
      password?: string;
      register?: boolean;
      email?: string;
    }
  | { type: 'disconnect_remote' }
  | { type: 'get_lobby' }
  | {
      type: 'create_table';
      name: string;
      format: DeckFormat;
      max_players: number;
      vs_ai: boolean;
      ai_difficulty?: AiDifficulty;
      deck?: DeckList;
    }
  | { type: 'join_table'; table_id: string; deck?: DeckList }
  | { type: 'leave_table'; table_id: string }
  | { type: 'submit_deck'; table_id: string; deck: DeckList }
  | { type: 'start_table'; table_id: string }
  | { type: 'spectate_game'; game_id: string }
  | { type: 'stop_spectating'; game_id: string }
  | { type: 'game_action'; game_id: string; action: PlayerAction }
  | { type: 'chat'; channel: string; text: string }
  | { type: 'ping'; seq: number };

export interface ChatMessagePayload {
  channel: string;
  sender: string;
  text: string;
  timestamp: number;
}

export interface RemoteConnectedInfo {
  host: string;
  port: number;
  username: string;
  server_version: string;
}

export type ServerMessage =
  | { type: 'authenticated'; session_id: string; username: string }
  | ({ type: 'remote_connected' } & RemoteConnectedInfo)
  | { type: 'remote_disconnected'; reason: string }
  | { type: 'lobby_state'; lobby: LobbyState }
  | { type: 'table_updated'; table: TableView }
  | {
      type: 'game_started';
      game_id: string;
      table_id: string;
      viewer_player_id?: string | null;
      view: GameView;
    }
  | { type: 'game_state'; game_id: string; view: GameView }
  | { type: 'game_event'; game_id: string; entry: GameLogEntry }
  | {
      type: 'game_over';
      game_id: string;
      winner_id?: string | null;
      winner_name?: string | null;
      reason: string;
      view: GameView;
    }
  | ({ type: 'chat_message' } & ChatMessagePayload)
  | { type: 'error'; code: string; message: string }
  | { type: 'pong'; seq: number };

// --- REST Responses ---

export interface HealthResponse {
  status: string;
  version: string;
  card_count: number;
}

export interface CardCatalogResponse {
  total: number;
  cards: CardCatalogEntry[];
}

export interface FormatInfo {
  id: DeckFormat;
  name: string;
  min_deck_size: number;
  max_copies: number;
  singleton: boolean;
  starting_life: number;
}

export interface FormatsResponse {
  formats: FormatInfo[];
}

export interface DeckPresetsResponse {
  decks: DeckList[];
}

export interface DeckValidationError {
  kind: string;
  card_name?: string | null;
  message: string;
}

export interface DeckValidationResponse {
  valid: boolean;
  format: DeckFormat;
  mainboard_count: number;
  sideboard_count: number;
  errors: DeckValidationError[];
}

export interface DeckImportResponse {
  deck: DeckList;
  warnings: string[];
}

export interface ReplayResponse {
  game_id: string;
  entries: GameLogEntry[];
}
