package mage.bridge.translator;

import com.google.gson.JsonArray;
import com.google.gson.JsonObject;
import mage.choices.Choice;
import mage.constants.PhaseStep;
import mage.interfaces.callback.ClientCallbackMethod;
import mage.players.PlayableObjectsList;
import mage.view.AbilityPickerView;
import mage.view.CardView;
import mage.view.CardsView;
import mage.view.CombatGroupView;
import mage.view.GameClientMessage;
import mage.view.GameView;
import mage.view.PermanentView;
import mage.view.PlayerView;

import java.util.ArrayList;
import java.util.Collections;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.Set;
import java.util.UUID;
import java.util.concurrent.ConcurrentHashMap;
import java.util.concurrent.atomic.AtomicLong;

/**
 * Tracks active interactive XMage callbacks per game and maps them into
 * {@code mage-protocol} {@code PendingChoiceView} JSON payloads while retaining
 * the metadata needed to translate a client's {@code ChoiceResponse} back to
 * XMage's {@code sendPlayer*} RPCs.
 */
public class PendingChoiceTracker {

    public static final class PendingPrompt {
        private final String choiceId;
        private final UUID gameId;
        private final String playerId;
        private final ClientCallbackMethod method;
        private final List<UUID> optionUuids;
        private final List<String> optionKeys;
        private final boolean mulliganPrompt;
        private final boolean pilePrompt;
        private final boolean manaColorChoice;
        private final boolean required;
        private final JsonObject pendingChoiceView;

        public PendingPrompt(
                String choiceId,
                UUID gameId,
                String playerId,
                ClientCallbackMethod method,
                List<UUID> optionUuids,
                List<String> optionKeys,
                boolean mulliganPrompt,
                boolean pilePrompt,
                boolean manaColorChoice,
                boolean required,
                JsonObject pendingChoiceView
        ) {
            this.choiceId = choiceId;
            this.gameId = gameId;
            this.playerId = playerId;
            this.method = method;
            this.optionUuids = optionUuids != null ? List.copyOf(optionUuids) : List.of();
            this.optionKeys = optionKeys != null ? List.copyOf(optionKeys) : List.of();
            this.mulliganPrompt = mulliganPrompt;
            this.pilePrompt = pilePrompt;
            this.manaColorChoice = manaColorChoice;
            this.required = required;
            this.pendingChoiceView = pendingChoiceView;
        }

        public String getChoiceId() {
            return choiceId;
        }

        public UUID getGameId() {
            return gameId;
        }

        public String getPlayerId() {
            return playerId;
        }

        public ClientCallbackMethod getMethod() {
            return method;
        }

        public List<UUID> getOptionUuids() {
            return optionUuids;
        }

        public List<String> getOptionKeys() {
            return optionKeys;
        }

        public boolean isMulliganPrompt() {
            return mulliganPrompt;
        }

        public boolean isPilePrompt() {
            return pilePrompt;
        }

        public boolean isManaColorChoice() {
            return manaColorChoice;
        }

        public boolean isRequired() {
            return required;
        }

        public JsonObject getPendingChoiceView() {
            return pendingChoiceView;
        }
    }

    private final AtomicLong choiceSeq = new AtomicLong(1);
    private final Map<UUID, PendingPrompt> activeByGame = new ConcurrentHashMap<>();

    public PendingPrompt getActive(UUID gameId) {
        return gameId != null ? activeByGame.get(gameId) : null;
    }

    public JsonObject getActiveView(UUID gameId) {
        PendingPrompt p = getActive(gameId);
        return p != null ? p.getPendingChoiceView() : null;
    }

    public void clear(UUID gameId) {
        if (gameId != null) {
            activeByGame.remove(gameId);
        }
    }

    public void clearAll() {
        activeByGame.clear();
    }

