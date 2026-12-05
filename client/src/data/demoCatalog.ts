import type {
  CardCatalogEntry,
  DeckFormat,
  DeckList,
  FormatInfo,
} from '../protocol/types';

export const DEMO_FORMATS: FormatInfo[] = [
  {
    id: 'standard',
    name: 'Standard',
    min_deck_size: 60,
    max_copies: 4,
    singleton: false,
    starting_life: 20,
  },
  {
    id: 'modern',
    name: 'Modern',
    min_deck_size: 60,
    max_copies: 4,
    singleton: false,
    starting_life: 20,
  },
  {
    id: 'commander',
    name: 'Commander (EDH)',
    min_deck_size: 100,
    max_copies: 1,
    singleton: true,
    starting_life: 40,
  },
  {
    id: 'limited',
    name: 'Limited (Draft / Sealed)',
    min_deck_size: 40,
    max_copies: 99,
    singleton: false,
    starting_life: 20,
  },
  {
    id: 'freeform',
    name: 'Freeform / Kitchen Table',
    min_deck_size: 40,
    max_copies: 99,
    singleton: false,
    starting_life: 20,
  },
];

export const DEMO_CARDS: CardCatalogEntry[] = [
  // Basic Lands
  {
    id: 'LEA-286',
    name: 'Plains',
    set_code: 'LEA',
    collector_number: '286',
    mana_cost: '',
    cmc: 0,
    colors: [],
    card_types: ['Land'],
    subtypes: ['Plains'],
    supertypes: ['Basic'],
    rules_text: '{T}: Add {W}.',
    keywords: [],
    rarity: 'common',
    tier: 1,
  },
  {
    id: 'LEA-288',
    name: 'Island',
    set_code: 'LEA',
    collector_number: '288',
    mana_cost: '',
    cmc: 0,
    colors: [],
    card_types: ['Land'],
    subtypes: ['Island'],
    supertypes: ['Basic'],
    rules_text: '{T}: Add {U}.',
    keywords: [],
    rarity: 'common',
    tier: 1,
  },
  {
    id: 'LEA-290',
    name: 'Swamp',
    set_code: 'LEA',
    collector_number: '290',
    mana_cost: '',
    cmc: 0,
    colors: [],
    card_types: ['Land'],
    subtypes: ['Swamp'],
    supertypes: ['Basic'],
    rules_text: '{T}: Add {B}.',
    keywords: [],
    rarity: 'common',
    tier: 1,
  },
  {
    id: 'LEA-292',
    name: 'Mountain',
    set_code: 'LEA',
    collector_number: '292',
    mana_cost: '',
    cmc: 0,
    colors: [],
    card_types: ['Land'],
    subtypes: ['Mountain'],
    supertypes: ['Basic'],
    rules_text: '{T}: Add {R}.',
    keywords: [],
    rarity: 'common',
    tier: 1,
  },
  {
    id: 'LEA-294',
    name: 'Forest',
    set_code: 'LEA',
    collector_number: '294',
    mana_cost: '',
    cmc: 0,
    colors: [],
    card_types: ['Land'],
    subtypes: ['Forest'],
    supertypes: ['Basic'],
    rules_text: '{T}: Add {G}.',
    keywords: [],
    rarity: 'common',
    tier: 1,
  },
  {
    id: 'RAV-284',
    name: 'Steam Vents',
    set_code: 'RAV',
    collector_number: '284',
    mana_cost: '',
    cmc: 0,
    colors: [],
    card_types: ['Land'],
    subtypes: ['Island', 'Mountain'],
    supertypes: [],
    rules_text: '({T}: Add {U} or {R}.) As Steam Vents enters the battlefield, you may pay 2 life. If you don\'t, it enters tapped.',
    keywords: [],
    rarity: 'rare',
    tier: 2,
  },
  {
    id: 'GPT-165',
    name: 'Stomping Ground',
    set_code: 'GPT',
    collector_number: '165',
    mana_cost: '',
    cmc: 0,
    colors: [],
    card_types: ['Land'],
    subtypes: ['Mountain', 'Forest'],
    supertypes: [],
    rules_text: '({T}: Add {R} or {G}.) As Stomping Ground enters the battlefield, you may pay 2 life. If you don\'t, it enters tapped.',
    keywords: [],
    rarity: 'rare',
    tier: 2,
  },
  // White
  {
    id: 'LEA-37',
    name: 'Savannah Lions',
    set_code: 'LEA',
    collector_number: '37',
    mana_cost: '{W}',
    cmc: 1,
    colors: ['W'],
    card_types: ['Creature'],
    subtypes: ['Cat'],
    supertypes: [],
    rules_text: '',
    keywords: [],
    power: '2',
    toughness: '1',
    rarity: 'rare',
    tier: 1,
  },
  {
    id: 'LEA-41',
    name: 'Swords to Plowshares',
    set_code: 'LEA',
    collector_number: '41',
    mana_cost: '{W}',
    cmc: 1,
    colors: ['W'],
    card_types: ['Instant'],
    subtypes: [],
    supertypes: [],
    rules_text: 'Exile target creature. Its controller gains life equal to its power.',
    keywords: [],
    rarity: 'uncommon',
    tier: 2,
  },
  {
    id: 'M11-36',
    name: 'Squadron Hawk',
    set_code: 'M11',
    collector_number: '36',
    mana_cost: '{1}{W}',
    cmc: 2,
    colors: ['W'],
    card_types: ['Creature'],
    subtypes: ['Bird'],
    supertypes: [],
    rules_text: 'Flying. When Squadron Hawk enters, you may search your library for up to three cards named Squadron Hawk, reveal them, and put them into your hand.',
    keywords: ['Flying'],
    power: '1',
    toughness: '1',
    rarity: 'common',
    tier: 2,
  },
  {
    id: 'LEA-39',
    name: 'Serra Angel',
    set_code: 'LEA',
    collector_number: '39',
    mana_cost: '{3}{W}{W}',
    cmc: 5,
    colors: ['W'],
    card_types: ['Creature'],
    subtypes: ['Angel'],
    supertypes: [],
    rules_text: 'Flying, vigilance',
    keywords: ['Flying', 'Vigilance'],
    power: '4',
    toughness: '4',
    rarity: 'uncommon',
    tier: 1,
  },
  {
    id: 'LEA-45',
    name: 'Wrath of God',
    set_code: 'LEA',
    collector_number: '45',
    mana_cost: '{2}{W}{W}',
    cmc: 4,
    colors: ['W'],
    card_types: ['Sorcery'],
    subtypes: [],
    supertypes: [],
    rules_text: 'Destroy all creatures. They can\'t be regenerated.',
    keywords: [],
    rarity: 'rare',
    tier: 2,
  },
  {
    id: 'M10-12',
    name: 'Baneslayer Angel',
    set_code: 'M10',
    collector_number: '12',
    mana_cost: '{3}{W}{W}',
    cmc: 5,
    colors: ['W'],
    card_types: ['Creature'],
    subtypes: ['Angel'],
    supertypes: [],
    rules_text: 'Flying, first strike, lifelink, protection from Demons and from Dragons',
    keywords: ['Flying', 'First Strike', 'Lifelink'],
    power: '5',
    toughness: '5',
    rarity: 'mythic',
    tier: 1,
  },
  // Blue
  {
    id: 'INV-64',
    name: 'Opt',
    set_code: 'INV',
    collector_number: '64',
    mana_cost: '{U}',
    cmc: 1,
    colors: ['U'],
    card_types: ['Instant'],
    subtypes: [],
    supertypes: [],
    rules_text: 'Scry 1. Draw a card.',
    keywords: [],
    rarity: 'common',
    tier: 2,
  },
  {
    id: 'ICE-61',
    name: 'Brainstorm',
    set_code: 'ICE',
    collector_number: '61',
    mana_cost: '{U}',
    cmc: 1,
    colors: ['U'],
    card_types: ['Instant'],
    subtypes: [],
    supertypes: [],
    rules_text: 'Draw three cards, then put two cards from your hand on top of your library in any order.',
    keywords: [],
    rarity: 'common',
    tier: 2,
  },
  {
    id: 'LEA-54',
    name: 'Counterspell',
    set_code: 'LEA',
    collector_number: '54',
    mana_cost: '{U}{U}',
    cmc: 2,
    colors: ['U'],
    card_types: ['Instant'],
    subtypes: [],
    supertypes: [],
    rules_text: 'Counter target spell.',
    keywords: [],
    rarity: 'uncommon',
    tier: 2,
  },
  {
    id: 'M10-55',
    name: 'Divination',
    set_code: 'M10',
    collector_number: '55',
    mana_cost: '{2}{U}',
    cmc: 3,
    colors: ['U'],
    card_types: ['Sorcery'],
    subtypes: [],
    supertypes: [],
    rules_text: 'Draw two cards.',
    keywords: [],
    rarity: 'common',
    tier: 2,
  },
  {
    id: 'LEA-47',
    name: 'Air Elemental',
    set_code: 'LEA',
    collector_number: '47',
    mana_cost: '{3}{U}{U}',
    cmc: 5,
    colors: ['U'],
    card_types: ['Creature'],
    subtypes: ['Elemental'],
    supertypes: [],
    rules_text: 'Flying',
    keywords: ['Flying'],
    power: '4',
    toughness: '4',
    rarity: 'uncommon',
    tier: 1,
  },
  {
    id: 'ISD-78',
    name: 'Snapcaster Mage',
    set_code: 'ISD',
    collector_number: '78',
    mana_cost: '{1}{U}',
    cmc: 2,
    colors: ['U'],
    card_types: ['Creature'],
    subtypes: ['Human', 'Wizard'],
    supertypes: [],
    rules_text: 'Flash. When Snapcaster Mage enters, target instant or sorcery card in your graveyard gains flashback until end of turn.',
    keywords: ['Flash'],
    power: '2',
    toughness: '1',
    rarity: 'rare',
    tier: 3,
  },
  // Black
  {
    id: 'LEA-98',
    name: 'Dark Ritual',
    set_code: 'LEA',
    collector_number: '98',
    mana_cost: '{B}',
    cmc: 1,
    colors: ['B'],
    card_types: ['Instant'],
    subtypes: [],
    supertypes: [],
    rules_text: 'Add {B}{B}{B}.',
    keywords: [],
    rarity: 'common',
    tier: 2,
  },
  {
    id: 'LRW-145',
    name: 'Thoughtseize',
    set_code: 'LRW',
    collector_number: '145',
    mana_cost: '{B}',
    cmc: 1,
    colors: ['B'],
    card_types: ['Sorcery'],
    subtypes: [],
    supertypes: [],
    rules_text: 'Target player reveals their hand. You choose a nonland card from it. That player discards that card. You lose 2 life.',
    keywords: [],
    rarity: 'rare',
    tier: 2,
  },
  {
    id: 'M10-95',
    name: 'Doom Blade',
    set_code: 'M10',
    collector_number: '95',
    mana_cost: '{1}{B}',
    cmc: 2,
    colors: ['B'],
    card_types: ['Instant'],
    subtypes: [],
    supertypes: [],
    rules_text: 'Destroy target nonblack creature.',
    keywords: [],
    rarity: 'common',
    tier: 2,
  },
  {
    id: 'ZEN-115',
    name: 'Vampire Nighthawk',
    set_code: 'ZEN',
    collector_number: '115',
    mana_cost: '{1}{B}{B}',
    cmc: 3,
    colors: ['B'],
    card_types: ['Creature'],
    subtypes: ['Vampire', 'Shaman'],
    supertypes: [],
    rules_text: 'Flying, deathtouch, lifelink',
    keywords: ['Flying', 'Deathtouch', 'Lifelink'],
    power: '2',
    toughness: '3',
    rarity: 'uncommon',
    tier: 1,
  },
  {
    id: 'M12-97',
    name: 'Grave Titan',
    set_code: 'M12',
    collector_number: '97',
    mana_cost: '{4}{B}{B}',
    cmc: 6,
    colors: ['B'],
    card_types: ['Creature'],
    subtypes: ['Giant'],
    supertypes: [],
    rules_text: 'Deathtouch. Whenever Grave Titan enters or attacks, create two 2/2 black Zombie creature tokens.',
    keywords: ['Deathtouch'],
    power: '6',
    toughness: '6',
    rarity: 'mythic',
    tier: 2,
  },
  // Red
  {
    id: 'LEA-161',
    name: 'Lightning Bolt',
    set_code: 'LEA',
    collector_number: '161',
    mana_cost: '{R}',
    cmc: 1,
    colors: ['R'],
    card_types: ['Instant'],
    subtypes: [],
    supertypes: [],
    rules_text: 'Lightning Bolt deals 3 damage to any target.',
    keywords: [],
    rarity: 'common',
    tier: 2,
  },
  {
    id: 'ZEN-126',
    name: 'Goblin Guide',
    set_code: 'ZEN',
    collector_number: '126',
    mana_cost: '{R}',
    cmc: 1,
    colors: ['R'],
    card_types: ['Creature'],
    subtypes: ['Goblin', 'Scout'],
    supertypes: [],
    rules_text: 'Haste. Whenever Goblin Guide attacks, defending player reveals the top card of their library.',
    keywords: ['Haste'],
    power: '2',
    toughness: '2',
    rarity: 'rare',
    tier: 2,
  },
  {
    id: 'KTK-118',
    name: 'Monastery Swiftspear',
    set_code: 'KTK',
    collector_number: '118',
    mana_cost: '{R}',
    cmc: 1,
    colors: ['R'],
    card_types: ['Creature'],
    subtypes: ['Human', 'Monk'],
    supertypes: [],
    rules_text: 'Haste, prowess',
    keywords: ['Haste', 'Prowess'],
    power: '1',
    toughness: '2',
    rarity: 'uncommon',
    tier: 1,
  },
  {
    id: 'LEA-176',
    name: 'Shivan Dragon',
    set_code: 'LEA',
    collector_number: '176',
    mana_cost: '{4}{R}{R}',
    cmc: 6,
    colors: ['R'],
    card_types: ['Creature'],
    subtypes: ['Dragon'],
    supertypes: [],
    rules_text: 'Flying. {R}: Shivan Dragon gets +1/+0 until end of turn.',
    keywords: ['Flying'],
    power: '5',
    toughness: '5',
    rarity: 'rare',
    tier: 2,
  },
  {
    id: 'M10-146',
    name: 'Lightning Strike',
    set_code: 'M10',
    collector_number: '146',
    mana_cost: '{1}{R}',
    cmc: 2,
    colors: ['R'],
    card_types: ['Instant'],
    subtypes: [],
    supertypes: [],
    rules_text: 'Lightning Strike deals 3 damage to any target.',
    keywords: [],
    rarity: 'common',
    tier: 2,
  },
  {
    id: 'LEA-150',
    name: 'Fireball',
    set_code: 'LEA',
    collector_number: '150',
    mana_cost: '{X}{R}',
    cmc: 1,
    colors: ['R'],
    card_types: ['Sorcery'],
    subtypes: [],
    supertypes: [],
    rules_text: 'Fireball deals X damage divided evenly, rounded down, among any number of targets.',
    keywords: [],
    rarity: 'uncommon',
    tier: 3,
  },
  // Green
  {
    id: 'LEA-210',
    name: 'Llanowar Elves',
    set_code: 'LEA',
    collector_number: '210',
    mana_cost: '{G}',
    cmc: 1,
    colors: ['G'],
    card_types: ['Creature'],
    subtypes: ['Elf', 'Druid'],
    supertypes: [],
    rules_text: '{T}: Add {G}.',
    keywords: [],
    power: '1',
    toughness: '1',
    rarity: 'common',
    tier: 1,
  },
  {
    id: 'LEA-197',
    name: 'Giant Growth',
    set_code: 'LEA',
    collector_number: '197',
    mana_cost: '{G}',
    cmc: 1,
    colors: ['G'],
    card_types: ['Instant'],
    subtypes: [],
    supertypes: [],
    rules_text: 'Target creature gets +3/+3 until end of turn.',
    keywords: [],
    rarity: 'common',
    tier: 2,
  },
  {
    id: 'LEA-199',
    name: 'Grizzly Bears',
    set_code: 'LEA',
    collector_number: '199',
    mana_cost: '{1}{G}',
    cmc: 2,
    colors: ['G'],
    card_types: ['Creature'],
    subtypes: ['Bear'],
    supertypes: [],
    rules_text: '',
    keywords: [],
    power: '2',
    toughness: '2',
    rarity: 'common',
    tier: 1,
  },
  {
    id: 'M10-189',
    name: 'Leatherback Baloth',
    set_code: 'M10',
    collector_number: '189',
    mana_cost: '{G}{G}{G}',
    cmc: 3,
    colors: ['G'],
    card_types: ['Creature'],
    subtypes: ['Beast'],
    supertypes: [],
    rules_text: '',
    keywords: [],
    power: '4',
    toughness: '5',
    rarity: 'uncommon',
    tier: 1,
  },
  {
    id: 'XLN-185',
    name: 'Colossal Dreadmaw',
    set_code: 'XLN',
    collector_number: '185',
    mana_cost: '{4}{G}{G}',
    cmc: 6,
    colors: ['G'],
    card_types: ['Creature'],
    subtypes: ['Dinosaur'],
    supertypes: [],
    rules_text: 'Trample',
    keywords: ['Trample'],
    power: '6',
    toughness: '6',
    rarity: 'common',
    tier: 1,
  },
  // Artifacts & Multicolor
  {
    id: 'LEA-269',
    name: 'Sol Ring',
    set_code: 'LEA',
    collector_number: '269',
    mana_cost: '{1}',
    cmc: 1,
    colors: [],
    card_types: ['Artifact'],
    subtypes: [],
    supertypes: [],
    rules_text: '{T}: Add {C}{C}.',
    keywords: [],
    rarity: 'uncommon',
    tier: 1,
  },
  {
    id: 'RAV-215',
    name: 'Lightning Helix',
    set_code: 'RAV',
    collector_number: '215',
    mana_cost: '{R}{W}',
    cmc: 2,
    colors: ['R', 'W'],
    card_types: ['Instant'],
    subtypes: [],
    supertypes: [],
    rules_text: 'Lightning Helix deals 3 damage to any target and you gain 3 life.',
    keywords: [],
    rarity: 'uncommon',
    tier: 2,
  },
  {
    id: 'ALA-188',
    name: 'Bloodbraid Elf',
    set_code: 'ALA',
    collector_number: '188',
    mana_cost: '{2}{R}{G}',
    cmc: 4,
    colors: ['R', 'G'],
    card_types: ['Creature'],
    subtypes: ['Elf', 'Berserker'],
    supertypes: [],
    rules_text: 'Haste, cascade',
    keywords: ['Haste', 'Cascade'],
    power: '3',
    toughness: '2',
    rarity: 'uncommon',
    tier: 3,
  },
  {
    id: 'WWK-31',
    name: 'Jace, the Mind Sculptor',
    set_code: 'WWK',
    collector_number: '31',
    mana_cost: '{2}{U}{U}',
    cmc: 4,
    colors: ['U'],
    card_types: ['Planeswalker'],
    subtypes: ['Jace'],
    supertypes: ['Legendary'],
    rules_text: '+2: Look at top card of target player\'s library. 0: Draw three cards, put two back. -1: Return target creature to owner\'s hand.',
    keywords: [],
    loyalty: '3',
    rarity: 'mythic',
    tier: 3,
  },
];

