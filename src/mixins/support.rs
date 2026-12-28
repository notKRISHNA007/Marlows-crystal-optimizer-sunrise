use mod_api::{CrosshairTarget, EntityRef};
use mod_marlowcrystal::crystals::{self, Effect, Pick, Request, Swap};
use sunrise_core::position::BlockPos;
use sunrise_gameplay_common::game::game_mode_common::GameModeCommonGameExt1 as _;

use crate::game::ClientGame;
use crate::game::client_side::pick_entity::CrosshairDecision;

// A block no chunk can hold. The game drops a prediction here once the server acknowledges its sequence, and settling
// it changes nothing, which is how an acknowledgement is heard without a slot on the function that receives it.
fn marker(sequence: i32) -> [i32; 3] {
    [i32::MAX, i32::MAX, sequence]
}

pub fn run(game: &mut ClientGame<'_>, request: Request) {
    match request {
        Request::Restore => restore(game),
        Request::PutBack => put_back(game),
        Request::Place { pos, off_hand } => crystals::answer(places_over_hidden(game, pos, off_hand)),
        Request::Acknowledgements => acknowledgements(game),
        Request::Attack => {
            restore(game);
            acknowledgements(game);
            attack_started(game);
        }
        Request::UseHand { off_hand } => {
            if !off_hand {
                restore(game);
                acknowledgements(game);
                use_started(game);
            }
            hand_tried(game, off_hand);
        }
    }
}

fn write_back(game: &mut ClientGame<'_>, swap: &mut Swap) {
    if let Some(original) = swap.put_back(game.client.client_pick.taken) {
        game.client.client_pick.result = original.result;
        game.client.client_pick.entity_metadata = original.metadata;
    }
}

fn restore(game: &mut ClientGame<'_>) {
    if let Some(mut swap) = crystals::take_swap() {
        write_back(game, &mut swap);
    }
}

fn put_back(game: &mut ClientGame<'_>) {
    if let Some(mut swap) = crystals::swap() {
        write_back(game, &mut swap);
        crystals::set_swap(swap);
    }
}

fn new_swap(game: &ClientGame<'_>, crystal_base: Option<CrosshairTarget>) -> Swap {
    let original = Pick {
        result: game.client.client_pick.result,
        metadata: game.client.client_pick.entity_metadata,
    };
    Swap::new(original, crystal_base, game.client.client_pick.taken)
}

fn acknowledgements(game: &mut ClientGame<'_>) {
    for sequence in crystals::kept_sequences() {
        // Only a block action sent after the hit can tell a rejected hit apart.
        let later = sequence.saturating_add(1);
        if game
            .client
            .remote
            .as_ref()
            .is_some_and(|r| !r.predictions.contains_key(&marker(later)))
        {
            crystals::acknowledged(later);
        }
    }
}

fn crystal<'a>(
    game: &'a ClientGame<'_>,
    target: Option<CrosshairTarget>,
) -> Option<&'a sunrise_gameplay_common::game::dragon_common::Crystal> {
    let Some(CrosshairTarget::Entity { entity, .. }) = target else {
        return None;
    };
    game.common
        .entities
        .crystals
        .iter()
        .find(|c| c.id == entity.id())
}

// The pick the game aims with, run again with the hidden crystals left out, so an entity behind one still wins.
fn behind_kept_crystal(game: &ClientGame<'_>) -> Option<CrosshairTarget> {
    // Only a stored pick can be swapped; a server's ray has none.
    if game.common.player.is_none() || game.common.spectator() || !game.uses_stored_pick() {
        return None;
    }
    let aimed = crystal(game, game.crosshair_target())?;
    if !crystals::is_hidden(aimed.id, aimed.join.get()) {
        return None;
    }
    match crystals::see_past(|| game.compute_crosshair_decision()) {
        CrosshairDecision::Entity(hit) => Some(CrosshairTarget::Entity {
            entity: EntityRef::new(game.common.native_lifecycle.epoch()?, hit.id),
            point: hit.point,
        }),
        CrosshairDecision::Block(hit) => game.crosshair_block_target(hit),
        CrosshairDecision::Miss => None,
    }
}

fn publish(game: &mut ClientGame<'_>, mut swap: Swap, result: CrosshairTarget) {
    swap.published();
    crystals::set_swap(swap);
    game.publish_client_pick(Some(result));
}

fn attack_started(game: &mut ClientGame<'_>) {
    crystals::struck(None);
    if !crystals::is_enabled() || crystals::is_opted_out() {
        return;
    }
    if let Some(next) = behind_kept_crystal(game)
        && crystal(game, Some(next)).is_some()
    {
        let swap = new_swap(game, None);
        publish(game, swap, next);
    }
    break_if_possible(game);
}

// CrystalBreaker: decided before the hit, confirmed when its packet is sent.
fn break_if_possible(game: &mut ClientGame<'_>) {
    let Some(aimed) = crystal(game, game.crosshair_target()) else {
        return;
    };
    let (id, join) = (aimed.id, aimed.join.get());
    // The server silently ignores hits on entities outside the world border.
    let inside = game
        .common
        .border
        .contains(aimed.position.x.floor(), aimed.position.z.floor());
    if !inside || !breaks_crystal(game) {
        return;
    }
    if let Some(remote) = game.client.remote.as_mut() {
        let sequence = remote.sequence;
        let state = game.common.world.block(i32::MAX, i32::MAX, sequence.saturating_add(1));
        remote
            .predictions
            .entry(marker(sequence.saturating_add(1)))
            .or_insert(crate::game::client_side::remote_client::break_prediction::Prediction {
                sequence: sequence.saturating_add(1),
                state,
                player_pos: [0.0; 3],
                removed_entity: None,
                group: None,
            });
        crystals::struck(Some((id, join, sequence)));
    }
}

