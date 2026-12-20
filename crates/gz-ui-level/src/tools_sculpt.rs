//! The Sculpt mode's panel: the brush over the voxel terrain, the terrain's edits - every stroke
//! is one, in the order they are laid on each other - and the terrain itself. The brush is the
//! viewport's (`gz_ui_viewport::set_sculpt`); what changes the terrain is `scene.voxels` and the
//! store's [`Change`], one undo step each.

use std::sync::Arc;

use egui::Ui;
use gz_editor::{Editor, Value, json};
use gz_scene::objects::voxels::{self, Change};
use gz_scene::{SceneCmd, SceneService, SceneState};
use gz_ui::grid::{self, Grid};
use gz_ui::rows::{Col, Table, cell_text};
use gz_ui::text::{self, Clip};
use gz_ui::{Button, Font, Icon, Kind, PropFlags, PropertyGrid, Section, Tone, Tx, palette, tr};
use gz_ui_viewport::{SculptBrush, SculptTool};
use gz_voxel::{Edit, Op, Place, Spec};

use crate::local::{args, run};
use crate::tools_bulk::BulkPanels;

/// The tools in the panel's two rows.
const TOOLS: [(&str, &[SculptTool]); 2] = [
    (
        "On the Ground",
        &[
            SculptTool::Raise,
            SculptTool::Flatten,
            SculptTool::Smooth,
            SculptTool::Noise,
            SculptTool::Ramp,
            SculptTool::Paint,
        ],
    ),
    ("In Space", &[SculptTool::Dig, SculptTool::Fill, SculptTool::Coat, SculptTool::Soften]),
];

fn title(t: SculptTool) -> &'static str {
    match t {
        SculptTool::Raise => "Raise",
        SculptTool::Flatten => "Flatten",
        SculptTool::Smooth => "Smooth",
        SculptTool::Noise => "Noise",
        SculptTool::Ramp => "Ramp",
        SculptTool::Paint => "Paint",
        SculptTool::Dig => "Dig",
        SculptTool::Fill => "Fill",
        SculptTool::Coat => "Coat",
        SculptTool::Soften => "Soften",
    }
}

/// What a drag of the tool does, under the tools.
fn hint(t: SculptTool) -> &'static str {
    match t {
        SculptTool::Raise => "Drag to raise the ground; Ctrl lowers it, Shift smooths.",
        SculptTool::Flatten => {
            "Drag to level the ground to the height where the stroke began; Shift smooths."
        }
        SculptTool::Smooth => "Drag to smooth the ground.",
        SculptTool::Noise => "Drag to make the ground uneven; Shift smooths.",
        SculptTool::Ramp => "Drag from where a slope begins to where it ends.",
        SculptTool::Paint => "Drag to paint the picked material; Shift smooths.",
        SculptTool::Dig => "Drag to dig a ball out: caves and tunnels too; Ctrl fills, Shift rounds.",
        SculptTool::Fill => "Drag to put matter in; Ctrl digs, Shift rounds.",
        SculptTool::Coat => "Drag to give walls and ceilings the picked material.",
        SculptTool::Soften => "Drag to round edges, walls and ceilings.",
    }
}

/// The materials as a combo's choices: the first leaves what is there.
fn material_names(spec: &Spec) -> Vec<Tx<'static>> {
    std::iter::once(Tx::from("As It Is"))
        .chain(spec.materials.iter().map(|m| Tx::raw(m.name.clone())))
        .collect()
}

fn material_row(
    g: &mut Grid<'_>,
    key: &str,
    spec: &Spec,
    now: Option<&str>,
    set: &mut Option<Option<String>>,
) {
    let names = material_names(spec);
    let mut cur = now.and_then(|n| spec.materials.iter().position(|m| m.name == n)).map_or(0, |i| i + 1);
    g.row("Material", "What the changed ground is made of", PropFlags::NONE, 0, |ui| {
        if grid::combo(ui, key, &mut cur, &names) {
            *set = Some(cur.checked_sub(1).map(|i| spec.materials[i].name.clone()));
        }
    });
}

