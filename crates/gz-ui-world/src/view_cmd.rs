//! `world.view`: the tab for whoever looks at it. Anything to show opens the tab on it; without one
//! it only reports. The data is `world.info` / `world.set`.

use std::sync::Arc;

use gz_app::{ShellState, on_ui};
use gz_base::Origin;
use gz_editor::{CmdError, Editor, Registry, Reply, Spec};
use gz_ui_forms::call::open_tab;
use gz_world::{StartKit, World, WorldService};
use schemars::JsonSchema;
use serde::Deserialize;

use crate::world::{self, WorldDoc};

fn world_doc(shell: &mut ShellState) -> Option<&mut WorldDoc> {
    shell.document_mut(world::TAB).and_then(|d| d.as_any_mut()).and_then(|a| a.downcast_mut::<WorldDoc>())
}

#[derive(Debug, Default, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct WorldView {
    /// Opens or closes the problems drawer: open or close.
    #[serde(default)]
    drawer: Option<String>,
    /// The level the Transitions table shows.
    #[serde(default)]
    level: Option<String>,
    /// The Transitions table's filter.
    #[serde(default)]
    filter: Option<String>,
    /// Unfolds More.
    #[serde(default)]
    more: bool,
    /// Puts a pick list up to be looked at: add_level (Applies On) or add_area_level (Playable
    /// Area). Needs a linked game, whose levels it lists; `ui.audit` lists the rows it offers.
    #[serde(default)]
    show: Option<String>,
    /// Opens the tab.
    #[serde(default)]
    open: bool,
}

pub(crate) fn register(reg: &mut Registry) {
    reg.cmd(
        Spec::view("world.view", "Puts the World Rules tab up - its drawer, a level of its transitions, a list of levels - and answers what it shows.")
            .example("more=true"),
        world_view,
    );
}

pub(crate) async fn world_view(ed: Arc<Editor>, a: WorldView, origin: Origin) -> Reply {
    // what it asks for is under More
    let show = a.show.filter(|v| !v.is_empty());
    if show.as_deref().is_some_and(|v| v != world::SHOW_ADD_LEVEL && v != world::SHOW_ADD_AREA_LEVEL) {
        return Err(CmdError::invalid(world::show_error()));
    }
    let more = a.more || a.level.is_some() || a.filter.is_some() || show.is_some();
    if ed.project_opt().is_none() {
        return Err(CmdError::no_project());
    }
    let drawer = a.drawer.filter(|d| !d.is_empty());
    if drawer.as_deref().is_some_and(|d| d != "open" && d != "close") {
        return Err(CmdError::invalid("drawer must be open or close"));
    }
    let level = a.level.filter(|l| !l.is_empty());
    let filter = a.filter;
    let svc = WorldService::of(&ed).await?;
    if let Some(level) = &level {
        let game = svc.game().await;
        if !game.level_exists(level) {
            return Err(CmdError::new(
                "refused",
                format!("the linked game has no level '{level}' (world.lookup lists them)"),
            ));
        }
    }
    // the lists of levels come from the linked game
    if show.is_some() && !svc.game().await.ok {
        return Err(CmdError::new("refused", "no game is linked: the levels to pick come from it"));
    }
    // anything to set opens the tab on it; without one this only looks
    if drawer.is_some() || level.is_some() || filter.is_some() || show.is_some() || a.open {
        open_tab(&ed, world::TAB, origin).await?;
    }
    let _ = svc.manifest().sync().await;
    let snap = svc.manifest().snapshot();
    let problems = match snap.doc() {
        Some(doc) => svc.problems(&ed, &World::parse(doc), &StartKit::parse(doc)).await.1,
        None => Vec::new(),
    };
    let kept = problems.clone();
    let answer = on_ui(&ed, move |shell, ctx| {
        if more {
            world::open_more(ctx);
        }
        let active = shell.active() == world::TAB;
        let Some(doc) = world_doc(shell) else { return Ok(world::closed_json(&problems)) };
        if let Some(d) = drawer {
            doc.set_drawer(d == "open");
        }
        if let Some(l) = level {
            doc.set_level(&l);
        }
        if let Some(f) = filter {
            doc.set_filter(&f);
        }
        if let Some(name) = &show {
            doc.show_list(ctx, name).map_err(|e| CmdError::new("refused", e))?;
        }
        ctx.request_repaint();
        Ok(doc.view_json(active, &problems))
    })
    .await;
    match answer {
        Ok(v) => Ok(v),
        // without a window there is no tab: it reports as closed
        Err(e) if e.code == "no_window" => Ok(world::closed_json(&kept)),
        Err(e) => Err(e),
    }
}