fn breaks_crystal(game: &mut ClientGame<'_>) -> bool {
    // attack_damage is not synced, so a server's player has no instance of it; its value is then the player's default.
    let Some(player) = game.common.player.as_ref() else {
        return false;
    };
    let base = player
        .attributes
        .key("minecraft:attack_damage")
        .and_then(|key| {
            player
                .attributes
                .value(Some(key), sunrise_world::attribute_map::ValueKind::Base)
                .ok()
        })
        .unwrap_or(1.0);
    let weapon = game.common.held().map_or(0.0, |stack| {
        sunrise_sim::item_attributes::attribute_modifiers(stack, game.common.res.items())
            .iter()
            .filter(|row| {
                row.attribute == "minecraft:attack_damage"
                    && sunrise_sim::living_attributes::modifier_applies(&row.slot, "mainhand")
            })
            .map(|row| row.amount)
            .sum()
    });
    let effect = |id: &str| {
        game.common
            .potions
            .effects
            .list
            .iter()
            .find(|e| e.id == id)
            .map(|e| Effect {
                duration: e.duration,
                amplifier: e.amplifier,
            })
    };
    crystals::breaks_crystal(base, weapon, effect("strength"), effect("weakness"))
}

fn is_crystal(stack: Option<&sunrise_items::items::ItemStack>) -> bool {
    stack.is_some_and(|s| &*s.item == "minecraft:end_crystal")
}

fn holds_crystal(game: &ClientGame<'_>, off_hand: bool) -> bool {
    if off_hand {
        is_crystal(game.common.offhand.as_ref())
    } else {
        is_crystal(game.common.held())
    }
}

// What EndCrystalItem.useOn asks of the block before it looks for entities.
fn takes_crystal(game: &ClientGame<'_>, pos: BlockPos) -> bool {
    let facts = game.common.res.facts();
    let base = &facts.get(game.common.world.block(pos.x, pos.y, pos.z)).name;
    matches!(&**base, "minecraft:obsidian" | "minecraft:bedrock")
        && facts.is_air(game.common.world.block(pos.x, pos.y + 1, pos.z))
}

fn use_started(game: &mut ClientGame<'_>) {
    if !crystals::is_enabled()
        || crystals::is_opted_out()
        || !is_crystal(game.common.held()) && !is_crystal(game.common.offhand.as_ref())
    {
        return;
    }
    let Some(base @ CrosshairTarget::Block { pos, .. }) = behind_kept_crystal(game) else {
        return;
    };
    if !takes_crystal(game, pos) {
        return;
    }
    // The crosshair only changes once a hand with a crystal is tried.
    crystals::set_swap(new_swap(game, Some(base)));
}

// The game tries the main hand and then the off hand against one pick, so a hand that does not hold an end crystal
// still meets the hidden crystal.
fn hand_tried(game: &mut ClientGame<'_>, off_hand: bool) {
    let Some(mut swap) = crystals::swap() else {
        return;
    };
    let Some(base) = swap.crystal_base else {
        return;
    };
    if swap.is_stale(game.client.client_pick.taken) {
        crystals::take_swap();
        return;
    }
    let holds = holds_crystal(game, off_hand);
    if holds {
        publish(game, swap, base);
    } else {
        write_back(game, &mut swap);
        crystals::set_swap(swap);
    }
}

// The hook this answers is only reached where the game's own end crystal arm would be.
fn places_over_hidden(game: &ClientGame<'_>, pos: [i32; 3], off_hand: bool) -> bool {
    if !crystals::is_enabled() || crystals::is_opted_out() {
        return false;
    }
    let base = BlockPos::new(pos[0], pos[1], pos[2]);
    if !holds_crystal(game, off_hand) || !takes_crystal(game, base) {
        return false;
    }

    let player = game
        .common
        .player
        .as_ref()
        .filter(|_| !game.common.spectator())
        .map(|p| {
            let (lo, hi) = (p.bounds().min_position(), p.bounds().max_position());
            ([lo.x, lo.y, lo.z], [hi.x, hi.y, hi.z], false)
        });
    let crystals_in = game.common.entities.crystals.iter().map(|c| {
        let p = c.position;
        (
            [p.x - 1.0, p.y, p.z - 1.0],
            [p.x + 1.0, p.y + 2.0, p.z + 1.0],
            crystals::is_hidden(c.id, c.join.get()),
        )
    });
    let mobs = game.common.entities.mobs.iter().map(|m| {
        let (p, w, h) = (m.core.position, f64::from(m.width()) / 2.0, f64::from(m.height()));
        ([p.x - w, p.y, p.z - w], [p.x + w, p.y + h, p.z + w], false)
    });
    crystals::only_hidden_in_the_way(pos, crystals_in.chain(mobs).chain(player))
}
