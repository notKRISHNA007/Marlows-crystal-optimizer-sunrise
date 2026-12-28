// TODO: debug hitboxes still show a hidden crystal; their function has no replacement slot.
// ClientLevel.entitiesForRendering: a hidden crystal is left out of what is drawn, beam and all.
// The function's `?` rules out a RETURN point, so this calls it again and filters what that call built.
fn marlow_draw(
    lists: EntityLists<'_>,
    extra: &DrawExtras<'_>,
    runs: &mut Vec<DrawRun>,
) -> ::core::ops::ControlFlow<()> {
    if !mod_marlowcrystal::crystals::any_hidden() {
        return ::core::ops::ControlFlow::Continue(());
    }
    let built = mod_marlowcrystal::crystals::build_once(|| {
        draw_runs(
            lists,
            DrawExtras {
                local_player: extra.local_player,
                dragon: extra.dragon,
                crystals: extra.crystals,
                general: extra.general,
            },
            runs,
        );
    });
    if !built {
        return ::core::ops::ControlFlow::Continue(());
    }
    for run in ::core::mem::take(runs) {
        if run.family != DrawFamily::Crystal {
            runs.push(run);
            continue;
        }
        // The draw indexes the crystals by these ranges, so a hidden one splits its run.
        let mut start = run.range.start;
        for index in run.range.clone() {
            if extra.crystals.get(index).is_some_and(|c| {
                mod_marlowcrystal::crystals::is_hidden_from_view(c.id, c.join.get())
            }) {
                if start < index {
                    runs.push(DrawRun {
                        family: DrawFamily::Crystal,
                        range: start..index,
                    });
                }
                start = index + 1;
            }
        }
        if start < run.range.end {
            runs.push(DrawRun {
                family: DrawFamily::Crystal,
                range: start..run.range.end,
            });
        }
    }
    ::core::ops::ControlFlow::Break(())
}