/// Sends a change of the terrain, one undo step.
fn post(editor: &Arc<Editor>, svc: &SceneService, change: Change) {
    svc.store.post(SceneCmd::Voxels { change: Box::new(change), merge: None }, editor.ui_origin());
}

/// The panel.
pub(crate) fn panel(
    ui: &mut Ui,
    editor: &Arc<Editor>,
    svc: &Arc<SceneService>,
    snap: &Arc<gz_store::Snap<SceneState>>,
    panels: &mut BulkPanels,
) {
    let Some((object, spec)) = voxels::of(snap) else {
        let refused = voxels::refused(snap).filter(|_| snap.meta.base.is_set());
        text::status(
            ui,
            Tone::Muted,
            match refused {
                Some(_) => "A level of the game keeps its ground. Place a Terrain to change it in places.",
                None => "No voxel terrain yet: start with flat ground, or with a height map.",
            },
        );
        if refused.is_none() {
            ui.add_space(6.0);
            ui.horizontal_wrapped(|ui| {
                if Button::new("Add Terrain")
                    .primary()
                    .tip("Flat ground of 256 x 256 metres at the middle of the level")
                    .show(ui)
                    .clicked()
                {
                    run(
                        editor,
                        "scene.place",
                        args(&[("kind", json!("voxels")), ("position", json!([0, 0, 0]))]),
                    );
                }
                import_button(ui, editor);
            });
        }
        return;
    };
    if let Some(why) = svc.library.ground_missing() {
        text::status(ui, Tone::Warning, Tx::ui(why.to_string()));
        ui.add_space(4.0);
    }
    brush(ui, editor, spec, panels);
    ui.add_space(6.0);
    edits(ui, editor, svc, spec, panels);
    ui.add_space(6.0);
    let open = Section::new("sculpt.terrain", "Terrain").show(ui).open;
    if open {
        text::status(
            ui,
            Tone::Muted,
            tr!(
                "{w} x {l} m, voxels of {v} m",
                w = grid::format_number(f64::from(spec.size.x), 1),
                l = grid::format_number(f64::from(spec.size.y), 1),
                v = grid::format_number(f64::from(spec.voxel), 2)
            ),
        );
        ui.horizontal_wrapped(|ui| {
            import_button(ui, editor);
            if Button::new("Materials and Size")
                .tip("Selects the terrain: Details holds its materials, its size and its voxels")
                .show(ui)
                .clicked()
            {
                run(editor, "scene.select", args(&[("objects", json!([object.name.as_str()]))]));
            }
        });
    }
}

fn import_button(ui: &mut Ui, editor: &Arc<Editor>) {
    if Button::new("Import Height Map...")
        .tip("The heights of a picture: a 16-bit PNG, a TIFF or a raw file")
        .show(ui)
        .clicked()
    {
        crate::heightmap::ask(editor);
    }
}