export const DEMO_PRESET_DECKS: DeckList[] = [
  {
    name: 'Gruul Stompy & Burn',
    format: 'modern',
    mainboard: [
      { name: 'Mountain', quantity: 10 },
      { name: 'Forest', quantity: 10 },
      { name: 'Stomping Ground', quantity: 4 },
      { name: 'Llanowar Elves', quantity: 4 },
      { name: 'Goblin Guide', quantity: 4 },
      { name: 'Monastery Swiftspear', quantity: 4 },
      { name: 'Grizzly Bears', quantity: 4 },
      { name: 'Lightning Bolt', quantity: 4 },
      { name: 'Giant Growth', quantity: 4 },
      { name: 'Lightning Strike', quantity: 4 },
      { name: 'Bloodbraid Elf', quantity: 4 },
      { name: 'Shivan Dragon', quantity: 2 },
      { name: 'Colossal Dreadmaw', quantity: 2 },
    ],
    sideboard: [
      { name: 'Fireball', quantity: 2 },
      { name: 'Leatherback Baloth', quantity: 2 },
    ],
  },
  {
    name: 'Azorius Control',
    format: 'modern',
    mainboard: [
      { name: 'Plains', quantity: 12 },
      { name: 'Island', quantity: 12 },
      { name: 'Opt', quantity: 4 },
      { name: 'Brainstorm', quantity: 4 },
      { name: 'Swords to Plowshares', quantity: 4 },
      { name: 'Counterspell', quantity: 4 },
      { name: 'Squadron Hawk', quantity: 4 },
      { name: 'Divination', quantity: 4 },
      { name: 'Wrath of God', quantity: 4 },
      { name: 'Serra Angel', quantity: 4 },
      { name: 'Baneslayer Angel', quantity: 2 },
      { name: 'Air Elemental', quantity: 2 },
    ],
    sideboard: [
      { name: 'Savannah Lions', quantity: 3 },
      { name: 'Snapcaster Mage', quantity: 2 },
    ],
  },
  {
    name: 'Boros Aggro',
    format: 'standard',
    mainboard: [
      { name: 'Plains', quantity: 11 },
      { name: 'Mountain', quantity: 11 },
      { name: 'Savannah Lions', quantity: 4 },
      { name: 'Goblin Guide', quantity: 4 },
      { name: 'Monastery Swiftspear', quantity: 4 },
      { name: 'Lightning Bolt', quantity: 4 },
      { name: 'Lightning Helix', quantity: 4 },
      { name: 'Lightning Strike', quantity: 4 },
      { name: 'Swords to Plowshares', quantity: 4 },
      { name: 'Squadron Hawk', quantity: 4 },
      { name: 'Serra Angel', quantity: 4 },
      { name: 'Sol Ring', quantity: 2 },
    ],
    sideboard: [
      { name: 'Wrath of God', quantity: 2 },
      { name: 'Shivan Dragon', quantity: 2 },
    ],
  },
];

