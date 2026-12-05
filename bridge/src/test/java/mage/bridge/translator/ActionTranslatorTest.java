package mage.bridge.translator;

import com.google.gson.JsonArray;
import com.google.gson.JsonObject;
import mage.choices.Choice;
import mage.constants.ManaType;
import mage.constants.PlayerAction;
import mage.interfaces.callback.ClientCallbackMethod;
import mage.remote.Session;
import mage.view.AbilityPickerView;
import mage.view.CardsView;
import mage.view.GameClientMessage;
import org.junit.jupiter.api.BeforeEach;
import org.junit.jupiter.api.Test;

import java.util.LinkedHashMap;
import java.util.Map;
import java.util.UUID;

import static org.junit.jupiter.api.Assertions.*;
import static org.mockito.ArgumentMatchers.any;
import static org.mockito.ArgumentMatchers.anyBoolean;
import static org.mockito.ArgumentMatchers.anyInt;
import static org.mockito.ArgumentMatchers.anyString;
import static org.mockito.Mockito.*;

class ActionTranslatorTest {

    private PendingChoiceTracker tracker;
    private ActionTranslator translator;
    private Session session;
    private UUID gameId;
    private UUID playerId;

    @BeforeEach
    void setUp() {
        tracker = new PendingChoiceTracker();
        translator = new ActionTranslator(tracker);
        session = mock(Session.class);
        gameId = UUID.randomUUID();
        playerId = UUID.randomUUID();

        when(session.sendPlayerBoolean(any(), anyBoolean())).thenReturn(true);
        when(session.sendPlayerUUID(any(), any())).thenReturn(true);
        when(session.sendPlayerInteger(any(), anyInt())).thenReturn(true);
        when(session.sendPlayerString(any(), anyString())).thenReturn(true);
        when(session.sendPlayerManaType(any(), any(), any())).thenReturn(true);
        when(session.sendPlayerAction(any(), any(), any())).thenReturn(true);
    }

    @Test
    void translatesBasicPrioritySpellLandAndConcedeActions() {
        JsonObject pass = new JsonObject();
        pass.addProperty("type", "pass_priority");
        assertTrue(translator.executeAction(session, gameId, playerId, pass));
        verify(session).sendPlayerBoolean(gameId, false);

        UUID landId = UUID.randomUUID();
        JsonObject playLand = new JsonObject();
        playLand.addProperty("type", "play_land");
        playLand.addProperty("object_id", landId.toString());
        assertTrue(translator.executeAction(session, gameId, playerId, playLand));
        verify(session).sendPlayerUUID(gameId, landId);

        UUID spellId = UUID.randomUUID();
        JsonObject castSpell = new JsonObject();
        castSpell.addProperty("type", "cast_spell");
        castSpell.addProperty("object_id", spellId.toString());
        assertTrue(translator.executeAction(session, gameId, playerId, castSpell));
        verify(session).sendPlayerUUID(gameId, spellId);

        JsonObject concede = new JsonObject();
        concede.addProperty("type", "concede");
        assertTrue(translator.executeAction(session, gameId, playerId, concede));
        verify(session).sendPlayerAction(PlayerAction.CONCEDE, gameId, null);
    }

    @Test
    void translatesDeclareAttackersAndDeclareBlockers() {
        UUID attackerId = UUID.randomUUID();
        UUID defenderId = UUID.randomUUID();
        UUID blockerId = UUID.randomUUID();

        JsonObject attackDecl = new JsonObject();
        attackDecl.addProperty("attacker_id", attackerId.toString());
        attackDecl.addProperty("defender_id", defenderId.toString());
        JsonArray attackers = new JsonArray();
        attackers.add(attackDecl);
        JsonObject declareAttackers = new JsonObject();
        declareAttackers.addProperty("type", "declare_attackers");
        declareAttackers.add("attackers", attackers);

        assertTrue(translator.executeAction(session, gameId, playerId, declareAttackers));
        verify(session).sendPlayerUUID(gameId, attackerId);
        verify(session).sendPlayerBoolean(gameId, false);

        JsonObject blockDecl = new JsonObject();
        blockDecl.addProperty("blocker_id", blockerId.toString());
        blockDecl.addProperty("attacker_id", attackerId.toString());
        JsonArray blockers = new JsonArray();
        blockers.add(blockDecl);
        JsonObject declareBlockers = new JsonObject();
        declareBlockers.addProperty("type", "declare_blockers");
        declareBlockers.add("blockers", blockers);

        assertTrue(translator.executeAction(session, gameId, playerId, declareBlockers));
        verify(session).sendPlayerUUID(gameId, blockerId);
        verify(session, times(2)).sendPlayerUUID(gameId, attackerId);
    }

