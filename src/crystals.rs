//! The state and the entry points of the hidden crystals.
//!
//! The prebuilt game gives no replacement slot to the functions that handle a click, so the port does not mix into
//! them. It acts from the hooks the game calls on the click path, and reaches the game's internals through one mixin
//! (mixins/request.rs) that a hook triggers by calling a client setter while a request is pending.
//!
//! No lock is held while the game runs: the game calls back into these while it picks and draws.

use std::cell::Cell;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};

use mod_api::{
    BlockClick, ClientHost, ClientPacket, CrosshairTarget, Hand, HostSide, InteractionAttempt,
    InteractionKey, InteractionKeyMappingTriggeredEvent, LogicalSide, UsePhase,
};

pub use crate::attack_damage::{Effect, breaks_crystal};
pub use crate::kept::only_hidden_in_the_way;
use crate::kept::{CrystalId, KeptCrystals};
use crate::{session, settings};

/// What a hook asks the mixin to do with the game it was lent.
#[derive(Clone, Copy, Debug)]
pub enum Request {
    Attack,
    UseHand {
        off_hand: bool,
    },
    /// Release what the server has acknowledged.
    Acknowledgements,
    /// End the click's swap.
    Restore,
    /// The click has read the block: put the crosshair back, but remember the swap.
    PutBack,
    /// Whether only hidden crystals keep an end crystal off this block, answered with `answer`.
    Place {
        pos: [i32; 3],
        off_hand: bool,
    },
}

/// The stored crosshair pick, as the game keeps it.
#[derive(Clone, Copy)]
pub struct Pick {
    pub result: Option<CrosshairTarget>,
    pub metadata: (bool, bool),
}

pub type Swap = crate::kept::Swap<Pick, CrosshairTarget>;

static KEPT: Mutex<KeptCrystals> = Mutex::new(KeptCrystals::new());
// Spares the lock in the pick and the draw, which run many times a frame.
static ANY_KEPT: AtomicBool = AtomicBool::new(false);
static MISSING_MIXIN_LOGGED: AtomicBool = AtomicBool::new(false);
static SWAP: Mutex<Option<Swap>> = Mutex::new(None);
// The crystal the attack being made will break, kept once its packet really goes out.
static STRUCK: Mutex<Option<(CrystalId, i32)>> = Mutex::new(None);

