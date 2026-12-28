//! The original's `ServerSession`, driven by Sunrise's hooks.
//!
//! The opt-out lasts until disconnect. A backend switch behind a proxy logs in again on the
//! same connection, so logging in must never reset it.

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use mod_api::{ClientHost, ClientPacket, Identifier, ServerboundPlayPacket};

use crate::ID;
use crate::notice;
use crate::protocol::{self, Incoming};

static OPTED_OUT: AtomicBool = AtomicBool::new(false);
static NOTIFIED: AtomicBool = AtomicBool::new(false);
/// Whether this connection was told that the mod is here.
static ANNOUNCED: AtomicBool = AtomicBool::new(false);
static NOTICE_DUE: Mutex<Option<Instant>> = Mutex::new(None);

const NOTICE_DELAY: Duration = Duration::from_secs(2);

pub fn is_opted_out() -> bool {
    OPTED_OUT.load(Ordering::Relaxed)
}

/// `client_player_logging_in`: the connection is already in play here, after each login.
pub fn logging_in(host: &mut dyn ClientHost) {
    ANNOUNCED.store(false, Ordering::Relaxed);
    if host.on(ID) {
        announce(host);
    }
}

fn announce(host: &mut dyn ClientHost) {
    ANNOUNCED.store(true, Ordering::Relaxed);
    let singleplayer = host
        .client_session()
        .client_server()
        .is_some_and(|server| server.integrated_local);
    // Fabric announces its receivers on its own; Sunrise announces none for us.
    send(host, protocol::REGISTER, &protocol::register());
    if !singleplayer {
        send(host, protocol::VERSION, &protocol::version());
    }
}

/// `client_packet`: play phase only, so a configuration-phase opt-out is ignored as in the original.
///
/// An opt-out counts even while the player has the mod switched off, or switching it back on would get around it.
pub fn packet(host: &mut dyn ClientHost, packet: &ClientPacket<'_>) {
    let Some(payload) = packet.custom_payload else {
        return;
    };
    match protocol::decode(payload.channel, payload.data) {
        Some(Incoming::OptOut) => {
            OPTED_OUT.store(true, Ordering::Relaxed);
            if !NOTIFIED.swap(true, Ordering::Relaxed) {
                set_notice_due(Some(Instant::now() + NOTICE_DELAY));
            }
            send(host, protocol::OPT_OUT_ACK, &[]);
        }
        // The answer says the mod is active.
        Some(Incoming::Challenge(_)) if !host.on(ID) => {}
        Some(Incoming::Challenge(id)) => {
            send(host, protocol::CHALLENGE_RESPONSE, &protocol::challenge_response(id));
        }
        Some(Incoming::Malformed) => log::warn!(
            "[MarlowCrystal] ignored {} with {} bytes",
            payload.channel,
            payload.data.len()
        ),
        None => {}
    }
}

/// `client_tick_post`: shows the notice once its delay has passed.
pub fn tick(host: &mut dyn ClientHost) {
    if host.local_player().is_none() {
        return;
    }
    // Switched on again after joining without it.
    if !ANNOUNCED.load(Ordering::Relaxed) && host.on(ID) {
        announce(host);
    }

    let due = {
        let mut due = NOTICE_DUE.lock().unwrap_or_else(|e| e.into_inner());
        due.take_if(|at| Instant::now() >= *at).is_some()
    };
    if due {
        notice::show(host);
    }
}

/// `client_player_logging_out`: every way of leaving, whatever phase the connection is in.
pub fn logging_out() {
    OPTED_OUT.store(false, Ordering::Relaxed);
    NOTIFIED.store(false, Ordering::Relaxed);
    ANNOUNCED.store(false, Ordering::Relaxed);
    // Or a quick rejoin would be told another server's news.
    set_notice_due(None);
}

fn set_notice_due(at: Option<Instant>) {
    *NOTICE_DUE.lock().unwrap_or_else(|e| e.into_inner()) = at;
}

/// A raw payload: `payload_handlers` channels exist only between Sunrise peers.
fn send(host: &mut dyn ClientHost, channel: &str, data: &[u8]) {
    let Ok(id) = Identifier::parse(protocol::CUSTOM_PAYLOAD) else {
        return;
    };
    let packet = ServerboundPlayPacket::new(id, protocol::custom_payload(channel, data));
    if let Err(error) = host.send_packet(packet) {
        log::warn!("[MarlowCrystal] could not send {channel}: {error:?}");
    }
}