    @Test
    void translatesInteractiveChoiceResponses() {
        // 1. Mulligan: keep=true -> sendPlayerBoolean(gameId, false) ("do not mulligan")
        GameClientMessage mullMsg = mock(GameClientMessage.class);
        when(mullMsg.getMessage()).thenReturn("Do you want to mulligan?");
        PendingChoiceTracker.PendingPrompt mullPrompt = tracker.recordGameAsk(gameId, playerId.toString(), mullMsg);
        assertEquals("mulligan", mullPrompt.getPendingChoiceView().get("type").getAsString());

        JsonObject mullResp = new JsonObject();
        mullResp.addProperty("type", "mulligan");
        mullResp.addProperty("keep", true);
        assertTrue(translator.executeAction(session, gameId, playerId, submitChoice(mullPrompt.getChoiceId(), mullResp)));
        verify(session).sendPlayerBoolean(gameId, false);

        // 2. Ability picker -> sendPlayerUUID(chosenAbilityUuid)
        UUID ab1 = UUID.randomUUID();
        UUID ab2 = UUID.randomUUID();
        Map<UUID, String> abilities = new LinkedHashMap<>();
        abilities.put(ab1, "1. Tap for {R}");
        abilities.put(ab2, "2. Tap for {G}");
        AbilityPickerView picker = new AbilityPickerView(null, abilities, "Pick ability");
        PendingChoiceTracker.PendingPrompt abPrompt = tracker.recordChooseAbility(gameId, playerId.toString(), picker);
        assertEquals("choose_option", abPrompt.getPendingChoiceView().get("type").getAsString());

        JsonObject optResp = new JsonObject();
        optResp.addProperty("type", "select_option");
        optResp.addProperty("index", 1);
        assertTrue(translator.executeAction(session, gameId, playerId, submitChoice(abPrompt.getChoiceId(), optResp)));
        verify(session).sendPlayerUUID(gameId, ab2);

        // 3. Key choice -> sendPlayerString(key)
        Choice choice = mock(Choice.class);
        when(choice.getMessage()).thenReturn("Name a creature type");
        when(choice.isManaColorChoice()).thenReturn(false);
        when(choice.isKeyChoice()).thenReturn(true);
        Map<String, String> keyChoices = new LinkedHashMap<>();
        keyChoices.put("GOBLIN", "Goblin");
        keyChoices.put("ELF", "Elf");
        when(choice.getKeyChoices()).thenReturn(keyChoices);
        GameClientMessage choiceMsg = mock(GameClientMessage.class);
        when(choiceMsg.getChoice()).thenReturn(choice);
        PendingChoiceTracker.PendingPrompt chPrompt = tracker.recordChooseChoice(gameId, playerId.toString(), choiceMsg);

        JsonObject chResp = new JsonObject();
        chResp.addProperty("type", "select_option");
        chResp.addProperty("index", 0);
        assertTrue(translator.executeAction(session, gameId, playerId, submitChoice(chPrompt.getChoiceId(), chResp)));
        verify(session).sendPlayerString(gameId, "GOBLIN");

        // 4. Pile choice -> index 0 sends true (pile 1)
        GameClientMessage pileMsg = mock(GameClientMessage.class);
        when(pileMsg.getMessage()).thenReturn("Choose pile");
        when(pileMsg.getCardsView1()).thenReturn(new CardsView());
        when(pileMsg.getCardsView2()).thenReturn(new CardsView());
        PendingChoiceTracker.PendingPrompt pilePrompt = tracker.recordChoosePile(gameId, playerId.toString(), pileMsg);
        JsonObject pileResp = new JsonObject();
        pileResp.addProperty("type", "select_option");
        pileResp.addProperty("index", 0);
        assertTrue(translator.executeAction(session, gameId, playerId, submitChoice(pilePrompt.getChoiceId(), pileResp)));
        verify(session).sendPlayerBoolean(gameId, true);

        // 5. Play mana -> sendPlayerManaType
        GameClientMessage manaMsg = mock(GameClientMessage.class);
        when(manaMsg.getMessage()).thenReturn("Pay {U}");
        PendingChoiceTracker.PendingPrompt manaPrompt = tracker.recordPlayMana(gameId, playerId.toString(), manaMsg);
        JsonObject colorResp = new JsonObject();
        colorResp.addProperty("type", "choose_color");
        colorResp.addProperty("color", "U");
        assertTrue(translator.executeAction(session, gameId, playerId, submitChoice(manaPrompt.getChoiceId(), colorResp)));
        verify(session).sendPlayerManaType(gameId, playerId, ManaType.BLUE);

        // 6. Get amount -> sendPlayerInteger
        GameClientMessage amtMsg = mock(GameClientMessage.class);
        when(amtMsg.getMessage()).thenReturn("Choose X");
        when(amtMsg.getMin()).thenReturn(0);
        when(amtMsg.getMax()).thenReturn(10);
        PendingChoiceTracker.PendingPrompt amtPrompt =
                tracker.recordGetAmount(gameId, playerId.toString(), ClientCallbackMethod.GAME_GET_AMOUNT, amtMsg);
        JsonObject numResp = new JsonObject();
        numResp.addProperty("type", "choose_number");
        numResp.addProperty("value", 5);
        assertTrue(translator.executeAction(session, gameId, playerId, submitChoice(amtPrompt.getChoiceId(), numResp)));
        verify(session).sendPlayerInteger(gameId, 5);
    }

    private static JsonObject submitChoice(String choiceId, JsonObject response) {
        JsonObject action = new JsonObject();
        action.addProperty("type", "submit_choice");
        action.addProperty("choice_id", choiceId);
        action.add("response", response);
        return action;
    }
}
