//! Marlow's Crystal Optimizer for Sunrise: a port of Marlow's Crystal Optimizer
//! (https://modrinth.com/mod/marlow-crystal-optimizer) by Bram and Marlow.
//!
//! A crystal you break is hidden at once instead of when the server's answer arrives. It is never removed: the
//! server removes it, or it shows again. Hiding it and aiming past it have no hook, so those parts are the mixins
//! in `sunrise-mod.toml`; their helpers in `src/mixins/` call `crystals`.

mod attack_damage;
pub mod crystals;
mod kept;
mod notice;
mod protocol;
mod session;
mod settings;
mod update;
mod version;

use std::sync::atomic::{AtomicBool, Ordering};

use mod_api::{
    ClientHost, ClientPacketEvent, ClientPacketSendEvent, ClientPlayerLoggingInEvent, ClientPlayerLoggingOutEvent,
    ClientSetupContext, ClientSetupEvent, ClientTickPostEvent, ClientTickPreEvent, Flow, Hooks, Host, HostSide,
    InteractionKeyMappingTriggeredEvent, InteractionResult, Registrar, RegistrationContext, RightClickBlockEvent,
    SettingChangedEvent, UseItemOnBlockEvent,
};

pub const ID: &str = "marlowcrystal";

// Options > Mods can switch a mod off while the game runs, and the mixins have no host to ask.
static ENABLED: AtomicBool = AtomicBool::new(false);

pub fn enabled() -> bool {
    ENABLED.load(Ordering::Relaxed)
}

#[derive(Default)]
struct Marlowcrystal;

#[mod_api::sunrise_mod]
impl Hooks for Marlowcrystal {
    fn register(&self, r: &mut dyn Registrar, cx: &RegistrationContext) {
        version::log_start(cx.game_version());
        settings::register(r);
    }

    fn client_setup(&self, context: &mut dyn ClientSetupContext, _event: &mut ClientSetupEvent) {
        ENABLED.store(context.on(ID), Ordering::Relaxed);
        settings::load(context);
        if enabled() {
            update::start(context.game_version());
        }
    }

    fn setting_changed(&self, host: &dyn Host, event: &mut SettingChangedEvent<'_>) {
        settings::changed(event.key, event.value);
        if host.on(ID) {
            update::settings_saved(host.game_version());
        }
    }

    fn client_player_logging_in(&self, host: &mut dyn ClientHost, _event: &mut ClientPlayerLoggingInEvent) {
        session::logging_in(host);
    }

    fn client_player_logging_out(&self, _host: &mut dyn ClientHost, _event: &mut ClientPlayerLoggingOutEvent) {
        session::logging_out();
    }

    fn client_packet(&self, host: &mut dyn ClientHost, event: &mut ClientPacketEvent<'_>) {
        session::packet(host, &event.packet);
    }

    fn client_tick_pre(&self, host: &mut dyn ClientHost, _event: &mut ClientTickPreEvent) {
        ENABLED.store(host.on(ID), Ordering::Relaxed);
        crystals::ticked(host);
    }

    fn client_tick_post(&self, host: &mut dyn ClientHost, _event: &mut ClientTickPostEvent) {
        crystals::tick_ended(host);
        session::tick(host);
    }

    fn interaction_key_mapping_triggered(
        &self,
        host: &mut dyn ClientHost,
        event: &mut InteractionKeyMappingTriggeredEvent,
    ) -> Flow {
        crystals::interaction(host, event);
        Flow::Continue
    }

    fn client_packet_send(&self, _host: &dyn ClientHost, event: &mut ClientPacketSendEvent<'_>) -> Flow {
        crystals::packet_sent(&event.packet);
        Flow::Continue
    }

    // Also when another mod cancelled the click: the crosshair still has to go back.
    #[listener(receive_cancelled)]
    fn right_click_block(&self, host: HostSide<'_>, _event: &mut RightClickBlockEvent<'_>) -> Flow {
        crystals::block_clicked(host);
        Flow::Continue
    }

    fn use_item_on_block(&self, host: HostSide<'_>, event: &mut UseItemOnBlockEvent<'_>) -> Flow {
        if crystals::places_over_hidden(host, event.click, event.phase) {
            *event.cancellation_result = InteractionResult::Success;
            return Flow::Cancel;
        }
        Flow::Continue
    }
}
