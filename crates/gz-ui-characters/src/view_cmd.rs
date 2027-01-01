//! `characters.view`: the tab for whoever looks at it. Anything to show opens the tab on it;
//! without one it only reports. The data is the character files themselves (`asset.check`).

use std::sync::Arc;

use gz_app::{ShellState, on_ui};
use gz_base::Origin;
use gz_characters::Characters;
use gz_editor::{CmdError, Editor, Registry, Reply, Spec, json};
use gz_ui_forms::call::{is_open, open_tab};
use schemars::JsonSchema;
use serde::Deserialize;

use crate::characters::{self, CharactersDoc, SavePlan, Then, problems_of, run_save};

/// The pickers of the form `characters.view show=` puts up.
const SHOWN_PICKERS: [&str; 13] = [
    "base",
    "visual",
    "icon",
    "community",
    "rank",
    "dialog",
    "sells",
    "buys",
    "life_class",
    "life_may_die",
    "life_calling",
    "life_home",
    "life_succession",
];

fn characters_doc(shell: &mut ShellState) -> Option<&mut CharactersDoc> {
    shell
        .document_mut(characters::TAB)
        .and_then(|d| d.as_any_mut())
        .and_then(|a| a.downcast_mut::<CharactersDoc>())
}

/// What settling the selection asks for next.
enum Step {
    Done,
    NotFound,
    Unsaved(Vec<String>),
    Save(Box<SavePlan>),
}

fn gone() -> CmdError {
    CmdError::new("refused", "the Characters tab closed meanwhile")
}

#[derive(Debug, Default, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct CharactersView {
    /// Selects the character with this id.
    #[serde(default)]
    select: Option<String>,
    /// Selects the character of this file (project-relative).
    #[serde(default)]
    path: Option<String>,
    /// Saves the edits in progress before another character is selected.
    #[serde(default)]
    save: bool,
    /// Drops the edits in progress before another character is selected.
    #[serde(default)]
    discard: bool,
    /// Puts a picker of the form up to be looked at: base, visual, icon, community, rank,
    /// dialog, sells, buys, life_class, life_may_die, life_calling, life_home, life_succession.
    #[serde(default)]
    show: Option<String>,
    /// Opens the tab without selecting anything.
    #[serde(default)]
    open: bool,
}

pub(crate) fn register(reg: &mut Registry) {
    reg.area("characters", "The module's own characters: the tab that edits them");
    reg.cmd(
        Spec::view(
            "characters.view",
            "Puts the Characters tab up on a character, or a picker of its form, and answers what it shows.",
        )
        .example("select=courier")
        .destroys_with(&["discard"]),
        characters_view,
    );
}

pub(crate) async fn characters_view(ed: Arc<Editor>, a: CharactersView, origin: Origin) -> Reply {
    if ed.project_opt().is_none() {
        return Err(CmdError::no_project());
    }
    let id = a.select.filter(|v| !v.is_empty());
    let path = a.path.filter(|v| !v.is_empty());
    let (save, discard) = (a.save, a.discard);
    // a picker of the form put up to be looked at, never to act
    let show = a.show.filter(|v| !v.is_empty());
    if let Some(name) = &show
        && !SHOWN_PICKERS.contains(&name.as_str())
    {
        return Err(CmdError::invalid(format!("show must be one of: {}", SHOWN_PICKERS.join(", "))));
    }
    // anything to show opens the tab on it; without one this only looks
    if id.is_some() || path.is_some() || show.is_some() || a.open {
        open_tab(&ed, characters::TAB, origin).await?;
    }
    if !is_open(&ed, characters::TAB).await? {
        return Ok(characters::closed_json());
    }
    // the files as they are now: a write over MCP may have come after the tab last looked (edits
    // in progress stay)
    let svc = Characters::of(&ed).await?;
    let roster = svc.fresh_roster().await;
    let module = svc.manifest().snapshot().manifest().map(|m| m.id.clone()).unwrap_or_default();
    let (want_id, want_path) = (id.clone(), path.clone());
    let (r, m) = (roster.clone(), module.clone());
    let step = on_ui(&ed, move |shell, _| {
        let doc = characters_doc(shell).ok_or_else(gone)?;
        doc.take_roster(r, m);
        if want_id.is_none() && want_path.is_none() {
            return Ok(Step::Done);
        }
        let Some(index) = doc.find(want_id.as_deref(), want_path.as_deref()) else {
            return Ok(Step::NotFound);
        };
        if Some(index) != doc.sel && doc.is_dirty() {
            // the caller decides what happens to edits in progress: MCP never asks
            if save {
                return doc.save_plan().map(|p| Step::Save(Box::new(p))).map_err(|e| {
                    CmdError::new("refused", format!("the edited character was not saved: {e}"))
                });
            }
            if !discard {
                return Ok(Step::Unsaved(doc.dirty_names()));
            }
            doc.discard_edits();
        }
        let index = doc.find(want_id.as_deref(), want_path.as_deref());
        if index != doc.sel {
            doc.select(index);
        }
        Ok(Step::Done)
    })
    .await?;
    match step {
        Step::Done => {}
        Step::NotFound => {
            let what = match (&id, &path) {
                (Some(id), _) => format!("'{id}'"),
                (None, Some(p)) => format!("at {p}"),
                (None, None) => String::new(),
            };
            return Err(CmdError::not_found(format!(
                "no character {what} (asset.find refs_to=<id> names the files)"
            )));
        }
        Step::Unsaved(names) => {
            return Err(CmdError::unsaved(json!(names)).with_data(
                json!({ "dirty": names, "note": "save=true or discard=true settles the edits first" }),
            ));
        }
        Step::Save(plan) => {
            let file = run_save(&ed, *plan)
                .await
                .map_err(|e| CmdError::new("refused", format!("the edited character was not saved: {e}")))?;
            let roster = svc.fresh_roster().await;
            on_ui(&ed, move |shell, _| {
                let doc = characters_doc(shell).ok_or_else(gone)?;
                doc.saved(Ok(file), Then::Nothing, None);
                doc.take_roster(roster, module);
                let index = doc.find(id.as_deref(), path.as_deref());
                if index != doc.sel {
                    doc.select(index);
                }
                Ok(())
            })
            .await?;
        }
    }
    // the problems of the character the tab shows now, resolved against its base
    let input = on_ui(&ed, |shell, _| {
        Ok(characters_doc(shell).and_then(|d| d.validation_input().map(|i| (i, d.is_dirty()))))
    })
    .await?;
    let problems = match input {
        Some(((roster, sel, edit), dirty)) if sel.is_some() || dirty => {
            problems_of(&ed, roster, sel, edit).await
        }
        _ => Vec::new(),
    };
    on_ui(&ed, move |shell, ctx| {
        let active = shell.active() == characters::TAB;
        let doc = characters_doc(shell).ok_or_else(gone)?;
        doc.set_problems(problems);
        if let Some(name) = show {
            gz_ui::menu::show_popup(ctx, &format!("character.{name}"));
        }
        ctx.request_repaint();
        Ok(doc.view_json(active))
    })
    .await
}