    public PendingPrompt recordGameSelect(UUID gameId, String playerId, GameClientMessage msg) {
        String choiceId = nextChoiceId();
        GameView gv = msg != null ? msg.getGameView() : null;
        String prompt = msg != null ? ViewTranslator.stripHtml(msg.getMessage()) : "";
        String lower = prompt.toLowerCase(Locale.ROOT);
        PhaseStep step = gv != null ? gv.getStep() : null;

        JsonObject view;
        if (step == PhaseStep.DECLARE_ATTACKERS && (lower.contains("attacker") || lower.contains("attack"))) {
            view = buildDeclareAttackersView(choiceId, playerId, gv);
        } else if (step == PhaseStep.DECLARE_BLOCKERS && (lower.contains("blocker") || lower.contains("block"))) {
            view = buildDeclareBlockersView(choiceId, playerId, gv);
        } else {
            view = buildPriorityView(choiceId, playerId, gv);
        }

        PendingPrompt record = new PendingPrompt(
                choiceId, gameId, playerId, ClientCallbackMethod.GAME_SELECT,
                null, null, false, false, false, false, view
        );
        activeByGame.put(gameId, record);
        return record;
    }

    public PendingPrompt recordGameAsk(UUID gameId, String playerId, GameClientMessage msg) {
        String choiceId = nextChoiceId();
        String prompt = msg != null ? ViewTranslator.stripHtml(msg.getMessage()) : "Confirm action?";
        String lower = prompt.toLowerCase(Locale.ROOT);
        boolean isMulligan = lower.contains("mulligan");

        JsonObject view = new JsonObject();
        if (isMulligan) {
            view.addProperty("type", "mulligan");
            view.addProperty("choice_id", choiceId);
            view.addProperty("player_id", playerId);
            view.addProperty("mulligan_count", 0);
            view.addProperty("cards_to_bottom", 0);
        } else {
            view.addProperty("type", "choose_yes_no");
            view.addProperty("choice_id", choiceId);
            view.addProperty("player_id", playerId);
            view.addProperty("prompt", prompt.isEmpty() ? "Choose Yes or No" : prompt);
        }

        PendingPrompt record = new PendingPrompt(
                choiceId, gameId, playerId, ClientCallbackMethod.GAME_ASK,
                null, null, isMulligan, false, false, true, view
        );
        activeByGame.put(gameId, record);
        return record;
    }

    public PendingPrompt recordGameTarget(UUID gameId, String playerId, GameClientMessage msg) {
        String choiceId = nextChoiceId();
        String prompt = msg != null ? ViewTranslator.stripHtml(msg.getMessage()) : "Choose target";
        boolean required = msg != null && msg.isFlag();
        Set<UUID> targets = msg != null ? msg.getTargets() : null;
        CardsView cards = msg != null ? msg.getCardsView1() : null;

        JsonObject view = new JsonObject();
        if (targets != null && !targets.isEmpty()) {
            view.addProperty("type", "choose_targets");
            view.addProperty("choice_id", choiceId);
            view.addProperty("player_id", playerId);
            view.addProperty("prompt", prompt.isEmpty() ? "Choose target" : prompt);
            view.addProperty("min", required ? 1 : 0);
            view.addProperty("max", Math.max(1, targets.size()));
            JsonArray arr = new JsonArray();
            for (UUID id : targets) {
                if (id != null) {
                    arr.add(id.toString());
                }
            }
            view.add("valid_target_ids", arr);
        } else if (cards != null && !cards.isEmpty()) {
            view.addProperty("type", "choose_objects");
            view.addProperty("choice_id", choiceId);
            view.addProperty("player_id", playerId);
            view.addProperty("prompt", prompt.isEmpty() ? "Choose card" : prompt);
            view.addProperty("min", required ? 1 : 0);
            view.addProperty("max", Math.max(1, cards.size()));
            JsonArray arr = new JsonArray();
            for (UUID id : cards.keySet()) {
                if (id != null) {
                    arr.add(id.toString());
                }
            }
            view.add("candidate_ids", arr);
        } else {
            view.addProperty("type", "choose_targets");
            view.addProperty("choice_id", choiceId);
            view.addProperty("player_id", playerId);
            view.addProperty("prompt", prompt.isEmpty() ? "Choose target" : prompt);
            view.addProperty("min", required ? 1 : 0);
            view.addProperty("max", 1);
            view.add("valid_target_ids", new JsonArray());
        }

        PendingPrompt record = new PendingPrompt(
                choiceId, gameId, playerId, ClientCallbackMethod.GAME_TARGET,
                null, null, false, false, false, required, view
        );
        activeByGame.put(gameId, record);
        return record;
    }