export function findDemoCard(name: string): CardCatalogEntry | undefined {
  const lower = name.trim().toLowerCase();
  return DEMO_CARDS.find((c) => c.name.toLowerCase() === lower);
}

export function validateDeckLocally(
  format: DeckFormat,
  deck: DeckList
): {
  valid: boolean;
  format: DeckFormat;
  mainboard_count: number;
  sideboard_count: number;
  errors: { kind: string; card_name?: string; message: string }[];
} {
  const fmt =
    DEMO_FORMATS.find((f) => f.id === format) ?? DEMO_FORMATS[0];
  const mainCount = deck.mainboard.reduce((sum, e) => sum + e.quantity, 0);
  const sideCount = deck.sideboard.reduce((sum, e) => sum + e.quantity, 0);
  const errors: { kind: string; card_name?: string; message: string }[] = [];

  if (mainCount < fmt.min_deck_size) {
    errors.push({
      kind: 'deck_size',
      message: `${fmt.name} requires at least ${fmt.min_deck_size} mainboard cards (currently ${mainCount}).`,
    });
  }
  if (format === 'commander' && mainCount > 100) {
    errors.push({
      kind: 'deck_size',
      message: `Commander decks must contain exactly 100 cards (currently ${mainCount}).`,
    });
  }
  if (sideCount > 15 && format !== 'freeform' && format !== 'limited') {
    errors.push({
      kind: 'sideboard_size',
      message: `Sideboard may contain at most 15 cards (currently ${sideCount}).`,
    });
  }

  const combined = new Map<string, number>();
  for (const entry of [...deck.mainboard, ...deck.sideboard]) {
    combined.set(entry.name, (combined.get(entry.name) ?? 0) + entry.quantity);
  }
  const basicLands = new Set(['Plains', 'Island', 'Swamp', 'Mountain', 'Forest', 'Wastes']);
  for (const [name, qty] of combined.entries()) {
    if (!basicLands.has(name) && qty > fmt.max_copies) {
      errors.push({
        kind: 'copy_limit',
        card_name: name,
        message: `${name} has ${qty} copies; ${fmt.name} allows at most ${fmt.max_copies}.`,
      });
    }
  }

  return {
    valid: errors.length === 0,
    format,
    mainboard_count: mainCount,
    sideboard_count: sideCount,
    errors,
  };
}