thread_local! {
    static REQUEST: Cell<Option<Request>> = const { Cell::new(None) };
    static ANSWER: Cell<bool> = const { Cell::new(false) };
    static BUILDING: Cell<bool> = const { Cell::new(false) };
    static SEEING_PAST: Cell<bool> = const { Cell::new(false) };
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

fn run(host: &mut dyn ClientHost, request: Request) {
    REQUEST.set(Some(request));
    // Any setter the mixin replaced would do: it takes the request and returns before the setter's own body.
    host.set_session_view_bobbing(None);
    if REQUEST.take().is_some() && !MISSING_MIXIN_LOGGED.swap(true, Ordering::Relaxed) {
        log::error!("[MarlowCrystal] The request mixin did not run; crystals are not optimized");
    }
}

pub fn take_request() -> Option<Request> {
    REQUEST.take()
}

/// `client_tick_pre`: a crystal kept during a tick stays hidden for that tick and the 29 after it.
pub fn ticked(host: &mut dyn ClientHost) {
    if !crate::enabled() {
        // Entries stop ageing while the mod is off, so none may outlive it.
        *lock(&KEPT) = KeptCrystals::new();
        ANY_KEPT.store(false, Ordering::Relaxed);
        return;
    }

    if host.local_player().is_none() || host.is_paused() {
        return;
    }

    let any = {
        let mut kept = lock(&KEPT);
        kept.ticked();
        let any = !kept.nothing_kept();
        ANY_KEPT.store(any, Ordering::Relaxed);
        any
    };
    if any {
        run(host, Request::Acknowledgements);
    }
}

/// `interaction_key_mapping_triggered`: the attack or the hand's use is about to read the crosshair.
pub fn interaction(host: &mut dyn ClientHost, event: &InteractionKeyMappingTriggeredEvent) {
    let request = match event.key {
        // CrystalBreaker and attackStarted are the click's; a held button only goes on mining.
        InteractionKey::Attack if event.attempt == InteractionAttempt::Press => Request::Attack,
        InteractionKey::Use => Request::UseHand {
            off_hand: event.hand == Hand::Off,
        },
        // Picking and mining must see the crosshair as it was.
        _ => Request::Restore,
    };
    run(host, request);
}

/// `client_packet_send`: the server is being told of the hit.
pub fn packet_sent(packet: &ClientPacket<'_>) {
    if !crate::enabled() || packet.id.path() != "attack" {
        return;
    }

    let struck = lock(&STRUCK).take();
    if let Some((crystal, sequence)) = struck {
        keep(crystal.id, crystal.join, sequence);
    }
}

/// `client_tick_post`: nothing later in the tick may see a swapped crosshair.
pub fn tick_ended(host: &mut dyn ClientHost) {
    struck(None);
    if lock(&SWAP).is_some() {
        run(host, Request::Restore);
    }
}

/// `right_click_block`: the block the click uses is read by now, so the crosshair goes back before the tick's mining
/// looks at it.
pub fn block_clicked(host: HostSide<'_>) {
    let swapped = lock(&SWAP).is_some();
    if let HostSide::Client(host) = host
        && swapped
    {
        run(host, Request::PutBack);
    }
}

/// `use_item_on_block`: true where the game's own end crystal check would fail only for hidden crystals, so that the
/// caller answers Success and the game swings after its packet.
pub fn places_over_hidden(host: HostSide<'_>, click: &BlockClick<'_>, phase: UsePhase) -> bool {
    let off_hand = click.hand == Hand::Off;
    let HostSide::Client(host) = host else {
        return false;
    };
    if phase != UsePhase::ItemAfterBlock || click.side != LogicalSide::Client || !any_hidden() {
        return false;
    }

    ANSWER.set(false);
    run(
        host,
        Request::Place {
            pos: click.pos,
            off_hand,
        },
    );
    ANSWER.take()
}

pub fn answer(places: bool) {
    ANSWER.set(places);
}

pub fn is_opted_out() -> bool {
    session::is_opted_out()
}

pub fn is_enabled() -> bool {
    crate::enabled()
}

pub fn keep(id: u32, join: u64, sequence: i32) {
    if !crate::enabled() {
        return;
    }

    let mut kept = lock(&KEPT);
    kept.keep(CrystalId { id, join }, sequence);
    ANY_KEPT.store(true, Ordering::Relaxed);
}

pub fn struck(crystal: Option<(u32, u64, i32)>) {
    *lock(&STRUCK) = crystal.map(|(id, join, sequence)| (CrystalId { id, join }, sequence));
}

/// The block sequences current when the kept crystals were hit.
pub fn kept_sequences() -> Vec<i32> {
    lock(&KEPT).sequences()
}

pub fn acknowledged(sequence: i32) {
    if !crate::enabled() {
        return;
    }

    let mut kept = lock(&KEPT);
    kept.acknowledged(sequence);
    ANY_KEPT.store(!kept.nothing_kept(), Ordering::Relaxed);
}

pub fn any_hidden() -> bool {
    ANY_KEPT.load(Ordering::Relaxed) && crate::enabled()
}

pub fn is_hidden(id: u32, join: u64) -> bool {
    any_hidden() && lock(&KEPT).is_hidden(CrystalId { id, join })
}

/// Hidden from what is drawn, which Keep Render turns off.
pub fn is_hidden_from_view(id: u32, join: u64) -> bool {
    is_hidden(id, join) && !settings::keep_render()
}

/// Whether the pick being run leaves this crystal out.
pub fn is_seen_past(id: u32, join: u64) -> bool {
    SEEING_PAST.get() && is_hidden(id, join)
}

/// A hidden crystal still stands in every entity lookup, the way the server still holds it, except inside this.
pub fn see_past<T>(lookup: impl FnOnce() -> T) -> T {
    struct Reset;
    impl Drop for Reset {
        fn drop(&mut self) {
            SEEING_PAST.set(false);
        }
    }

    SEEING_PAST.set(true);
    let _reset = Reset;
    lookup()
}

/// Runs `build` unless it is already running on this thread, and says whether it did.
pub fn build_once(build: impl FnOnce()) -> bool {
    if BUILDING.get() {
        return false;
    }

    struct Reset;
    impl Drop for Reset {
        fn drop(&mut self) {
            BUILDING.set(false);
        }
    }

    BUILDING.set(true);
    let _reset = Reset;
    build();
    true
}

pub fn set_swap(swap: Swap) {
    *lock(&SWAP) = Some(swap);
}

pub fn swap() -> Option<Swap> {
    *lock(&SWAP)
}

/// The swap to undo, whether or not the mod is still on.
pub fn take_swap() -> Option<Swap> {
    lock(&SWAP).take()
}