fn brush(ui: &mut Ui, editor: &Arc<Editor>, spec: &Spec, panels: &mut BulkPanels) {
    let mut b = gz_ui_viewport::sculpt(editor);
    let was = b.clone();
    for (row, tools) in TOOLS {
        text::label(ui, row, Font::Small, palette(ui.ctx()).text_secondary, Clip::End);
        ui.horizontal_wrapped(|ui| {
            for t in tools {
                if Button::new(title(*t)).kind(Kind::Ghost).checked(b.tool == *t).show(ui).clicked() {
                    b.tool = *t;
                }
            }
        });
    }
    text::status(ui, Tone::Muted, hint(b.tool));
    let mut send = None;
    let mut material = None;
    PropertyGrid::new("tools").show(ui, |g| {
        panels.local_number_row(
            g,
            "sculpt.radius",
            "Brush Size",
            "How far round the pointer the brush reaches, metres ([ and ])",
            b.radius,
            0.1,
            "m",
            &mut send,
        );
        if !matches!(b.tool, SculptTool::Coat | SculptTool::Soften) {
            panels.local_number_row(
                g,
                "sculpt.falloff",
                "Falloff",
                "How much of the brush fades towards its edge, 0 to 1",
                b.falloff,
                0.01,
                "",
                &mut send,
            );
        }
        if matches!(b.tool, SculptTool::Raise | SculptTool::Noise) {
            panels.local_number_row(
                g,
                "sculpt.amount",
                "Height",
                "How far one stroke moves the ground, metres",
                b.amount,
                0.05,
                "m",
                &mut send,
            );
        }
        if b.tool == SculptTool::Noise {
            panels.local_number_row(
                g,
                "sculpt.scale",
                "Hill Size",
                "How wide the hills of the noise are, metres",
                b.scale,
                0.1,
                "m",
                &mut send,
            );
        }
        if has_strength(b.tool) {
            panels.local_number_row(
                g,
                "sculpt.strength",
                "Strength",
                "How much of the way a stroke goes, 0 to 1",
                b.strength,
                0.01,
                "",
                &mut send,
            );
        }
        if !matches!(b.tool, SculptTool::Smooth | SculptTool::Soften) {
            material_row(g, "sculpt.material", spec, b.material.as_deref(), &mut material);
        }
    });
    if let Some((key, v)) = send {
        let to = match key {
            "sculpt.radius" => &mut b.radius,
            "sculpt.falloff" => &mut b.falloff,
            "sculpt.amount" => &mut b.amount,
            "sculpt.scale" => &mut b.scale,
            _ => &mut b.strength,
        };
        *to = v;
    }
    if let Some(m) = material {
        b.material = m.map(Into::into);
    }
    if b.tool.needs_material() && b.material.is_none() {
        text::status(ui, Tone::Required, "Pick the material to paint with.");
    }
    if b != was {
        gz_ui_viewport::set_sculpt(editor, b);
    }
}

fn has_strength(t: SculptTool) -> bool {
    matches!(
        t,
        SculptTool::Flatten | SculptTool::Smooth | SculptTool::Ramp | SculptTool::Paint | SculptTool::Soften
    )
}

// ---------------------------------------------------------------- the edits

fn op_title(e: &Edit) -> &'static str {
    match &e.op {
        Op::Raise { amount } if *amount < 0.0 => "Lower",
        Op::Raise { .. } => "Raise",
        Op::Flatten { .. } => "Flatten",
        Op::Smooth { .. } => "Smooth",
        Op::Noise { .. } => "Noise",
        Op::Ramp { .. } => "Ramp",
        Op::Paint { .. } => "Paint",
        Op::Heightmap { .. } => "Height Map",
        Op::Dig => "Dig",
        Op::Fill => "Fill",
        Op::Coat => "Coat",
        Op::Soften { .. } => "Soften",
        Op::Unread { .. } => "Not Read",
    }
}

/// Where an edit works, or the picture it lays.
fn where_of(e: &Edit) -> Tx<'static> {
    if let Some(p) = e.op.picture() {
        return Tx::raw(p.file.clone());
    }
    let at = |p: glam::Vec3| {
        format!("{}, {}", grid::format_number(f64::from(p.x), 0), grid::format_number(f64::from(p.z), 0))
    };
    match &e.place {
        Place::Everywhere => "All of the terrain".into(),
        Place::Round { at: p, .. } | Place::Rect { at: p, .. } => Tx::raw(at(*p)),
        Place::Path { points, .. } => match (points.first(), points.last()) {
            (Some(a), Some(b)) => Tx::raw(format!("{} \u{2026} {}", at(*a), at(*b))),
            _ => Tx::EMPTY,
        },
    }
}

