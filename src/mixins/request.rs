// The door the hooks use into the game. With no request pending, the setter runs as it always did.
fn marlow_request(game: &mut crate::game::ClientGame<'_>) -> ::core::ops::ControlFlow<()> {
    let ::core::option::Option::Some(request) = mod_marlowcrystal::crystals::take_request() else {
        return ::core::ops::ControlFlow::Continue(());
    };
    crate::game::native_hooks::client_options::fnr_marlow::run(game, request);
    ::core::ops::ControlFlow::Break(())
}