export function parseDeckText(
  text: string,
  fallbackName = 'Imported Deck',
  format: DeckFormat = 'modern'
): { deck: DeckList; warnings: string[] } {
  const lines = text.split(/\r?\n/);
  const mainboard: { name: string; quantity: number }[] = [];
  const sideboard: { name: string; quantity: number }[] = [];
  const warnings: string[] = [];
  let inSideboard = false;
  let deckName = fallbackName;

  for (const raw of lines) {
    const line = raw.trim();
    if (!line) continue;
    if (line.startsWith('//')) {
      const maybeName = line.replace(/^\/\/\s*/, '').trim();
      if (maybeName && deckName === fallbackName) deckName = maybeName;
      continue;
    }
    if (/^sideboard:?$/i.test(line)) {
      inSideboard = true;
      continue;
    }
    if (/^(deck|mainboard):?$/i.test(line)) {
      inSideboard = false;
      continue;
    }
    const sbPrefix = /^SB:\s*/i.test(line);
    const cleaned = line.replace(/^SB:\s*/i, '');
    const match = cleaned.match(/^(\d+)x?\s+(.+?)(?:\s+\([A-Z0-9]+\)\s*\d*)?$/i);
    if (!match) {
      warnings.push(`Could not parse line: "${line}"`);
      continue;
    }
    const qty = Number(match[1]);
    const name = match[2].trim();
    const target = sbPrefix || inSideboard ? sideboard : mainboard;
    const existing = target.find((e) => e.name.toLowerCase() === name.toLowerCase());
    if (existing) {
      existing.quantity += qty;
    } else {
      target.push({ name, quantity: qty });
    }
  }

  return {
    deck: {
      name: deckName,
      format,
      mainboard,
      sideboard,
    },
    warnings,
  };
}

export function formatDeckText(deck: DeckList): string {
  const lines: string[] = [`// ${deck.name} (${deck.format})`];
  for (const entry of deck.mainboard) {
    lines.push(`${entry.quantity} ${entry.name}`);
  }
  if (deck.sideboard.length > 0) {
    lines.push('');
    lines.push('Sideboard');
    for (const entry of deck.sideboard) {
      lines.push(`${entry.quantity} ${entry.name}`);
    }
  }
  return lines.join('\n');
}
