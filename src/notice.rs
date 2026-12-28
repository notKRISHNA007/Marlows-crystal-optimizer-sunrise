//! The original's `OptOutNotice`: the same words, colours and hover.

use mod_api::text::TextStyle;
use mod_api::{ClientHost, Text, TextHover};

pub fn show(host: &mut dyn ClientHost) {
    if let Err(error) = host.chat_line(message()) {
        log::warn!("[MarlowCrystal] could not show the opt-out notice: {error:?}");
    }
}

fn style(color: &str, hover: Option<&Text>) -> TextStyle {
    // TextStyle is non_exhaustive, so it cannot be written as a literal.
    let mut style = TextStyle::default();
    style.color = Some(color.into());
    style.hover = hover.map(|text| TextHover::Text(Box::new(text.clone())));
    style
}

fn colored(text: &str, color: &str) -> Text {
    Text::literal(text).with_style(style(color, None))
}

fn message() -> Text {
    let hover = Text::literal("")
        .append(colored("Why is this disabled?\n", "aqua"))
        .append(colored(
            "• This server has requested Marlow's Crystal Optimizer to be disabled.\n",
            "gray",
        ))
        .append(colored(
            "• This may be to enforce server rules or avoid compatibility issues.\n",
            "gray",
        ))
        .append(colored(
            "\nThis only applies while you are connected to this server.",
            "dark_gray",
        ));

    // The prefix's root carries the hover, so its children inherit it.
    Text::literal("[")
        .with_style(style("gray", Some(&hover)))
        .append(colored("Marlow's Crystal Optimizer", "aqua"))
        .append(colored("] ", "gray"))
        .append(
            Text::literal("Optimizer disabled on this server.")
                .with_style(style("red", Some(&hover))),
        )
}