const COLUMNS: [Col<'static>; 3] = [Col::new("No.", 40.0), Col::new("Edit", 84.0), Col::new("Where", 120.0)];

fn edits(ui: &mut Ui, editor: &Arc<Editor>, svc: &Arc<SceneService>, spec: &Spec, panels: &mut BulkPanels) {
    let n = spec.edits.len();
    let open = Section::new("sculpt.edits", "Edits")
        .count(Tx::raw(n.to_string()))
        .tip("Every stroke is one edit; they are laid on each other from the first to the last")
        .show(ui)
        .open;
    if !open {
        return;
    }
    if n == 0 {
        text::status(ui, Tone::Muted, "No edits yet: the ground is flat.");
        return;
    }
    let world = svc.library.ground();
    let left_out = |i: usize| {
        let w = world.as_ref()?;
        w.refused.iter().find(|(k, _)| *k == i).map(|(_, why)| why.clone())
    };
    let picked = gz_ui_viewport::sculpt_edit(editor).filter(|i| *i < n);
    let height = (n as f32 * (gz_ui::metrics::ROW + 4.0)).min(220.0);
    let ev =
        Table::new("sculpt.edits", &COLUMNS, n).selected(picked).height(height).show(ui, |ui, i, col| {
            // the last is what the author has just done: it stands on top
            let i = n - 1 - i;
            let e = &spec.edits[i];
            match col {
                0 => cell_text(ui, Tx::raw((i + 1).to_string()), true),
                1 => cell_text(ui, op_title(e), left_out(i).is_some()),
                _ => cell_text(ui, where_of(e), true),
            }
        });
    if let Some(row) = ev.clicked {
        gz_ui_viewport::set_sculpt_edit(editor, Some(n - 1 - row));
    }
    if let Some(row) = ev.double_clicked {
        frame(editor, n - 1 - row);
    }
    let Some(i) = picked else {
        text::status(ui, Tone::Muted, "Pick an edit to see where it is and to change it.");
        return;
    };
    ui.horizontal(|ui| {
        if gz_ui::icon_button(ui, Icon::FrameSelection, "Show it in the viewport", false, true).clicked() {
            frame(editor, i);
        }
        let go = |ui: &mut Ui, icon, tip: &'static str, on: bool, to: usize| {
            if gz_ui::icon_button(ui, icon, tip, false, on).clicked() {
                post(editor, svc, Change::Move { from: i, to });
                gz_ui_viewport::set_sculpt_edit(editor, Some(to));
            }
        };
        go(ui, Icon::MoveUp, "Lay it later, over the next one", i + 1 < n, i + 1);
        go(ui, Icon::MoveDown, "Lay it earlier, under the one before", i > 0, i.saturating_sub(1));
        if gz_ui::icon_button(ui, Icon::Delete, "Remove the edit", false, true).clicked() {
            remove(editor, svc, i);
        }
    });
    if let Some(why) = left_out(i) {
        text::status(ui, Tone::Error, Tx::ui(why));
    }
    if let Some(next) = values(ui, spec, &spec.edits[i], panels) {
        post(editor, svc, Change::Set { index: i, edit: Box::new(next) });
    }
}

fn frame(editor: &Arc<Editor>, i: usize) {
    run(editor, "viewport.camera", args(&[("action", json!("focus")), ("edit", json!(i + 1))]));
}

/// Takes an edit out; the one before it is picked.
fn remove(editor: &Arc<Editor>, svc: &SceneService, i: usize) {
    post(editor, svc, Change::Remove(vec![i]));
    gz_ui_viewport::set_sculpt_edit(editor, i.checked_sub(1));
}

/// Edit > Delete in Sculpt mode: the edit picked in the list, never the terrain.
pub(crate) fn delete(editor: &Arc<Editor>, svc: &SceneService) {
    let snap = svc.store.snapshot();
    let n = voxels::of(&snap).map_or(0, |(_, s)| s.edits.len());
    match gz_ui_viewport::sculpt_edit(editor).filter(|i| *i < n) {
        Some(i) => remove(editor, svc, i),
        None => editor.log.info("Pick an edit in the Sculpt panel to remove it."),
    }
}

