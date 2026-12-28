//! Marlow's Crystal Optimizer for Sunrise: a port of Marlow's Crystal Optimizer
//! (https://modrinth.com/mod/marlow-crystal-optimizer) by Bram and Marlow.
//!
//! A crystal you break is hidden at once instead of when the server's answer arrives. It is never removed: the
//! server removes it, or it shows again. Hiding it and aiming past it have no hook, so those parts are the mixins
//! in `sunrise-mod.toml`; their helpers in `src/mixins/` call `crystals`.

mod notice;
mod protocol;
mod session;
mod settings;
mod update;
mod version;

use mod_api::{
    self, ClientHost, ClientPacketEvent, ClientPlayerLoggingInEvent, ClientPlayerLoggingOutEvent, ClientSetupContext,
    ClientSetupEvent, ClientTickPostEvent, Hooks, Host, Registrar, RegistrationContext, SettingChangedEvent,
};

pub const ID: &str = "marlowcrystal";

#[derive(Default)]
struct Marlowcrystal;

#[mod_api::sunrise_mod]
impl Hooks for Marlowcrystal {
    fn register(&self, r: &mut dyn Registrar, cx: &RegistrationContext) {
        version::log_start(cx.game_version());
        settings::register(r);
    }

    fn client_setup(&self, context: &mut dyn ClientSetupContext, _event: &mut ClientSetupEvent) {
        settings::load(context);
        update::start(context.game_version());
    }

    fn setting_changed(&self, host: &dyn Host, event: &mut SettingChangedEvent<'_>) {
        settings::changed(event.key, event.value);
        update::settings_saved(host.game_version());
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

    fn client_tick_post(&self, host: &mut dyn ClientHost, _event: &mut ClientTickPostEvent) {
        session::tick(host);
    }
}
