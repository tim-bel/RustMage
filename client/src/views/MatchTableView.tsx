import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import {
  Bot,
  ChevronsRight,
  Crown,
  Eye,
  FastForward,
  Flag,
  Heart,
  Layers,
  Maximize2,
  MessageSquare,
  Minimize2,
  Send,
  Shield,
  SkipForward,
  Skull,
  Sparkles,
  Swords,
  XCircle,
} from 'lucide-react';
import type {
  CardView,
  ChatMessagePayload,
  GameView,
  LegalActionHint,
  ManaColor,
  PermanentView,
  PlayerAction,
  PlayerView,
  StackObjectView,
} from '../protocol/types';
import { CardArtwork } from '../components/CardArtwork';
import { CardTile, decodeHtmlEntities, shouldShowPT } from '../components/CardTile';
import { ManaCostPips, ManaPoolBar } from '../components/ManaSymbols';
import { ModalDialog } from '../components/ModalDialog';

const PHASE_STEPS: { label: string; keys: string[] }[] = [
  { label: 'Untap', keys: ['untap'] },
  { label: 'Upkeep', keys: ['upkeep'] },
  { label: 'Draw', keys: ['draw'] },
  { label: 'Main 1', keys: ['main1', 'main_1', 'precombat_main'] },
  { label: 'Begin Combat', keys: ['begin_combat', 'beginning_of_combat'] },
  { label: 'Declare Attackers', keys: ['declare_attackers'] },
  { label: 'Declare Blockers', keys: ['declare_blockers'] },
  { label: 'Combat Damage', keys: ['first_strike_damage', 'combat_damage'] },
  { label: 'End Combat', keys: ['end_combat', 'end_of_combat'] },
  { label: 'Main 2', keys: ['main2', 'main_2', 'postcombat_main'] },
  { label: 'End Step', keys: ['end_step', 'end'] },
  { label: 'Cleanup', keys: ['cleanup'] },
];

function normalizeStepKey(raw: string): string {
  return raw.trim().toLowerCase().replace(/[\s-]+/g, '_');
}

type AutoPassMode = 'until_end_of_turn' | 'until_my_turn';

interface AutoPassState {
  mode: AutoPassMode;
  gameId: string;
  startTurn: number;
  lastStackLen: number;
}

interface MatchTableViewProps {
  game: GameView | null;
  chatMessages: ChatMessagePayload[];
  onAction: (action: PlayerAction) => void;
  onSendChat: (text: string) => void;
  onQuickStartDemo: () => void;
  onGoToLobby: () => void;
  onLeaveSpectate: () => void;
  onViewReplay: () => void;
}