    public PendingPrompt recordChooseAbility(UUID gameId, String playerId, AbilityPickerView picker) {
        String choiceId = nextChoiceId();
        String prompt = (picker != null && picker.getMessage() != null && !picker.getMessage().isBlank())
                ? ViewTranslator.stripHtml(picker.getMessage())
                : "Choose ability";

        List<UUID> uuids = new ArrayList<>();
        JsonArray options = new JsonArray();
        if (picker != null && picker.getChoices() != null) {
            for (Map.Entry<UUID, String> entry : picker.getChoices().entrySet()) {
                uuids.add(entry.getKey());
                options.add(ViewTranslator.stripHtml(entry.getValue()));
            }
        }

        JsonObject view = new JsonObject();
        view.addProperty("type", "choose_option");
        view.addProperty("choice_id", choiceId);
        view.addProperty("player_id", playerId);
        view.addProperty("prompt", prompt);
        view.add("options", options);

        PendingPrompt record = new PendingPrompt(
                choiceId, gameId, playerId, ClientCallbackMethod.GAME_CHOOSE_ABILITY,
                uuids, null, false, false, false, true, view
        );
        activeByGame.put(gameId, record);
        return record;
    }

    public PendingPrompt recordChooseChoice(UUID gameId, String playerId, GameClientMessage msg) {
        String choiceId = nextChoiceId();
        Choice choice = msg != null ? msg.getChoice() : null;
        String prompt = (choice != null && choice.getMessage() != null && !choice.getMessage().isBlank())
                ? ViewTranslator.stripHtml(choice.getMessage())
                : (msg != null ? ViewTranslator.stripHtml(msg.getMessage()) : "Make a choice");

        boolean isColorChoice = choice != null && choice.isManaColorChoice();
        List<String> keys = new ArrayList<>();
        JsonObject view = new JsonObject();

        if (isColorChoice) {
            view.addProperty("type", "choose_color");
            view.addProperty("choice_id", choiceId);
            view.addProperty("player_id", playerId);
            view.addProperty("prompt", prompt.isEmpty() ? "Choose a color" : prompt);
        } else {
            JsonArray options = new JsonArray();
            if (choice != null) {
                if (choice.isKeyChoice() && choice.getKeyChoices() != null) {
                    for (Map.Entry<String, String> entry : choice.getKeyChoices().entrySet()) {
                        keys.add(entry.getKey());
                        options.add(ViewTranslator.stripHtml(entry.getValue()));
                    }
                } else if (choice.getChoices() != null) {
                    for (String val : choice.getChoices()) {
                        keys.add(val);
                        options.add(ViewTranslator.stripHtml(val));
                    }
                }
            }
            view.addProperty("type", "choose_option");
            view.addProperty("choice_id", choiceId);
            view.addProperty("player_id", playerId);
            view.addProperty("prompt", prompt.isEmpty() ? "Choose an option" : prompt);
            view.add("options", options);
        }

        PendingPrompt record = new PendingPrompt(
                choiceId, gameId, playerId, ClientCallbackMethod.GAME_CHOOSE_CHOICE,
                null, keys, false, false, isColorChoice, choice == null || choice.isRequired(), view
        );
        activeByGame.put(gameId, record);
        return record;
    }

