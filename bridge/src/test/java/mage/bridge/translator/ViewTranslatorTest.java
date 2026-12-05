package mage.bridge.translator;

import com.google.gson.JsonArray;
import com.google.gson.JsonObject;
import mage.MageInt;
import mage.ObjectColor;
import mage.cards.decks.DeckCardLists;
import mage.constants.CardType;
import mage.constants.ManaType;
import mage.constants.PhaseStep;
import mage.constants.SubType;
import mage.constants.SuperType;
import mage.constants.TableState;
import mage.constants.TurnPhase;
import mage.players.PlayerType;
import mage.util.SubTypes;
import mage.view.CardView;
import mage.view.CardsView;
import mage.view.ChatMessage;
import mage.view.CombatGroupView;
import mage.view.CounterView;
import mage.view.GameView;
import mage.view.ManaPoolView;
import mage.view.PermanentView;
import mage.view.PlayerView;
import mage.view.RoomUsersView;
import mage.view.SeatView;
import mage.view.StackAbilityView;
import mage.view.TableView;
import mage.view.UsersView;
import org.junit.jupiter.api.Test;

import java.util.Date;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.UUID;

import static org.junit.jupiter.api.Assertions.*;
import static org.mockito.Mockito.*;

class ViewTranslatorTest {

    @Test
    void translatesGameViewWithZonesCombatStackAndRedaction() {
        UUID gameId = UUID.randomUUID();
        UUID viewerId = UUID.randomUUID();
        UUID opponentId = UUID.randomUUID();
        UUID handCardId = UUID.randomUUID();
        UUID creatureId = UUID.randomUUID();
        UUID blockerId = UUID.randomUUID();
        UUID stackSpellId = UUID.randomUUID();
        UUID stackAbilityId = UUID.randomUUID();
        UUID sourceCardId = UUID.randomUUID();

        // Viewer hand card
        CardView bolt = mock(CardView.class);
        when(bolt.getId()).thenReturn(handCardId);
        when(bolt.getName()).thenReturn("Lightning Bolt");
        when(bolt.getDisplayName()).thenReturn("Lightning Bolt");
        when(bolt.getManaCostStr()).thenReturn("{R}");
        when(bolt.getManaValue()).thenReturn(1);
        when(bolt.getColor()).thenReturn(new ObjectColor("R"));
        when(bolt.getCardTypes()).thenReturn(List.of(CardType.INSTANT));
        when(bolt.getSubTypes()).thenReturn(new SubTypes());
        when(bolt.getSuperTypes()).thenReturn(List.of());
        when(bolt.getRules()).thenReturn(List.of("Lightning Bolt deals 3 damage to any target."));
        when(bolt.getExpansionSetCode()).thenReturn("LEA");

        CardsView myHand = new CardsView();
        myHand.put(handCardId, bolt);

        // Viewer attacking creature permanent
        PermanentView angel = mock(PermanentView.class);
        when(angel.getId()).thenReturn(creatureId);
        when(angel.getName()).thenReturn("Serra Angel");
        when(angel.getDisplayName()).thenReturn("Serra Angel");
        when(angel.getManaCostStr()).thenReturn("{3}{W}{W}");
        when(angel.getManaValue()).thenReturn(5);
        when(angel.getColor()).thenReturn(new ObjectColor("W"));
        when(angel.getCardTypes()).thenReturn(List.of(CardType.CREATURE));
        SubTypes angelSubs = new SubTypes();
        angelSubs.add(SubType.ANGEL);
        when(angel.getSubTypes()).thenReturn(angelSubs);
        when(angel.getSuperTypes()).thenReturn(List.of());
        when(angel.getRules()).thenReturn(List.of("Flying", "Vigilance"));
        when(angel.getPower()).thenReturn("5");
        when(angel.getToughness()).thenReturn("5");
        when(angel.getOriginalPower()).thenReturn(new MageInt(4));
        when(angel.getOriginalToughness()).thenReturn(new MageInt(4));
        when(angel.getDamage()).thenReturn(1);
        when(angel.isTapped()).thenReturn(false);
        when(angel.hasSummoningSickness()).thenReturn(false);
        CounterView plusCounter = mock(CounterView.class);
        when(plusCounter.getName()).thenReturn("+1/+1");
        when(plusCounter.getCount()).thenReturn(1);
        when(angel.getCounters()).thenReturn(List.of(plusCounter));
        when(angel.getAttachments()).thenReturn(List.of());
        when(angel.isToken()).thenReturn(false);

        Map<UUID, PermanentView> viewerBattlefield = new LinkedHashMap<>();
        viewerBattlefield.put(creatureId, angel);

        // Opponent blocking creature
        PermanentView bear = mock(PermanentView.class);
        when(bear.getId()).thenReturn(blockerId);
        when(bear.getName()).thenReturn("Grizzly Bears");
        when(bear.getDisplayName()).thenReturn("Grizzly Bears");
        when(bear.getManaCostStr()).thenReturn("{1}{G}");
        when(bear.getManaValue()).thenReturn(2);
        when(bear.getColor()).thenReturn(new ObjectColor("G"));
        when(bear.getCardTypes()).thenReturn(List.of(CardType.CREATURE));
        when(bear.getSubTypes()).thenReturn(new SubTypes());
        when(bear.getSuperTypes()).thenReturn(List.of());
        when(bear.getRules()).thenReturn(List.of());
        when(bear.getPower()).thenReturn("2");
        when(bear.getToughness()).thenReturn("2");
        when(bear.getCounters()).thenReturn(List.of());
        when(bear.getAttachments()).thenReturn(List.of());

        Map<UUID, PermanentView> opponentBattlefield = new LinkedHashMap<>();
        opponentBattlefield.put(blockerId, bear);

        // Mana pool & poison counters
        ManaPoolView manaPool = mock(ManaPoolView.class);
        when(manaPool.getWhite()).thenReturn(2);
        when(manaPool.getRed()).thenReturn(1);

        CounterView poisonCounter = mock(CounterView.class);
        when(poisonCounter.getName()).thenReturn("poison");
        when(poisonCounter.getCount()).thenReturn(3);

        PlayerView viewer = mock(PlayerView.class);
        when(viewer.getPlayerId()).thenReturn(viewerId);
        when(viewer.getName()).thenReturn("Alice");
        when(viewer.getControlled()).thenReturn(true);
        when(viewer.isHuman()).thenReturn(true);
        when(viewer.getLife()).thenReturn(18);
        when(viewer.getCounters()).thenReturn(List.of(poisonCounter));
        when(viewer.hasLeft()).thenReturn(false);
        when(viewer.getLibraryCount()).thenReturn(45);
        when(viewer.getHandCount()).thenReturn(1);
        when(viewer.hasPriority()).thenReturn(true);
        when(viewer.getBattlefield()).thenReturn(viewerBattlefield);
        when(viewer.getGraveyard()).thenReturn(new CardsView());
        when(viewer.getExile()).thenReturn(new CardsView());
        when(viewer.getCommandObjectList()).thenReturn(List.of());
        when(viewer.getManaPool()).thenReturn(manaPool);

        PlayerView opponent = mock(PlayerView.class);
        when(opponent.getPlayerId()).thenReturn(opponentId);
        when(opponent.getName()).thenReturn("BotBob");
        when(opponent.getControlled()).thenReturn(false);
        when(opponent.isHuman()).thenReturn(false);
        when(opponent.getLife()).thenReturn(20);
        when(opponent.getCounters()).thenReturn(List.of());
        when(opponent.hasLeft()).thenReturn(false);
        when(opponent.getLibraryCount()).thenReturn(50);
        when(opponent.getHandCount()).thenReturn(4);
        when(opponent.hasPriority()).thenReturn(false);
        when(opponent.getBattlefield()).thenReturn(opponentBattlefield);
        when(opponent.getGraveyard()).thenReturn(new CardsView());
        when(opponent.getExile()).thenReturn(new CardsView());
        when(opponent.getCommandObjectList()).thenReturn(List.of());
        when(opponent.getManaPool()).thenReturn(mock(ManaPoolView.class));

        // Combat group
        CombatGroupView combatGroup = mock(CombatGroupView.class);
        CardsView attackers = new CardsView();
        attackers.put(creatureId, angel);
        CardsView blockers = new CardsView();
        blockers.put(blockerId, bear);
        when(combatGroup.getDefenderId()).thenReturn(opponentId);
        when(combatGroup.getAttackers()).thenReturn(attackers);
        when(combatGroup.getBlockers()).thenReturn(blockers);

        // Stack (1 spell + 1 ability)
        CardView stackSpell = mock(CardView.class);
        when(stackSpell.getId()).thenReturn(stackSpellId);
        when(stackSpell.getName()).thenReturn("Giant Growth");
        when(stackSpell.getDisplayName()).thenReturn("Giant Growth");
        when(stackSpell.getManaCostStr()).thenReturn("{G}");
        when(stackSpell.getRules()).thenReturn(List.of("Target creature gets +3/+3 until end of turn."));
        when(stackSpell.getTargets()).thenReturn(List.of(creatureId));
        when(stackSpell.isAbility()).thenReturn(false);

        CardView sourceCard = mock(CardView.class);
        when(sourceCard.getId()).thenReturn(sourceCardId);
        when(sourceCard.getName()).thenReturn("Soul Warden");

        StackAbilityView stackAbility = mock(StackAbilityView.class);
        when(stackAbility.getId()).thenReturn(stackAbilityId);
        when(stackAbility.getSourceCard()).thenReturn(sourceCard);
        when(stackAbility.getName()).thenReturn("Ability");
        when(stackAbility.getRules()).thenReturn(List.of("<i>You gain 1 life.</i>"));
        when(stackAbility.getManaCostStr()).thenReturn("");
        when(stackAbility.getTargets()).thenReturn(List.of());

        CardsView stack = new CardsView();
        stack.put(stackSpellId, stackSpell);
        stack.put(stackAbilityId, stackAbility);

        GameView gameView = mock(GameView.class);
        when(gameView.getTurn()).thenReturn(4);
        when(gameView.getPhase()).thenReturn(TurnPhase.COMBAT);
        when(gameView.getStep()).thenReturn(PhaseStep.DECLARE_BLOCKERS);
        when(gameView.getActivePlayerId()).thenReturn(viewerId);
        when(gameView.getPlayers()).thenReturn(List.of(viewer, opponent));
        when(gameView.getMyPlayer()).thenReturn(viewer);
        when(gameView.getMyHand()).thenReturn(myHand);
        when(gameView.getCombat()).thenReturn(List.of(combatGroup));
        when(gameView.getStack()).thenReturn(stack);

        // Pending choice belonging to opponent should be redacted to null
        JsonObject opponentChoice = new JsonObject();
        opponentChoice.addProperty("type", "choose_yes_no");
        opponentChoice.addProperty("choice_id", "c-1");
        opponentChoice.addProperty("player_id", opponentId.toString());
        opponentChoice.addProperty("prompt", "Secret");

        JsonObject json = ViewTranslator.translateGameView(gameId, gameView, opponentChoice, List.of(), false, null);

        assertEquals(gameId.toString(), json.get("game_id").getAsString());
        assertEquals(4, json.get("turn_number").getAsInt());
        assertEquals("combat", json.get("phase").getAsString());
        assertEquals("declare_blockers", json.get("step").getAsString());
        assertEquals(viewerId.toString(), json.get("active_player_id").getAsString());
        assertEquals(viewerId.toString(), json.get("priority_player_id").getAsString());
        assertEquals(viewerId.toString(), json.get("viewer_player_id").getAsString());
        assertTrue(json.get("pending_choice").isJsonNull(), "Opponent pending choice must be redacted");

        JsonArray players = json.getAsJsonArray("players");
        assertEquals(2, players.size());

        JsonObject aliceJson = players.get(0).getAsJsonObject();
        assertEquals("Alice", aliceJson.get("name").getAsString());
        assertFalse(aliceJson.get("is_ai").getAsBoolean());
        assertEquals(18, aliceJson.get("life").getAsInt());
        assertEquals(3, aliceJson.get("poison").getAsInt());
        assertEquals(1, aliceJson.getAsJsonArray("hand").size());
        assertEquals("Lightning Bolt", aliceJson.getAsJsonArray("hand").get(0).getAsJsonObject().get("name").getAsString());
        assertEquals("LEA", aliceJson.getAsJsonArray("hand").get(0).getAsJsonObject().get("set_code").getAsString());
        assertEquals(2, aliceJson.getAsJsonObject("mana_pool").get("w").getAsInt());

        JsonObject angelJson = aliceJson.getAsJsonArray("battlefield").get(0).getAsJsonObject();
        assertTrue(angelJson.get("attacking").getAsBoolean());
        assertFalse(angelJson.get("blocking").getAsBoolean());
        assertEquals(5, angelJson.get("power").getAsInt());
        assertEquals(4, angelJson.get("base_power").getAsInt());
        assertEquals(1, angelJson.get("damage").getAsInt());
        assertEquals(2, angelJson.getAsJsonArray("keywords").size());

        JsonObject bobJson = players.get(1).getAsJsonObject();
        assertTrue(bobJson.get("is_ai").getAsBoolean());
        assertEquals(4, bobJson.get("hand_count").getAsInt());
        assertEquals(0, bobJson.getAsJsonArray("hand").size(), "Opponent hand must be redacted");
        assertTrue(bobJson.getAsJsonArray("battlefield").get(0).getAsJsonObject().get("blocking").getAsBoolean());

        JsonArray combatJson = json.getAsJsonArray("combat");
        assertEquals(1, combatJson.size());
        assertEquals(creatureId.toString(), combatJson.get(0).getAsJsonObject().get("attacker_id").getAsString());
        assertEquals(opponentId.toString(), combatJson.get(0).getAsJsonObject().get("defender_id").getAsString());
        assertEquals(blockerId.toString(), combatJson.get(0).getAsJsonObject().getAsJsonArray("blocker_ids").get(0).getAsString());

        JsonArray stackJson = json.getAsJsonArray("stack");
        assertEquals(2, stackJson.size());
        assertFalse(stackJson.get(0).getAsJsonObject().get("is_ability").getAsBoolean());
        assertTrue(stackJson.get(1).getAsJsonObject().get("is_ability").getAsBoolean());
        assertEquals("Soul Warden (Ability)", stackJson.get(1).getAsJsonObject().get("name").getAsString());
        assertEquals("You gain 1 life.", stackJson.get(1).getAsJsonObject().get("rules_text").getAsString());
    }