/// The picked edit's numbers and its material; the edit with the one the author changed.
fn values(ui: &mut Ui, spec: &Spec, e: &Edit, panels: &mut BulkPanels) -> Option<Edit> {
    let mut send = None;
    let mut material = None;
    PropertyGrid::new("tools").show(ui, |g| {
        let mut row = |g: &mut Grid<'_>, key, label, help, v, speed, unit| {
            panels.local_number_row(g, key, label, help, v, speed, unit, &mut send);
        };
        match &e.op {
            Op::Raise { amount } => {
                row(g, "edit.amount", "Height", "How far it moves the ground, metres", *amount, 0.05, "m");
            }
            Op::Noise { amount, scale, .. } => {
                row(g, "edit.amount", "Height", "How high its hills are, metres", *amount, 0.05, "m");
                row(g, "edit.scale", "Hill Size", "How wide its hills are, metres", *scale, 0.1, "m");
            }
            Op::Flatten { height, .. } => {
                row(g, "edit.height", "Height", "The height it levels the ground to", *height, 0.05, "m");
            }
            Op::Heightmap { range: Some([low, high]), .. } => {
                row(g, "edit.low", "Black", "The height of the picture's black, metres", *low, 0.1, "m");
                row(g, "edit.high", "White", "The height of the picture's white, metres", *high, 0.1, "m");
            }
            _ => {}
        }
        if let Place::Round { radius, .. } | Place::Path { radius, .. } = &e.place {
            row(g, "edit.radius", "Radius", "How far it works in full, metres", *radius, 0.05, "m");
        }
        if !matches!(e.place, Place::Everywhere) && !matches!(e.op, Op::Coat | Op::Soften { .. }) {
            row(g, "edit.falloff", "Fades Over", "How far it fades past that, metres", e.falloff, 0.05, "m");
        }
        if let Some(s) = strength_of(&e.op) {
            row(g, "edit.strength", "Strength", "How much of the way it goes, 0 to 1", s, 0.01, "");
        }
        if !matches!(e.op, Op::Smooth { .. } | Op::Soften { .. } | Op::Unread { .. }) {
            material_row(g, "edit.material", spec, e.material.as_deref(), &mut material);
        }
    });
    let mut out = e.clone();
    if let Some(m) = material {
        // what paints needs one
        if m.is_none() && matches!(e.op, Op::Paint { .. } | Op::Coat) {
            return None;
        }
        out.material = m;
        return Some(out);
    }
    let (key, v) = send?;
    if !v.is_finite() {
        return None;
    }
    match (key, &mut out.op, &mut out.place) {
        ("edit.amount", Op::Raise { amount } | Op::Noise { amount, .. }, _) => *amount = v,
        ("edit.scale", Op::Noise { scale, .. }, _) => *scale = v.max(0.1),
        ("edit.height", Op::Flatten { height, .. }, _) => *height = v,
        ("edit.low", Op::Heightmap { range: Some(r), .. }, _) => r[0] = v,
        ("edit.high", Op::Heightmap { range: Some(r), .. }, _) => r[1] = v,
        ("edit.radius", _, Place::Round { radius, .. } | Place::Path { radius, .. }) => *radius = v.max(0.0),
        ("edit.falloff", ..) => out.falloff = v.max(0.0),
        (
            "edit.strength",
            Op::Flatten { strength, .. }
            | Op::Smooth { strength }
            | Op::Ramp { strength }
            | Op::Paint { strength, .. }
            | Op::Heightmap { strength, .. }
            | Op::Soften { strength },
            _,
        ) => *strength = v.clamp(0.0, 1.0),
        _ => return None,
    }
    (out != *e).then_some(out)
}

fn strength_of(op: &Op) -> Option<f32> {
    match op {
        Op::Flatten { strength, .. }
        | Op::Smooth { strength }
        | Op::Ramp { strength }
        | Op::Paint { strength, .. }
        | Op::Heightmap { strength, .. }
        | Op::Soften { strength } => Some(*strength),
        _ => None,
    }
}

/// What `level.view` answers of the panel.
pub(crate) fn state(editor: &Arc<Editor>, snap: &SceneState) -> Value {
    let b: SculptBrush = gz_ui_viewport::sculpt(editor);
    let there = voxels::of(snap).map(|(o, s)| (o.name.to_string(), s.edits.len()));
    json!({
        "tool": b.tool.word(),
        "terrain": there.as_ref().map(|(n, _)| n),
        "edits": there.as_ref().map_or(0, |(_, n)| *n),
        "edit": gz_ui_viewport::sculpt_edit(editor).map(|i| i + 1),
    })
}