    public PendingPrompt recordChoosePile(UUID gameId, String playerId, GameClientMessage msg) {
        String choiceId = nextChoiceId();
        String prompt = msg != null ? ViewTranslator.stripHtml(msg.getMessage()) : "Choose a pile";
        int pile1Size = (msg != null && msg.getCardsView1() != null) ? msg.getCardsView1().size() : 0;
        int pile2Size = (msg != null && msg.getCardsView2() != null) ? msg.getCardsView2().size() : 0;

        JsonArray options = new JsonArray();
        options.add("Pile 1 (" + pile1Size + " cards)");
        options.add("Pile 2 (" + pile2Size + " cards)");

        JsonObject view = new JsonObject();
        view.addProperty("type", "choose_option");
        view.addProperty("choice_id", choiceId);
        view.addProperty("player_id", playerId);
        view.addProperty("prompt", prompt.isEmpty() ? "Choose a pile" : prompt);
        view.add("options", options);

        PendingPrompt record = new PendingPrompt(
                choiceId, gameId, playerId, ClientCallbackMethod.GAME_CHOOSE_PILE,
                null, List.of("pile1", "pile2"), false, true, false, true, view
        );
        activeByGame.put(gameId, record);
        return record;
    }

    public PendingPrompt recordGetAmount(UUID gameId, String playerId, ClientCallbackMethod method, GameClientMessage msg) {
        String choiceId = nextChoiceId();
        String prompt = msg != null ? ViewTranslator.stripHtml(msg.getMessage()) : "Choose a number";
        int min = msg != null ? Math.max(0, msg.getMin()) : 0;
        int max = msg != null ? Math.max(min, msg.getMax()) : 99;

        JsonObject view = new JsonObject();
        view.addProperty("type", "choose_number");
        view.addProperty("choice_id", choiceId);
        view.addProperty("player_id", playerId);
        view.addProperty("prompt", prompt.isEmpty() ? "Choose a number" : prompt);
        view.addProperty("min", min);
        view.addProperty("max", max);

        PendingPrompt record = new PendingPrompt(
                choiceId, gameId, playerId, method,
                null, null, false, false, false, true, view
        );
        activeByGame.put(gameId, record);
        return record;
    }

    public PendingPrompt recordPlayMana(UUID gameId, String playerId, GameClientMessage msg) {
        String choiceId = nextChoiceId();
        String prompt = msg != null ? ViewTranslator.stripHtml(msg.getMessage()) : "Pay mana cost";

        JsonObject view = new JsonObject();
        view.addProperty("type", "choose_color");
        view.addProperty("choice_id", choiceId);
        view.addProperty("player_id", playerId);
        view.addProperty("prompt", prompt.isEmpty() ? "Pay mana" : prompt);

        PendingPrompt record = new PendingPrompt(
                choiceId, gameId, playerId, ClientCallbackMethod.GAME_PLAY_MANA,
                null, null, false, false, true, false, view
        );
        activeByGame.put(gameId, record);
        return record;
    }