export function MatchTableView({
  game,
  chatMessages,
  onAction,
  onSendChat,
  onQuickStartDemo,
  onGoToLobby,
  onLeaveSpectate,
  onViewReplay,
}: MatchTableViewProps) {
  const [inspected, setInspected] = useState<
    CardView | PermanentView | StackObjectView | null
  >(null);
  const [sidebarTab, setSidebarTab] = useState<'log' | 'chat'>('log');
  const [chatInput, setChatInput] = useState('');

  // Modal state
  const [zoneModal, setZoneModal] = useState<{
    title: string;
    cards: CardView[];
  } | null>(null);
  const [concedeOpen, setConcedeOpen] = useState(false);

  // Interactive selection state
  const [pendingCast, setPendingCast] = useState<CardView | null>(null);
  const [pendingAbility, setPendingAbility] = useState<{
    object_id: string;
    ability_index: number;
    label: string;
  } | null>(null);
  const [pendingObjectMenu, setPendingObjectMenu] = useState<{
    object_id: string;
    name: string;
    hints: LegalActionHint[];
  } | null>(null);
  const [selectedAttackers, setSelectedAttackers] = useState<string[]>([]);
  const [selectedDefenderId, setSelectedDefenderId] = useState<string | null>(null);
  const [selectedBlocker, setSelectedBlocker] = useState<string | null>(null);
  const [blockAssignments, setBlockAssignments] = useState<
    { blocker_id: string; attacker_id: string }[]
  >([]);
  const [selectedChoiceIds, setSelectedChoiceIds] = useState<string[]>([]);
  const [mulliganBottoms, setMulliganBottoms] = useState<string[]>([]);
  const [chosenNumber, setChosenNumber] = useState<number>(0);
  const [expandedPlayerId, setExpandedPlayerId] = useState<string | null>(null);
  const [autoPass, setAutoPass] = useState<AutoPassState | null>(null);
  const lastAutoPassedChoiceIdRef = useRef<string | null>(null);

  const { seatedViewer, viewer, opponents } = useMemo(() => {
    if (!game) {
      return {
        seatedViewer: null as PlayerView | null,
        viewer: null as PlayerView | null,
        opponents: [] as PlayerView[],
      };
    }
    const seated = game.viewer_player_id
      ? game.players.find((p) => p.player_id === game.viewer_player_id) ?? null
      : null;
    const v = seated ?? game.players[0] ?? null;
    const opps = game.players.filter((p) => p.player_id !== v?.player_id);
    return { seatedViewer: seated, viewer: v, opponents: opps };
  }, [game]);

  const startAutoPass = useCallback(
    (mode: AutoPassMode) => {
      if (!game || game.game_over) return;
      if (game.pending_choice && game.pending_choice.type !== 'priority') return;
      setPendingCast(null);
      setPendingAbility(null);
      setPendingObjectMenu(null);
      lastAutoPassedChoiceIdRef.current = null;
      setAutoPass((prev) =>
        prev?.mode === mode
          ? null
          : {
              mode,
              gameId: game.game_id,
              startTurn: game.turn_number,
              lastStackLen: game.stack.length,
            }
      );
    },
    [game]
  );

  // Reset transient selections whenever choice_id changes
  const activeChoiceId = game?.pending_choice?.choice_id ?? null;
  useEffect(() => {
    setPendingCast(null);
    setPendingAbility(null);
    setPendingObjectMenu(null);
    setSelectedAttackers([]);
    setSelectedDefenderId(
      game?.pending_choice?.type === 'declare_attackers'
        ? game.pending_choice.valid_defender_ids[0] ?? null
        : null
    );
    setSelectedBlocker(null);
    setBlockAssignments([]);
    setSelectedChoiceIds([]);
    setMulliganBottoms([]);
    if (game?.pending_choice?.type === 'choose_number') {
      setChosenNumber(game.pending_choice.min);
    }
  }, [activeChoiceId, game?.pending_choice]);

  // Clear auto-pass & expanded quadrant when game ends or changes
  useEffect(() => {
    if (!game || game.game_over) {
      setAutoPass(null);
      lastAutoPassedChoiceIdRef.current = null;
    }
  }, [game?.game_id, game?.game_over]);

  useEffect(() => {
    setExpandedPlayerId(null);
  }, [game?.game_id]);

  // Auto-pass driver (F4: until end of turn, F6: until my next turn)
  useEffect(() => {
    if (!autoPass || !game || !viewer) return;

    if (game.game_over || game.game_id !== autoPass.gameId) {
      setAutoPass(null);
      return;
    }

    const myPlayerId = viewer.player_id;
    const normalizedStep = normalizeStepKey(game.step);
    const pendingChoice = game.pending_choice ?? null;

    // Never auto-skip non-priority choices (mulligan, attackers, blockers, targets, etc.)
    if (pendingChoice && pendingChoice.type !== 'priority') {
      setAutoPass(null);
      return;
    }

    if (autoPass.mode === 'until_end_of_turn') {
      const stackGrew = game.stack.length > autoPass.lastStackLen;
      const opponentAddedToStack =
        stackGrew &&
        game.stack
          .slice(autoPass.lastStackLen)
          .some((item) => item.controller_id !== myPlayerId);

      if (
        game.turn_number !== autoPass.startTurn ||
        normalizedStep === 'end_step' ||
        opponentAddedToStack
      ) {
        setAutoPass(null);
        return;
      }

      // Track stack shrinking so a subsequent opponent cast is still detected
      if (game.stack.length < autoPass.lastStackLen) {
        setAutoPass((prev) =>
          prev ? { ...prev, lastStackLen: game.stack.length } : null
        );
      }
    } else if (autoPass.mode === 'until_my_turn') {
      if (
        game.active_player_id === myPlayerId &&
        game.turn_number > autoPass.startTurn
      ) {
        setAutoPass(null);
        return;
      }
    }

    if (
      pendingChoice?.type === 'priority' &&
      lastAutoPassedChoiceIdRef.current !== pendingChoice.choice_id
    ) {
      const choiceId = pendingChoice.choice_id;
      const timer = window.setTimeout(() => {
        lastAutoPassedChoiceIdRef.current = choiceId;
        onAction({ type: 'pass_priority' });
      }, 60);
      return () => window.clearTimeout(timer);
    }
  }, [autoPass, game, viewer, onAction]);

  // XMage keyboard shortcuts: F2/Space (pass), F4 (until end of turn), F6 (until my turn), Esc (cancel)
  useEffect(() => {
    if (!game || game.game_over) return;
    const onKeyDown = (e: KeyboardEvent) => {
      if (concedeOpen || zoneModal !== null) return;
      const target = e.target as HTMLElement | null;
      if (
        target &&
        (target.tagName === 'INPUT' ||
          target.tagName === 'TEXTAREA' ||
          target.tagName === 'SELECT' ||
          target.isContentEditable)
      ) {
        return;
      }

      if (e.key === 'Escape') {
        if (autoPass) {
          e.preventDefault();
          setAutoPass(null);
        } else if (pendingCast || pendingAbility || pendingObjectMenu) {
          e.preventDefault();
          setPendingCast(null);
          setPendingAbility(null);
          setPendingObjectMenu(null);
        }
        return;
      }

      if (pendingCast || pendingAbility || pendingObjectMenu) return;

      if (e.key === 'F4') {
        e.preventDefault();
        startAutoPass('until_end_of_turn');
        return;
      }

      if (e.key === 'F6') {
        e.preventDefault();
        startAutoPass('until_my_turn');
        return;
      }

      if (
        (e.key === 'F2' || e.key === ' ') &&
        game.pending_choice?.type === 'priority'
      ) {
        e.preventDefault();
        setAutoPass(null);
        onAction({ type: 'pass_priority' });
      }
    };
    window.addEventListener('keydown', onKeyDown);
    return () => window.removeEventListener('keydown', onKeyDown);
  }, [
    game,
    onAction,
    autoPass,
    startAutoPass,
    pendingCast,
    pendingAbility,
    pendingObjectMenu,
    concedeOpen,
    zoneModal,
  ]);

  const legalActionMap = useMemo(() => {
    const map = new Map<string, LegalActionHint[]>();
    if (game?.pending_choice?.type === 'priority') {
      for (const hint of game.pending_choice.legal_actions) {
        if (hint.object_id) {
          const existing = map.get(hint.object_id);
          if (existing) existing.push(hint);
          else map.set(hint.object_id, [hint]);
        }
      }
    }
    return map;
  }, [game?.pending_choice]);

  if (!game || !viewer) {
    return (
      <div className="page-container" style={{ justifyContent: 'center', alignItems: 'center' }}>
        <div className="panel" style={{ maxWidth: 520, width: '100%' }}>
          <div className="panel-header">
            <h2 className="panel-title">
              <Swords size={17} />
              No Active Match
            </h2>
          </div>
          <div className="panel-body form-grid">
            <p className="muted" style={{ margin: 0 }}>
              Join or create a table in the Lobby, or launch an instant interactive match against RustBot to play right here.
            </p>
            <div className="flex-row">
              <button type="button" className="btn btn-primary" onClick={onQuickStartDemo}>
                <Bot size={15} />
                Quick Match vs AI
              </button>
              <button type="button" className="btn" onClick={onGoToLobby}>
                Open Lobby
              </button>
            </div>
          </div>
        </div>
      </div>
    );
  }

  const primaryOpponent = opponents[0] ?? null;
  const choice = game.pending_choice ?? null;
  const isMultiplayer = game.players.length > 2;
  const isSpectating = seatedViewer === null;
  const gridPlayers = isMultiplayer
    ? seatedViewer
      ? [...opponents, seatedViewer]
      : game.players
    : [];

  const isTargetableId = (id: string): boolean => {
    if (pendingCast || pendingAbility) return true;
    if (choice?.type === 'choose_targets') {
      return choice.valid_target_ids.includes(id);
    }
    if (choice?.type === 'choose_objects') {
      return choice.candidate_ids.includes(id);
    }
    return false;
  };

  const isValidDefenderId = (playerId: string): boolean =>
    choice?.type === 'declare_attackers' &&
    choice.valid_defender_ids.includes(playerId);

  const handlePlayerHeaderClick = (playerId: string) => {
    if (handleTargetClick(playerId)) return;
    if (isValidDefenderId(playerId)) {
      setSelectedDefenderId(playerId);
    }
  };

  const handleTargetClick = (targetId: string): boolean => {
    if (pendingCast) {
      onAction({
        type: 'cast_spell',
        object_id: pendingCast.object_id,
        targets: [targetId],
      });
      setPendingCast(null);
      return true;
    }
    if (pendingAbility) {
      onAction({
        type: 'activate_ability',
        object_id: pendingAbility.object_id,
        ability_index: pendingAbility.ability_index,
        targets: [targetId],
      });
      setPendingAbility(null);
      return true;
    }
    if (choice?.type === 'choose_targets' && choice.valid_target_ids.includes(targetId)) {
      setSelectedChoiceIds((prev) => {
        if (prev.includes(targetId)) return prev.filter((x) => x !== targetId);
        if (prev.length >= choice.max) return [...prev.slice(1), targetId];
        return [...prev, targetId];
      });
      return true;
    }
    if (choice?.type === 'choose_objects' && choice.candidate_ids.includes(targetId)) {
      setSelectedChoiceIds((prev) => {
        if (prev.includes(targetId)) return prev.filter((x) => x !== targetId);
        if (prev.length >= choice.max) return [...prev.slice(1), targetId];
        return [...prev, targetId];
      });
      return true;
    }
    return false;
  };

  const executePermanentHint = (objectId: string, hint: LegalActionHint) => {
    setAutoPass(null);
    setPendingObjectMenu(null);
    if (hint.kind === 'tap_for_mana') {
      onAction({ type: 'tap_for_mana', object_id: objectId });
    } else if (hint.kind === 'activate_ability') {
      const abilityIndex = hint.ability_index ?? 0;
      if (hint.requires_target) {
        setPendingAbility({
          object_id: objectId,
          ability_index: abilityIndex,
          label: hint.label,
        });
      } else {
        onAction({
          type: 'activate_ability',
          object_id: objectId,
          ability_index: abilityIndex,
          targets: [],
        });
      }
    }
  };

  const handleHandCardClick = (card: CardView) => {
    setInspected(card);

    if (choice?.type === 'mulligan' && choice.cards_to_bottom > 0) {
      setMulliganBottoms((prev) =>
        prev.includes(card.object_id)
          ? prev.filter((id) => id !== card.object_id)
          : prev.length < choice.cards_to_bottom
          ? [...prev, card.object_id]
          : prev
      );
      return;
    }

    if (handleTargetClick(card.object_id)) return;

    const hints = legalActionMap.get(card.object_id);
    const hint = hints?.[0];
    if (!hint) return;

    setAutoPass(null);
    if (hint.kind === 'play_land') {
      onAction({ type: 'play_land', object_id: card.object_id });
    } else if (hint.kind === 'cast_spell') {
      if (hint.requires_target) {
        setPendingCast(card);
      } else {
        onAction({ type: 'cast_spell', object_id: card.object_id, targets: [] });
      }
    }
  };

  const handleOwnPermanentClick = (perm: PermanentView) => {
    setInspected(perm);
    if (handleTargetClick(perm.object_id)) return;

    if (
      choice?.type === 'declare_attackers' &&
      choice.eligible_attacker_ids.includes(perm.object_id)
    ) {
      setSelectedAttackers((prev) =>
        prev.includes(perm.object_id)
          ? prev.filter((id) => id !== perm.object_id)
          : [...prev, perm.object_id]
      );
      return;
    }

    if (
      choice?.type === 'declare_blockers' &&
      choice.eligible_blocker_ids.includes(perm.object_id)
    ) {
      setSelectedBlocker((prev) => (prev === perm.object_id ? null : perm.object_id));
      return;
    }

    const hints = (legalActionMap.get(perm.object_id) ?? []).filter(
      (h) => h.kind === 'tap_for_mana' || h.kind === 'activate_ability'
    );
    if (hints.length === 1) {
      executePermanentHint(perm.object_id, hints[0]);
    } else if (hints.length > 1) {
      setPendingObjectMenu({
        object_id: perm.object_id,
        name: perm.name,
        hints,
      });
    }
  };

  const handleOppPermanentClick = (perm: PermanentView) => {
    setInspected(perm);
    if (handleTargetClick(perm.object_id)) return;

    if (
      choice?.type === 'declare_blockers' &&
      selectedBlocker &&
      choice.attacker_ids.includes(perm.object_id)
    ) {
      setBlockAssignments((prev) => [
        ...prev.filter((b) => b.blocker_id !== selectedBlocker),
        { blocker_id: selectedBlocker, attacker_id: perm.object_id },
      ]);
      setSelectedBlocker(null);
    }
  };

  const splitBattlefield = (perms: PermanentView[]) => {
    const lands = perms.filter((p) => p.card_types.includes('Land'));
    const nonLands = perms.filter((p) => !p.card_types.includes('Land'));
    return { lands, nonLands };
  };

  const oppSplit = splitBattlefield(primaryOpponent?.battlefield ?? []);
  const mySplit = splitBattlefield(viewer.battlefield);

  const renderStackOverlay = () =>
    game.stack.length > 0 ? (
      <div className="stack-overlay" aria-label="The Stack">
        <div className="flex-row" style={{ justifyContent: 'space-between', marginBottom: 6 }}>
          <strong style={{ color: 'var(--accent-hover)', display: 'inline-flex', alignItems: 'center', gap: 6 }}>
            <Sparkles size={15} />
            The Stack ({game.stack.length}) — Top Resolves First
          </strong>
          <span className="muted" style={{ fontSize: '0.76rem' }}>
            Pass priority to resolve top item
          </span>
        </div>
        <div className="flex-row" style={{ gap: '0.5rem' }}>
          {[...game.stack].reverse().map((item, idx) => (
            <button
              key={item.object_id}
              type="button"
              className="btn btn-sm"
              style={{
                borderColor: idx === 0 ? 'var(--accent)' : 'var(--border-strong)',
                background: 'var(--bg-elevated)',
              }}
              onMouseEnter={() => setInspected(item)}
              onFocus={() => setInspected(item)}
              onClick={() => {
                setInspected(item);
                handleTargetClick(item.object_id);
              }}
            >
              <CardArtwork name={item.name} variant="stack" eager />
              <span className="badge badge-accent">#{game.stack.length - idx}</span>
              <span>{item.name}</span>
              <ManaCostPips cost={item.mana_cost} />
              {item.targets.length > 0 ? (
                <span className="muted" style={{ fontSize: '0.72rem' }}>
                  → {item.targets.length} target(s)
                </span>
              ) : null}
            </button>
          ))}
        </div>
      </div>
    ) : null;

  const renderPermanentTile = (perm: PermanentView, isOwnerViewer: boolean) => {
    if (!isOwnerViewer) {
      return (
        <CardTile
          key={perm.object_id}
          card={perm}
          compact
          eagerArt
          targetable={
            isTargetableId(perm.object_id) ||
            (choice?.type === 'declare_blockers' &&
              Boolean(selectedBlocker) &&
              choice.attacker_ids.includes(perm.object_id))
          }
          selected={selectedChoiceIds.includes(perm.object_id)}
          onClick={() => handleOppPermanentClick(perm)}
          onInspect={() => setInspected(perm)}
        />
      );
    }

    const isEligibleAtk =
      choice?.type === 'declare_attackers' &&
      choice.eligible_attacker_ids.includes(perm.object_id);
    const isEligibleBlk =
      choice?.type === 'declare_blockers' &&
      choice.eligible_blocker_ids.includes(perm.object_id);
    const hints = legalActionMap.get(perm.object_id) ?? [];
    const primaryHint = hints[0];
    const permActionLabel = selectedAttackers.includes(perm.object_id)
      ? 'Attacking'
      : selectedBlocker === perm.object_id
      ? 'Pick Attacker'
      : hints.length > 1
      ? 'Actions'
      : primaryHint?.kind === 'tap_for_mana'
      ? 'Tap Mana'
      : primaryHint?.kind === 'activate_ability'
      ? 'Activate'
      : undefined;

    return (
      <CardTile
        key={perm.object_id}
        card={perm}
        compact
        eagerArt
        playable={hints.length > 0 || isEligibleAtk || isEligibleBlk}
        targetable={isTargetableId(perm.object_id)}
        selected={
          selectedAttackers.includes(perm.object_id) ||
          selectedBlocker === perm.object_id ||
          blockAssignments.some((b) => b.blocker_id === perm.object_id) ||
          selectedChoiceIds.includes(perm.object_id) ||
          pendingObjectMenu?.object_id === perm.object_id ||
          pendingAbility?.object_id === perm.object_id
        }
        actionLabel={permActionLabel}
        onClick={() => handleOwnPermanentClick(perm)}
        onInspect={() => setInspected(perm)}
      />
    );
  };

  const handleChatSubmit = (e: React.FormEvent) => {
    e.preventDefault();
    const t = chatInput.trim();
    if (!t) return;
    onSendChat(t);
    setChatInput('');
  };

  return (
    <div className="match-shell">
      {/* Main Tabletop Column */}
      <div className="tabletop-column">
        {/* Phase & Turn Tracker */}
        <div className="phase-bar" aria-label="Turn and phase tracker">
          <span className="badge badge-accent mono">Turn {game.turn_number}</span>
          <span className="muted" style={{ fontSize: '0.78rem', whiteSpace: 'nowrap' }}>
            Active:{' '}
            <strong style={{ color: 'var(--text-primary)' }}>
              {game.players.find((p) => p.player_id === game.active_player_id)?.name ?? '—'}
            </strong>
          </span>
          <div className="flex-row" style={{ gap: '0.2rem', flexWrap: 'nowrap' }}>
            {PHASE_STEPS.map((st) => {
              const stepKey = normalizeStepKey(game.step);
              const phaseKey = normalizeStepKey(game.phase);
              const isCurrent =
                st.keys.includes(stepKey) ||
                st.keys.includes(phaseKey) ||
                st.label.toLowerCase() === game.step.toLowerCase();
              return (
                <span key={st.label} className={`step-pill ${isCurrent ? 'active' : ''}`}>
                  {st.label}
                </span>
              );
            })}
          </div>
        </div>

        {/* Opponent Strip (1v1 only) */}
        {!isMultiplayer && primaryOpponent ? (
          <div className="player-strip" aria-label="Opponent status">
            <div className="flex-row">
              <strong>{primaryOpponent.name}</strong>
              {primaryOpponent.is_ai ? <span className="badge badge-info">AI</span> : null}
              <button
                type="button"
                className={`life-badge ${isTargetableId(primaryOpponent.player_id) ? 'targetable' : ''}`}
                onClick={() => handleTargetClick(primaryOpponent.player_id)}
                title={
                  isTargetableId(primaryOpponent.player_id)
                    ? `Click to target ${primaryOpponent.name}`
                    : `${primaryOpponent.name}'s life total`
                }
              >
                <Heart size={15} />
                {primaryOpponent.life}
              </button>
              {primaryOpponent.poison > 0 ? (
                <span className="badge badge-danger">Poison {primaryOpponent.poison}</span>
              ) : null}
              <ManaPoolBar pool={primaryOpponent.mana_pool} />
            </div>

            <div className="flex-row">
              {/* Redacted Opponent Hand Backs */}
              <div
                className="flex-row"
                style={{ gap: '3px' }}
                title={`${primaryOpponent.name} has ${primaryOpponent.hand_count} hidden card(s) in hand`}
              >
                {Array.from({ length: Math.min(7, primaryOpponent.hand_count) }).map((_, i) => (
                  <div key={i} className="card-back" aria-hidden="true" />
                ))}
                <span className="zone-chip">Hand: {primaryOpponent.hand_count}</span>
              </div>
              <span className="zone-chip">
                <Layers size={13} /> Lib: {primaryOpponent.library_count}
              </span>
              <button
                type="button"
                className="zone-chip"
                onClick={() =>
                  setZoneModal({
                    title: `${primaryOpponent.name}'s Graveyard (${primaryOpponent.graveyard.length})`,
                    cards: primaryOpponent.graveyard,
                  })
                }
              >
                <Skull size={13} /> GY: {primaryOpponent.graveyard.length}
              </button>
              <button
                type="button"
                className="zone-chip"
                onClick={() =>
                  setZoneModal({
                    title: `${primaryOpponent.name}'s Exile (${primaryOpponent.exile.length})`,
                    cards: primaryOpponent.exile,
                  })
                }
              >
                Exile: {primaryOpponent.exile.length}
              </button>
            </div>
          </div>
        ) : null}

        {/* Battlefield Area: 2x2 Commander/Multiplayer Grid (>2 players) vs 1v1 Split */}
        <div className="battlefield-area">
          {isMultiplayer ? (
            <>
              {renderStackOverlay()}
              <div
                className="commander-grid"
                aria-label={`${game.players.length}-player Commander tabletop grid`}
              >
                {gridPlayers.map((player) => {
                  const isViewerPlayer = seatedViewer?.player_id === player.player_id;
                  const isActiveTurn = game.active_player_id === player.player_id;
                  const hasPriority = game.priority_player_id === player.player_id;
                  const isExpanded = expandedPlayerId === player.player_id;
                  const isDefenderChoice = isValidDefenderId(player.player_id);
                  const isSelectedDefender =
                    isDefenderChoice && selectedDefenderId === player.player_id;
                  const headerTargetable =
                    isTargetableId(player.player_id) || isDefenderChoice;
                  const split = splitBattlefield(player.battlefield);

                  const quadClasses = [
                    'commander-quadrant',
                    isActiveTurn ? 'is-active-turn' : '',
                    isViewerPlayer ? 'is-viewer' : '',
                    isExpanded ? 'is-expanded' : '',
                    player.has_lost ? 'is-eliminated' : '',
                  ]
                    .filter(Boolean)
                    .join(' ');

                  return (
                    <section
                      key={player.player_id}
                      className={quadClasses}
                      aria-label={`${player.name}'s board`}
                    >
                      <div
                        className={`commander-quadrant-header ${
                          headerTargetable ? 'is-targetable' : ''
                        }`}
                      >
                        <div className="flex-row" style={{ gap: '0.35rem' }}>
                          <strong style={{ fontSize: '0.88rem' }}>{player.name}</strong>
                          {isViewerPlayer ? (
                            <span className="badge badge-info">You</span>
                          ) : null}
                          {player.is_ai ? <span className="badge">AI</span> : null}
                          {isActiveTurn ? (
                            <span className="badge badge-accent">Active</span>
                          ) : null}
                          {hasPriority && !game.game_over ? (
                            <span className="badge badge-success">Priority</span>
                          ) : null}
                          {isSelectedDefender ? (
                            <span className="badge badge-danger">Defending</span>
                          ) : null}
                          {player.has_lost ? (
                            <span className="badge badge-danger">Eliminated</span>
                          ) : null}
                        </div>

                        <div className="flex-row" style={{ gap: '0.35rem' }}>
                          <button
                            type="button"
                            className={`life-badge ${headerTargetable ? 'targetable' : ''}`}
                            style={{ fontSize: '0.92rem', padding: '0.16rem 0.5rem' }}
                            onClick={() => handlePlayerHeaderClick(player.player_id)}
                            title={
                              isDefenderChoice
                                ? `Click to attack ${player.name}`
                                : isTargetableId(player.player_id)
                                ? `Click to target ${player.name}`
                                : `${player.name}'s life total`
                            }
                          >
                            <Heart size={13} />
                            {player.life}
                          </button>
                          {player.poison > 0 ? (
                            <span className="badge badge-danger">
                              Poison {player.poison}
                            </span>
                          ) : null}
                          <span className="zone-chip" style={{ padding: '0.16rem 0.42rem' }}>
                            Hand: {player.hand_count}
                          </span>
                          <span className="zone-chip" style={{ padding: '0.16rem 0.42rem' }}>
                            <Layers size={12} /> {player.library_count}
                          </span>
                          <button
                            type="button"
                            className="zone-chip"
                            style={{ padding: '0.16rem 0.42rem' }}
                            onClick={() =>
                              setZoneModal({
                                title: `${player.name}'s Graveyard (${player.graveyard.length})`,
                                cards: player.graveyard,
                              })
                            }
                          >
                            <Skull size={12} /> GY ({player.graveyard.length})
                          </button>
                          <button
                            type="button"
                            className="zone-chip"
                            style={{ padding: '0.16rem 0.42rem' }}
                            onClick={() =>
                              setZoneModal({
                                title: `${player.name}'s Exile (${player.exile.length})`,
                                cards: player.exile,
                              })
                            }
                          >
                            Exile ({player.exile.length})
                          </button>
                          <button
                            type="button"
                            className="btn btn-ghost btn-sm"
                            style={{ padding: '0.2rem 0.35rem' }}
                            aria-pressed={isExpanded}
                            aria-label={
                              isExpanded
                                ? `Collapse ${player.name}'s board`
                                : `Expand ${player.name}'s board full width`
                            }
                            title={isExpanded ? 'Collapse to 2×2 grid' : 'Expand board full-width'}
                            onClick={() =>
                              setExpandedPlayerId((prev) =>
                                prev === player.player_id ? null : player.player_id
                              )
                            }
                          >
                            {isExpanded ? <Minimize2 size={14} /> : <Maximize2 size={14} />}
                          </button>
                        </div>
                      </div>

                      {/* Command Zone Strip (slim horizontal chips so both rows fit on 1080p) */}
                      {player.command.length > 0 ? (
                        <div className="commander-zone-strip" aria-label={`${player.name}'s Command Zone`}>
                          <span className="badge badge-accent" style={{ flexShrink: 0, fontSize: '0.64rem' }}>
                            <Crown size={11} />
                            Cmd
                          </span>
                          {player.command.map((cmd) => {
                            const cmdHint = isViewerPlayer
                              ? legalActionMap.get(cmd.object_id)?.[0]
                              : undefined;
                            return (
                              <button
                                key={cmd.object_id}
                                type="button"
                                className={`commander-cmd-chip ${
                                  cmdHint ? 'playable' : ''
                                } ${
                                  isTargetableId(cmd.object_id) ||
                                  pendingCast?.object_id === cmd.object_id
                                    ? 'targetable'
                                    : ''
                                }`}
                                onClick={() =>
                                  isViewerPlayer
                                    ? handleHandCardClick(cmd)
                                    : (setInspected(cmd), handleTargetClick(cmd.object_id))
                                }
                                onMouseEnter={() => setInspected(cmd)}
                                onFocus={() => setInspected(cmd)}
                                title={`${cmd.name}${cmd.rules_text ? `\n${decodeHtmlEntities(cmd.rules_text)}` : ''}`}
                              >
                                <CardArtwork
                                  name={cmd.name}
                                  setCode={cmd.set_code}
                                  variant="stack"
                                  eager
                                />
                                <span className="commander-cmd-name">{cmd.name}</span>
                                <ManaCostPips cost={cmd.mana_cost} compactDots />
                                {cmdHint?.kind === 'cast_spell' ? (
                                  <span className="badge badge-success" style={{ fontSize: '0.58rem' }}>
                                    Cast
                                  </span>
                                ) : null}
                              </button>
                            );
                          })}
                        </div>
                      ) : null}

                      {/* Quadrant Battlefield — 2 distinct compact horizontal-scroll rows */}
                      <div className="commander-bf-scroll">
                        {split.nonLands.length === 0 && split.lands.length === 0 ? (
                          <span className="muted" style={{ fontSize: '0.78rem' }}>
                            {player.has_lost ? 'Player eliminated.' : 'Battlefield is empty.'}
                          </span>
                        ) : (
                          <>
                            <div
                              className="commander-row commander-row-nonlands"
                              aria-label={`${player.name}'s non-land permanents`}
                            >
                              {split.nonLands.length > 0 ? (
                                split.nonLands.map((perm) =>
                                  renderPermanentTile(perm, isViewerPlayer)
                                )
                              ) : (
                                <span className="muted" style={{ fontSize: '0.72rem', alignSelf: 'center' }}>
                                  No non-lands
                                </span>
                              )}
                            </div>
                            <div
                              className="commander-row commander-row-lands"
                              aria-label={`${player.name}'s lands`}
                            >
                              {split.lands.length > 0 ? (
                                split.lands.map((perm) =>
                                  renderPermanentTile(perm, isViewerPlayer)
                                )
                              ) : (
                                <span className="muted" style={{ fontSize: '0.72rem', alignSelf: 'center' }}>
                                  No lands
                                </span>
                              )}
                            </div>
                          </>
                        )}
                      </div>
                    </section>
                  );
                })}
              </div>
            </>
          ) : (
            <>
              {/* 1v1 Opponent Battlefield */}
              <div className="bf-half" aria-label="Opponent battlefield">
                {oppSplit.lands.length > 0 ? (
                  <div className="bf-row">
                    {oppSplit.lands.map((perm) => renderPermanentTile(perm, false))}
                  </div>
                ) : null}
                <div className="bf-row">
                  {oppSplit.nonLands.length === 0 && oppSplit.lands.length === 0 ? (
                    <span className="muted" style={{ fontSize: '0.8rem' }}>
                      Opponent battlefield is empty
                    </span>
                  ) : (
                    oppSplit.nonLands.map((perm) => renderPermanentTile(perm, false))
                  )}
                </div>
              </div>

              {renderStackOverlay()}

              <hr className="bf-divider" />

              {/* 1v1 Viewer Battlefield */}
              <div className="bf-half" aria-label="Your battlefield">
                <div className="bf-row">
                  {mySplit.nonLands.map((perm) => renderPermanentTile(perm, true))}
                </div>
                <div className="bf-row">
                  {mySplit.lands.length === 0 && mySplit.nonLands.length === 0 ? (
                    <span className="muted" style={{ fontSize: '0.8rem' }}>
                      Play a land from your hand to start building your board.
                    </span>
                  ) : (
                    mySplit.lands.map((perm) => renderPermanentTile(perm, true))
                  )}
                </div>
              </div>
            </>
          )}
        </div>

        {/* Action & Feedback Bar (XMage FeedbackPanel equivalent) */}
        <div className="feedback-bar" aria-live="polite">
          <div>
            {game.game_over ? (
              <div className="flex-row">
                <strong style={{ color: 'var(--accent-hover)', fontSize: '1rem' }}>
                  Match Complete —{' '}
                  {game.winner_id === viewer.player_id
                    ? 'Victory!'
                    : game.winner_id
                    ? 'Defeat'
                    : 'Draw'}
                </strong>
              </div>
            ) : pendingCast ? (
              <div>
                <strong>Select a target for {pendingCast.name}</strong>{' '}
                <span className="muted">
                  (click opponent life total, a creature, or a spell on the stack)
                </span>
              </div>
            ) : pendingAbility ? (
              <div>
                <strong>Select a target for {pendingAbility.label}</strong>{' '}
                <span className="muted">
                  (click opponent life total, a permanent, or a spell on the stack)
                </span>
              </div>
            ) : pendingObjectMenu ? (
              <div>
                <strong>Choose ability on {pendingObjectMenu.name}</strong>
              </div>
            ) : choice?.type === 'mulligan' ? (
              <div>
                <strong>Opening Hand Mulligan #{choice.mulligan_count}</strong>{' '}
                <span className="muted">
                  {choice.cards_to_bottom > 0
                    ? `Select ${choice.cards_to_bottom} card(s) in hand to put on bottom (${mulliganBottoms.length}/${choice.cards_to_bottom} selected).`
                    : 'Keep your opening 7 cards or take a London mulligan.'}
                </span>
              </div>
            ) : choice?.type === 'declare_attackers' ? (
              <div>
                <strong>Declare Attackers</strong>{' '}
                <span className="muted">
                  Click your highlighted creatures ({selectedAttackers.length} selected).
                </span>
              </div>
            ) : choice?.type === 'declare_blockers' ? (
              <div>
                <strong>Declare Blockers</strong>{' '}
                <span className="muted">
                  {selectedBlocker
                    ? 'Now click an attacking opponent creature to block it.'
                    : `Click one of your untapped creatures, then an attacker (${blockAssignments.length} assigned).`}
                </span>
              </div>
            ) : choice?.type === 'choose_targets' || choice?.type === 'choose_objects' ? (
              <div>
                <strong>{choice.prompt}</strong>{' '}
                <span className="muted">
                  ({selectedChoiceIds.length}/{choice.min}–{choice.max} selected)
                </span>
              </div>
            ) : choice?.type === 'choose_yes_no' ||
              choice?.type === 'choose_option' ||
              choice?.type === 'choose_color' ||
              choice?.type === 'choose_number' ? (
              <strong>{choice.prompt}</strong>
            ) : choice?.type === 'priority' ? (
              <div className="flex-row" style={{ gap: '0.5rem' }}>
                <strong>Your Priority</strong>
                {autoPass ? (
                  <span className="badge badge-accent">
                    Auto-Passing:{' '}
                    {autoPass.mode === 'until_end_of_turn'
                      ? 'Until End of Turn (F4)'
                      : 'Until My Next Turn (F6)'}
                  </span>
                ) : (
                  <span className="muted">
                    Play a land, tap lands, cast glowing spells, or pass priority (F2 / F4 / F6).
                  </span>
                )}
              </div>
            ) : isSpectating ? (
              <div className="flex-row" style={{ gap: '0.5rem' }}>
                <span className="badge badge-info">
                  <Eye size={13} />
                  Spectating {game.players.length}-Player Match
                </span>
                <span className="muted">
                  Turn {game.turn_number} · Active:{' '}
                  <strong style={{ color: 'var(--text-primary)' }}>
                    {game.players.find((p) => p.player_id === game.active_player_id)?.name ?? '—'}
                  </strong>
                  {' · '}Click any player&apos;s expand button to focus their board.
                </span>
              </div>
            ) : (
              <div className="flex-row" style={{ gap: '0.5rem' }}>
                <span className="muted">Waiting for opponent...</span>
                {autoPass ? (
                  <span className="badge badge-accent">
                    Auto-Passing:{' '}
                    {autoPass.mode === 'until_end_of_turn'
                      ? 'Until End of Turn (F4)'
                      : 'Until My Next Turn (F6)'}
                  </span>
                ) : null}
              </div>
            )}
          </div>

          <div className="flex-row">
            {game.game_over ? (
              <>
                <button type="button" className="btn" onClick={onViewReplay}>
                  Inspect Replay
                </button>
                <button type="button" className="btn btn-primary" onClick={onQuickStartDemo}>
                  Play Again
                </button>
              </>
            ) : pendingCast ? (
              <button type="button" className="btn" onClick={() => setPendingCast(null)}>
                Cancel Cast
              </button>
            ) : pendingAbility ? (
              <button type="button" className="btn" onClick={() => setPendingAbility(null)}>
                Cancel Ability
              </button>
            ) : pendingObjectMenu ? (
              <>
                {pendingObjectMenu.hints.map((h, i) => (
                  <button
                    key={`${h.kind}-${h.ability_index ?? i}`}
                    type="button"
                    className="btn btn-primary btn-sm"
                    onClick={() => executePermanentHint(pendingObjectMenu.object_id, h)}
                  >
                    {h.label}
                  </button>
                ))}
                <button
                  type="button"
                  className="btn btn-sm"
                  onClick={() => setPendingObjectMenu(null)}
                >
                  Cancel
                </button>
              </>
            ) : choice?.type === 'mulligan' ? (
              <>
                <button
                  type="button"
                  className="btn"
                  onClick={() =>
                    onAction({
                      type: 'submit_choice',
                      choice_id: choice.choice_id,
                      response: { type: 'mulligan', keep: false, bottom_card_ids: [] },
                    })
                  }
                >
                  Mulligan
                </button>
                <button
                  type="button"
                  className="btn btn-primary"
                  disabled={mulliganBottoms.length < choice.cards_to_bottom}
                  onClick={() =>
                    onAction({
                      type: 'submit_choice',
                      choice_id: choice.choice_id,
                      response: {
                        type: 'mulligan',
                        keep: true,
                        bottom_card_ids: mulliganBottoms,
                      },
                    })
                  }
                >
                  Keep Hand
                </button>
              </>
            ) : choice?.type === 'declare_attackers' ? (
              <>
                {choice.valid_defender_ids.length > 1 ? (
                  <select
                    aria-label="Choose defending player to attack"
                    value={selectedDefenderId ?? choice.valid_defender_ids[0] ?? ''}
                    onChange={(e) => setSelectedDefenderId(e.target.value)}
                  >
                    {choice.valid_defender_ids.map((defId) => {
                      const defPlayer = game.players.find((p) => p.player_id === defId);
                      return (
                        <option key={defId} value={defId}>
                          Attack: {defPlayer?.name ?? defId}
                        </option>
                      );
                    })}
                  </select>
                ) : null}
                <button
                  type="button"
                  className="btn"
                  onClick={() => setSelectedAttackers(choice.eligible_attacker_ids)}
                >
                  Attack All
                </button>
                <button
                  type="button"
                  className="btn btn-primary"
                  onClick={() =>
                    onAction({
                      type: 'declare_attackers',
                      attackers: selectedAttackers.map((id) => ({
                        attacker_id: id,
                        defender_id:
                          selectedDefenderId ??
                          choice.valid_defender_ids[0] ??
                          primaryOpponent?.player_id ??
                          '',
                      })),
                    })
                  }
                >
                  <Swords size={14} />
                  {selectedAttackers.length > 0
                    ? `Attack (${selectedAttackers.length})`
                    : 'No Attackers'}
                </button>
              </>
            ) : choice?.type === 'declare_blockers' ? (
              <button
                type="button"
                className="btn btn-primary"
                onClick={() =>
                  onAction({ type: 'declare_blockers', blockers: blockAssignments })
                }
              >
                <Shield size={14} />
                {blockAssignments.length > 0
                  ? `Confirm Blocks (${blockAssignments.length})`
                  : 'No Blockers'}
              </button>
            ) : choice?.type === 'choose_targets' ? (
              <button
                type="button"
                className="btn btn-primary"
                disabled={selectedChoiceIds.length < choice.min}
                onClick={() =>
                  onAction({
                    type: 'submit_choice',
                    choice_id: choice.choice_id,
                    response: { type: 'select_targets', target_ids: selectedChoiceIds },
                  })
                }
              >
                Confirm Targets
              </button>
            ) : choice?.type === 'choose_objects' ? (
              <button
                type="button"
                className="btn btn-primary"
                disabled={selectedChoiceIds.length < choice.min}
                onClick={() =>
                  onAction({
                    type: 'submit_choice',
                    choice_id: choice.choice_id,
                    response: { type: 'select_objects', object_ids: selectedChoiceIds },
                  })
                }
              >
                Confirm Selection
              </button>
            ) : choice?.type === 'choose_yes_no' ? (
              <>
                <button
                  type="button"
                  className="btn"
                  onClick={() =>
                    onAction({
                      type: 'submit_choice',
                      choice_id: choice.choice_id,
                      response: { type: 'yes_no', accepted: false },
                    })
                  }
                >
                  No
                </button>
                <button
                  type="button"
                  className="btn btn-primary"
                  onClick={() =>
                    onAction({
                      type: 'submit_choice',
                      choice_id: choice.choice_id,
                      response: { type: 'yes_no', accepted: true },
                    })
                  }
                >
                  Yes
                </button>
              </>
            ) : choice?.type === 'choose_option' ? (
              choice.options.map((opt, idx) => (
                <button
                  key={opt}
                  type="button"
                  className="btn btn-primary btn-sm"
                  onClick={() =>
                    onAction({
                      type: 'submit_choice',
                      choice_id: choice.choice_id,
                      response: { type: 'select_option', index: idx },
                    })
                  }
                >
                  {opt}
                </button>
              ))
            ) : choice?.type === 'choose_color' ? (
              (['W', 'U', 'B', 'R', 'G'] as ManaColor[]).map((c) => (
                <button
                  key={c}
                  type="button"
                  className="btn btn-sm"
                  onClick={() =>
                    onAction({
                      type: 'submit_choice',
                      choice_id: choice.choice_id,
                      response: { type: 'choose_color', color: c },
                    })
                  }
                >
                  {c}
                </button>
              ))
            ) : choice?.type === 'choose_number' ? (
              <>
                <input
                  type="number"
                  min={choice.min}
                  max={choice.max}
                  value={chosenNumber}
                  onChange={(e) => setChosenNumber(Number(e.target.value))}
                  style={{ width: 78 }}
                />
                <button
                  type="button"
                  className="btn btn-primary btn-sm"
                  onClick={() =>
                    onAction({
                      type: 'submit_choice',
                      choice_id: choice.choice_id,
                      response: { type: 'choose_number', value: chosenNumber },
                    })
                  }
                >
                  Confirm
                </button>
              </>
            ) : choice?.type === 'priority' ? (
              <>
                <button
                  type="button"
                  className="btn btn-primary"
                  onClick={() => {
                    setAutoPass(null);
                    onAction({ type: 'pass_priority' });
                  }}
                >
                  <SkipForward size={15} />
                  {game.stack.length > 0 ? 'Resolve Stack (F2)' : 'Pass Priority (F2)'}
                </button>
                <button
                  type="button"
                  className={`btn btn-sm ${
                    autoPass?.mode === 'until_end_of_turn' ? 'btn-primary' : ''
                  }`}
                  aria-pressed={autoPass?.mode === 'until_end_of_turn'}
                  onClick={() => startAutoPass('until_end_of_turn')}
                  title="Auto-pass priority until End Step, next turn, or an opponent spell/ability (F4)"
                >
                  <FastForward size={14} />
                  Pass Until End of Turn (F4)
                </button>
                <button
                  type="button"
                  className={`btn btn-sm ${
                    autoPass?.mode === 'until_my_turn' ? 'btn-primary' : ''
                  }`}
                  aria-pressed={autoPass?.mode === 'until_my_turn'}
                  onClick={() => startAutoPass('until_my_turn')}
                  title="Auto-pass priority until your next turn starts (F6)"
                >
                  <ChevronsRight size={14} />
                  Pass Until My Next Turn (F6)
                </button>
              </>
            ) : null}

            {!game.game_over && autoPass ? (
              <button
                type="button"
                className="btn btn-sm"
                onClick={() => setAutoPass(null)}
                title="Cancel active auto-pass mode (Esc)"
              >
                <XCircle size={14} />
                Cancel Auto-Pass (Esc)
              </button>
            ) : null}

            {!game.game_over && !isSpectating ? (
              <button
                type="button"
                className="btn btn-danger btn-sm"
                onClick={() => setConcedeOpen(true)}
                title="Concede match"
              >
                <Flag size={14} />
                Concede
              </button>
            ) : !game.game_over && isSpectating ? (
              <button type="button" className="btn btn-sm" onClick={onLeaveSpectate}>
                Leave Spectate
              </button>
            ) : null}
          </div>
        </div>

        {/* Viewer Status Strip & Hand Tray (hidden when spectating multiplayer so 2x2 grid gets full height) */}
        {!(isMultiplayer && isSpectating) ? (
          <>
            <div className="player-strip" aria-label="Your status">
              <div className="flex-row">
                <strong>{viewer.name}</strong>
                <button
                  type="button"
                  className={`life-badge ${isTargetableId(viewer.player_id) ? 'targetable' : ''}`}
                  onClick={() => handleTargetClick(viewer.player_id)}
                >
                  <Heart size={15} />
                  {viewer.life}
                </button>
                {viewer.poison > 0 ? (
                  <span className="badge badge-danger">Poison {viewer.poison}</span>
                ) : null}
                <ManaPoolBar pool={viewer.mana_pool} />
              </div>

              <div className="flex-row">
                <span className="zone-chip">
                  Lands: {viewer.lands_played_this_turn}/{viewer.max_lands_per_turn}
                </span>
                <span className="zone-chip">
                  <Layers size={13} /> Lib: {viewer.library_count}
                </span>
                <button
                  type="button"
                  className="zone-chip"
                  onClick={() =>
                    setZoneModal({
                      title: `Your Graveyard (${viewer.graveyard.length})`,
                      cards: viewer.graveyard,
                    })
                  }
                >
                  <Skull size={13} /> GY: {viewer.graveyard.length}
                </button>
                <button
                  type="button"
                  className="zone-chip"
                  onClick={() =>
                    setZoneModal({
                      title: `Your Exile (${viewer.exile.length})`,
                      cards: viewer.exile,
                    })
                  }
                >
                  Exile: {viewer.exile.length}
                </button>
              </div>
            </div>

            {/* Viewer Hand Tray */}
            <div className="hand-tray" aria-label="Your hand">
              {viewer.hand.length === 0 ? (
                <span className="muted" style={{ alignSelf: 'center' }}>
                  Your hand is empty.
                </span>
              ) : (
                viewer.hand.map((card) => {
                  const hint = legalActionMap.get(card.object_id)?.[0];
                  const isMullSelected = mulliganBottoms.includes(card.object_id);
                  return (
                    <CardTile
                      key={card.object_id}
                      card={card}
                      eagerArt
                      playable={Boolean(hint)}
                      selected={isMullSelected || pendingCast?.object_id === card.object_id}
                      actionLabel={
                        isMullSelected
                          ? 'Bottom'
                          : hint?.kind === 'play_land'
                          ? 'Play Land'
                          : hint?.kind === 'cast_spell'
                          ? 'Cast'
                          : undefined
                      }
                      onClick={() => handleHandCardClick(card)}
                      onInspect={() => setInspected(card)}
                    />
                  );
                })
              )}
            </div>
          </>
        ) : null}
      </div>

      {/* Right Sidebar: Card Inspector + Log/Chat */}
      <aside className="match-sidebar" aria-label="Card inspector and game log">
        <div className="panel-header">
          <h2 className="panel-title">Card Inspector</h2>
        </div>
        <div
          className="panel-body"
          style={{ borderBottom: '1px solid var(--border-subtle)', minHeight: 190 }}
        >
          {inspected ? (
            <div className="form-grid" style={{ gap: '0.45rem' }}>
              <CardArtwork
                name={inspected.name}
                setCode={'set_code' in inspected ? inspected.set_code : null}
                variant="inspector"
                eager
              />
              <div className="flex-row" style={{ justifyContent: 'space-between' }}>
                <strong style={{ fontSize: '0.96rem' }}>{inspected.name}</strong>
                <ManaCostPips cost={inspected.mana_cost} />
              </div>
              {'card_types' in inspected ? (
                <div className="muted" style={{ fontSize: '0.78rem' }}>
                  {[
                    ...inspected.supertypes,
                    ...inspected.card_types,
                    ...(inspected.subtypes.length ? ['—', ...inspected.subtypes] : []),
                  ].join(' ')}
                </div>
              ) : (
                <div className="muted" style={{ fontSize: '0.78rem' }}>
                  {inspected.is_ability ? 'Stack Ability' : 'Spell on the Stack'}
                </div>
              )}
              <p style={{ margin: 0, fontSize: '0.84rem' }}>
                {decodeHtmlEntities(inspected.rules_text) || 'No rules text.'}
              </p>
              {'keywords' in inspected ? (
                <div className="flex-row" style={{ justifyContent: 'space-between' }}>
                  <div className="flex-row" style={{ gap: 4 }}>
                    {inspected.keywords.map((k) => (
                      <span key={k} className="badge">
                        {k}
                      </span>
                    ))}
                  </div>
                  {shouldShowPT(inspected) ? (
                    <span className="card-pt">
                      {inspected.power}/{inspected.toughness}
                    </span>
                  ) : null}
                </div>
              ) : null}
            </div>
          ) : (
            <p className="muted" style={{ margin: 0, fontSize: '0.82rem' }}>
              Hover or click any card on the battlefield or in your hand to inspect full oracle text and stats.
            </p>
          )}
        </div>

        <div className="tablist" role="tablist" aria-label="Match activity tabs">
          <button
            type="button"
            role="tab"
            className="tab-btn"
            aria-selected={sidebarTab === 'log'}
            onClick={() => setSidebarTab('log')}
          >
            Action Log ({game.log.length})
          </button>
          <button
            type="button"
            role="tab"
            className="tab-btn"
            aria-selected={sidebarTab === 'chat'}
            onClick={() => setSidebarTab('chat')}
          >
            <MessageSquare size={13} style={{ marginRight: 4 }} />
            Chat ({chatMessages.length})
          </button>
        </div>

        {sidebarTab === 'log' ? (
          <div
            className="panel-body"
            style={{
              flex: 1,
              overflowY: 'auto',
              display: 'flex',
              flexDirection: 'column',
              gap: '0.4rem',
            }}
          >
            {[...game.log].reverse().map((entry) => (
              <div
                key={entry.seq}
                style={{
                  fontSize: '0.78rem',
                  paddingBottom: '0.35rem',
                  borderBottom: '1px solid var(--border-subtle)',
                }}
              >
                <span className="mono muted" style={{ fontSize: '0.7rem' }}>
                  T{entry.turn} · {entry.phase}
                </span>
                <div>{entry.text}</div>
              </div>
            ))}
          </div>
        ) : (
          <div style={{ display: 'flex', flexDirection: 'column', flex: 1, minHeight: 0 }}>
            <div
              className="panel-body"
              style={{
                flex: 1,
                overflowY: 'auto',
                display: 'flex',
                flexDirection: 'column',
                gap: '0.4rem',
              }}
            >
              {chatMessages.length === 0 ? (
                <span className="muted" style={{ fontSize: '0.8rem' }}>
                  No match chat messages yet.
                </span>
              ) : (
                chatMessages.map((m, i) => (
                  <div key={`${m.timestamp}-${i}`} style={{ fontSize: '0.82rem' }}>
                    <strong style={{ color: 'var(--accent-hover)' }}>{m.sender}:</strong>{' '}
                    {m.text}
                  </div>
                ))
              )}
            </div>
            <form
              onSubmit={handleChatSubmit}
              style={{
                display: 'flex',
                gap: '0.4rem',
                padding: '0.6rem',
                borderTop: '1px solid var(--border-subtle)',
              }}
            >
              <input
                type="text"
                aria-label="Send match chat message"
                placeholder="Match chat..."
                value={chatInput}
                onChange={(e) => setChatInput(e.target.value)}
                style={{ flex: 1 }}
              />
              <button type="submit" className="btn btn-primary btn-sm" aria-label="Send">
                <Send size={14} />
              </button>
            </form>
          </div>
        )}
      </aside>

      {/* Zone Inspector Modal (Graveyard / Exile) */}
      <ModalDialog
        open={zoneModal !== null}
        title={zoneModal?.title ?? 'Zone'}
        onClose={() => setZoneModal(null)}
        footer={
          <button type="button" className="btn" onClick={() => setZoneModal(null)}>
            Close
          </button>
        }
      >
        {zoneModal && zoneModal.cards.length === 0 ? (
          <p className="muted">This zone is currently empty.</p>
        ) : (
          <div className="catalog-grid">
            {zoneModal?.cards.map((c) => (
              <CardTile key={c.object_id} card={c} compact eagerArt onInspect={() => setInspected(c)} />
            ))}
          </div>
        )}
      </ModalDialog>

      {/* Concede Confirmation Modal — autofocus on safe Cancel action per `dialog` guide */}
      <ModalDialog
        open={concedeOpen}
        title="Concede Match?"
        onClose={() => setConcedeOpen(false)}
        footer={
          <>
            <button
              type="button"
              className="btn"
              autoFocus
              onClick={() => setConcedeOpen(false)}
            >
              Cancel
            </button>
            <button
              type="button"
              className="btn btn-danger"
              onClick={() => {
                setConcedeOpen(false);
                onAction({ type: 'concede' });
              }}
            >
              Concede Match
            </button>
          </>
        }
      >
        <p style={{ margin: 0 }}>
          Are you sure you want to concede this game? Your opponent will be awarded the win immediately.
        </p>
      </ModalDialog>
    </div>
  );
}