    @Test
    void translatesLobbyTablesChatAndDeckList() {
        UUID tableId = UUID.randomUUID();
        UUID gameId = UUID.randomUUID();

        SeatView seat1 = mock(SeatView.class);
        when(seat1.getPlayerName()).thenReturn("Alice");
        when(seat1.getPlayerType()).thenReturn(PlayerType.HUMAN);

        SeatView seat2 = mock(SeatView.class);
        when(seat2.getPlayerName()).thenReturn("Bot");
        when(seat2.getPlayerType()).thenReturn(PlayerType.COMPUTER_MAD);

        TableView tv = mock(TableView.class);
        when(tv.getTableId()).thenReturn(tableId);
        when(tv.getTableName()).thenReturn("EDH Casual");
        when(tv.getControllerName()).thenReturn("Alice, Bot");
        when(tv.getDeckType()).thenReturn("Variant Magic - Commander");
        when(tv.getGameType()).thenReturn("Commander Two Player Duel");
        when(tv.getTableState()).thenReturn(TableState.DUELING);
        when(tv.getSeats()).thenReturn(List.of(seat1, seat2));
        when(tv.getGames()).thenReturn(List.of(gameId));
        when(tv.getCreateTime()).thenReturn(new Date(1_700_000_000_000L));

        UsersView u1 = new UsersView("us", "Alice", "", 0, "", 0, "", "", 1500, 1500, 1500);
        UsersView u2 = new UsersView("us", "Bob", "", 0, "", 0, "", "", 1500, 1500, 1500);
        RoomUsersView roomUsers = new RoomUsersView(List.of(u1, u2), 1, 2, 10);

        JsonObject lobby = ViewTranslator.translateLobbyState(List.of(roomUsers), List.of(tv));
        assertEquals(2, lobby.getAsJsonArray("online_users").size());
        JsonObject tableJson = lobby.getAsJsonArray("tables").get(0).getAsJsonObject();
        assertEquals(tableId.toString(), tableJson.get("table_id").getAsString());
        assertEquals("Alice", tableJson.get("host").getAsString());
        assertEquals("commander", tableJson.get("format").getAsString());
        assertEquals("in_progress", tableJson.get("status").getAsString());
        assertEquals(gameId.toString(), tableJson.get("game_id").getAsString());
        assertTrue(tableJson.getAsJsonArray("seats").get(1).getAsJsonObject().get("is_ai").getAsBoolean());

        ChatMessage chat = mock(ChatMessage.class);
        when(chat.getUsername()).thenReturn("Alice");
        when(chat.getMessage()).thenReturn("<font color='blue'>Hello <b>XMage</b>!</font>");
        when(chat.getTime()).thenReturn(new Date(1_700_000_000_000L));

        JsonObject chatJson = ViewTranslator.translateChatMessage("lobby", chat);
        assertEquals("chat_message", chatJson.get("type").getAsString());
        assertEquals("Hello XMage !", chatJson.get("text").getAsString());

        // DeckList -> DeckCardLists
        JsonObject deckJson = new JsonObject();
        deckJson.addProperty("name", "Burn");
        deckJson.addProperty("format", "commander");
        deckJson.addProperty("commander", "Chandra, Fire of Kaladesh");
        JsonArray mainboard = new JsonArray();
        JsonObject boltEntry = new JsonObject();
        boltEntry.addProperty("name", "Lightning Bolt");
        boltEntry.addProperty("quantity", 4);
        boltEntry.addProperty("set_code", "M10");
        mainboard.add(boltEntry);
        deckJson.add("mainboard", mainboard);
        deckJson.add("sideboard", new JsonArray());

        DeckCardLists xmageDeck = ViewTranslator.translateDeckList(deckJson);
        assertEquals("Burn", xmageDeck.getName());
        assertEquals(4, xmageDeck.getCards().size());
        assertEquals("Lightning Bolt", xmageDeck.getCards().get(0).getCardName());
        assertEquals(1, xmageDeck.getSideboard().size());
        assertEquals("Chandra, Fire of Kaladesh", xmageDeck.getSideboard().get(0).getCardName());

        assertEquals(ManaType.RED, ViewTranslator.parseManaType("R"));
        assertEquals(ManaType.BLUE, ViewTranslator.parseManaType("u"));
        assertEquals(ManaType.COLORLESS, ViewTranslator.parseManaType("C"));
    }
}