    private JsonObject buildPriorityView(String choiceId, String playerId, GameView gv) {
        JsonObject view = new JsonObject();
        view.addProperty("type", "priority");
        view.addProperty("choice_id", choiceId);
        view.addProperty("player_id", playerId);

        JsonArray legalActions = new JsonArray();
        JsonObject passHint = new JsonObject();
        passHint.addProperty("kind", "pass_priority");
        passHint.addProperty("label", "Pass Priority");
        passHint.addProperty("requires_target", false);
        legalActions.add(passHint);

        if (gv != null && gv.getCanPlayObjects() != null) {
            PlayableObjectsList playable = gv.getCanPlayObjects();
            if (gv.getMyHand() != null) {
                for (CardView cv : gv.getMyHand().values()) {
                    if (cv != null && cv.getId() != null && playable.containsObject(cv.getId())) {
                        JsonObject hint = new JsonObject();
                        hint.addProperty("kind", cv.isLand() ? "play_land" : "cast_spell");
                        hint.addProperty("object_id", cv.getId().toString());
                        hint.addProperty("label", (cv.isLand() ? "Play " : "Cast ") + cv.getName());
                        hint.addProperty("requires_target", false);
                        legalActions.add(hint);
                    }
                }
            }
            PlayerView me = gv.getMyPlayer();
            if (me != null && me.getBattlefield() != null) {
                for (PermanentView pv : me.getBattlefield().values()) {
                    if (pv != null && pv.getId() != null && playable.containsObject(pv.getId())) {
                        JsonObject hint = new JsonObject();
                        hint.addProperty("kind", pv.isLand() ? "tap_for_mana" : "activate_ability");
                        hint.addProperty("object_id", pv.getId().toString());
                        hint.addProperty("ability_index", 0);
                        hint.addProperty("label", (pv.isLand() ? "Tap " : "Activate ") + pv.getName());
                        hint.addProperty("requires_target", false);
                        legalActions.add(hint);
                    }
                }
            }
        }
        view.add("legal_actions", legalActions);
        return view;
    }

    private JsonObject buildDeclareAttackersView(String choiceId, String playerId, GameView gv) {
        JsonObject view = new JsonObject();
        view.addProperty("type", "declare_attackers");
        view.addProperty("choice_id", choiceId);
        view.addProperty("player_id", playerId);

        JsonArray attackers = new JsonArray();
        JsonArray defenders = new JsonArray();
        if (gv != null) {
            PlayerView me = gv.getMyPlayer();
            if (me != null && me.getBattlefield() != null) {
                for (PermanentView pv : me.getBattlefield().values()) {
                    if (pv != null && pv.getId() != null && pv.isCreature()
                            && !pv.isTapped() && (!pv.hasSummoningSickness() || pv.isCanAttack())) {
                        attackers.add(pv.getId().toString());
                    }
                }
            }
            if (gv.getPlayers() != null) {
                for (PlayerView pv : gv.getPlayers()) {
                    if (pv != null && pv.getPlayerId() != null
                            && !pv.getPlayerId().toString().equals(playerId) && !pv.hasLeft()) {
                        defenders.add(pv.getPlayerId().toString());
                    }
                }
            }
        }
        view.add("eligible_attacker_ids", attackers);
        view.add("valid_defender_ids", defenders);
        return view;
    }

    private JsonObject buildDeclareBlockersView(String choiceId, String playerId, GameView gv) {
        JsonObject view = new JsonObject();
        view.addProperty("type", "declare_blockers");
        view.addProperty("choice_id", choiceId);
        view.addProperty("player_id", playerId);

        JsonArray blockers = new JsonArray();
        JsonArray attackers = new JsonArray();
        if (gv != null) {
            PlayerView me = gv.getMyPlayer();
            if (me != null && me.getBattlefield() != null) {
                for (PermanentView pv : me.getBattlefield().values()) {
                    if (pv != null && pv.getId() != null && pv.isCreature()
                            && (!pv.isTapped() || pv.isCanBlock())) {
                        blockers.add(pv.getId().toString());
                    }
                }
            }
            List<CombatGroupView> groups = gv.getCombat() != null ? gv.getCombat() : Collections.emptyList();
            for (CombatGroupView group : groups) {
                if (group != null && group.getAttackers() != null) {
                    for (UUID attackerId : group.getAttackers().keySet()) {
                        if (attackerId != null) {
                            attackers.add(attackerId.toString());
                        }
                    }
                }
            }
        }
        view.add("eligible_blocker_ids", blockers);
        view.add("attacker_ids", attackers);
        return view;
    }

    private String nextChoiceId() {
        return "xmage-choice-" + choiceSeq.getAndIncrement();
    }
}
