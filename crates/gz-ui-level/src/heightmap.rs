//! Import Height Map (`Import Height Map###dlg.heightmap`, M): the heights of a picture as the
//! voxel terrain's ground. The picture is read on the IO pool as it is picked and the dialog says
//! what came of it; Import runs `scene.voxels action=import`, one undo step. The picture is
//! copied into the scene's folder and the import is an edit of the terrain like any other: a
//! changed picture changes the ground.

use std::path::PathBuf;
use std::sync::Arc;

use egui::Ui;
use gz_app::{DialogDesc, DocCx, ShellBuilder};
use gz_editor::{Editor, SmolStr, Value, json};
use gz_scene::objects::voxels;
use gz_scene::{SceneMode, SceneService};
use gz_ui::grid::{self, PathAction};
use gz_ui::text::{self, Clip};
use gz_ui::{Dialog, DialogSize, Kind, PropFlags, PropertyGrid, Tone, Tx, state, tr};
use gz_voxel::{EXTENSIONS, RAW_EXTENSIONS};
use parking_lot::Mutex;

use crate::local::args;

/// What a picked picture is.
#[derive(Clone, Debug, PartialEq)]
struct Picture {
    size: [u32; 2],
    /// Its lowest and highest value: shares of black to white, or metres.
    values: [f32; 2],
    metres: bool,
}

/// Where the picture lies.
const OVER: [&str; 3] = ["The Terrain Takes Its Size", "All of the Terrain", "A Part of the Terrain"];

#[derive(Debug)]
struct Form {
    open: bool,
    file: String,
    /// The width and height of a raw file that is no square.
    pixels: [i32; 2],
    /// What was read last, and what it was read from.
    read: Option<Result<Picture, String>>,
    read_of: (String, [i32; 2]),
    reading: bool,
    low: f32,
    high: f32,
    over: usize,
    cell: f32,
    at: [f32; 2],
    size: [f32; 2],
    falloff: f32,
    material: Option<String>,
    busy: bool,
    error: Option<String>,
}

impl Default for Form {
    fn default() -> Self {
        Self {
            open: false,
            file: String::new(),
            pixels: [0, 0],
            read: None,
            read_of: Default::default(),
            reading: false,
            low: 0.0,
            high: 64.0,
            over: 0,
            cell: 1.0,
            at: [0.0; 2],
            size: [128.0; 2],
            falloff: 8.0,
            material: None,
            busy: false,
            error: None,
        }
    }
}

impl Form {
    fn raw(&self) -> bool {
        let ext =
            std::path::Path::new(self.file.trim()).extension().map(|e| e.to_string_lossy().to_lowercase());
        ext.is_some_and(|e| RAW_EXTENSIONS.contains(&e.as_str()))
    }

    fn asked_pixels(&self) -> Option<[u32; 2]> {
        let of = |v: i32| u32::try_from(v).ok().filter(|v| *v > 1);
        self.raw().then_some(()).and_then(|()| Some([of(self.pixels[0])?, of(self.pixels[1])?]))
    }

    /// The heights it makes, lowest and highest.
    fn heights(&self, p: &Picture) -> [f32; 2] {
        if p.metres {
            return p.values;
        }
        let at = |v: f32| self.low + (self.high - self.low) * v;
        let (a, b) = (at(p.values[0]), at(p.values[1]));
        [a.min(b), a.max(b)]
    }

    /// The call that does it.
    fn call(&self, p: &Picture) -> gz_editor::Args {
        let mut a = args(&[("action", json!("import")), ("file", json!(self.file.trim()))]);
        let mut put = |k: &str, v: Value| {
            a.insert(k.into(), v);
        };
        if !p.metres {
            put("low", json!(self.low));
            put("high", json!(self.high));
        }
        match self.over {
            0 => put("cell", json!(self.cell)),
            2 => {
                put("position", json!([self.at[0], 0.0, self.at[1]]));
                put("size", json!(self.size));
                put("falloff", json!(self.falloff));
            }
            _ => {}
        }
        if let Some(px) = self.asked_pixels() {
            put("pixels", json!(px));
        }
        if let Some(m) = &self.material {
            put("material", json!(m));
        }
        a
    }
}

/// The form: an `Editor` service (the dialog lives as long as the window).
#[derive(Default)]
struct Import(Mutex<Form>);

fn form(editor: &Editor) -> Arc<Import> {
    editor.services.get_or_init(Import::default)
}

/// Puts the dialog up, as it was left.
pub(crate) fn ask(editor: &Editor) {
    let f = form(editor);
    let mut f = f.0.lock();
    f.open = true;
    f.error = None;
    // the file may be another one by now
    f.read = None;
    f.read_of = Default::default();
    editor.exec.wake().ping();
}

fn scene(editor: &Editor) -> Option<Arc<SceneService>> {
    editor.project_opt()?.services.get::<SceneService>().filter(|s| s.store.snapshot().valid)
}

/// Reads the picture when it is another one than the last.
fn read(editor: &Arc<Editor>, f: &mut Form) {
    let of = (f.file.trim().to_owned(), f.pixels);
    if f.reading || f.read_of == of || of.0.is_empty() {
        return;
    }
    f.read_of = of.clone();
    f.reading = true;
    f.read = None;
    let pixels = f.asked_pixels();
    let folder = scene(editor).and_then(|s| s.store.snapshot().meta.file.clone());
    let ed = editor.clone();
    editor.exec.spawn_io(move || {
        let given = PathBuf::from(&of.0);
        let path = match folder {
            Some(scene) if given.is_relative() => gz_scene::format::folder_of(&scene).join(given),
            _ => given,
        };
        let found = gz_voxel::read_picture(&path, pixels).map(|h| Picture {
            size: h.size,
            values: h.range(),
            metres: h.metres,
        });
        let f = form(&ed);
        let mut f = f.0.lock();
        f.reading = false;
        f.read = Some(found);
        drop(f);
        ed.exec.wake().ping();
    });
}

fn start(editor: &Arc<Editor>, a: gz_editor::Args) {
    let ed = editor.clone();
    let origin = editor.ui_origin();
    editor.exec.spawn(async move {
        let reply = ed.call("scene.voxels", a, origin).await;
        let ok = reply.get("ok").and_then(Value::as_bool) == Some(true);
        if ok {
            // what it made is there to be shaped
            let _ = ed.call("scene.mode", args(&[("mode", json!(SceneMode::Sculpt.word()))]), origin).await;
        }
        let f = form(&ed);
        let mut f = f.0.lock();
        f.busy = false;
        if ok {
            f.open = false;
        } else {
            f.error =
                Some(reply.get("error").and_then(Value::as_str).unwrap_or("The import failed.").to_owned());
        }
        drop(f);
        ed.exec.wake().ping();
    });
}

fn number(
    g: &mut grid::Grid<'_>,
    label: &'static str,
    help: &'static str,
    v: &mut f32,
    speed: f32,
    unit: &'static str,
) {
    let unit = if unit.is_empty() { Tx::EMPTY } else { Tx::ctx("unit", unit) };
    g.row(label, help, PropFlags::NONE, 0, |ui| grid::number(ui, v, speed, &unit));
}

fn pair(g: &mut grid::Grid<'_>, labels: [&'static str; 2], help: &'static str, v: &mut [f32; 2]) {
    let [a, b] = v;
    number(g, labels[0], help, a, 0.5, "m");
    number(g, labels[1], help, b, 0.5, "m");
}

#[allow(clippy::too_many_lines)]
fn draw(ui: &mut Ui, cx: &mut DocCx<'_>) {
    let editor = cx.editor.clone();
    let st = form(&editor);
    let mut held = st.0.lock();
    let f = &mut *held;
    if !f.open {
        return;
    }
    let svc = scene(&editor);
    let snap = svc.as_ref().map(|s| s.store.snapshot());
    let terrain = snap.as_ref().and_then(|s| voxels::of(s)).map(|(_, spec)| spec.clone());
    let refused = snap.as_ref().is_some_and(|s| s.meta.base.is_set());
    let unsaved = snap.as_ref().is_some_and(|s| s.meta.file.is_none());
    if terrain.is_none() {
        f.over = 0;
    }
    read(&editor, f);
    let picture = f.read.clone().and_then(Result::ok);
    let why: Tx<'static> = if snap.is_none() {
        "Open a scene first.".into()
    } else if refused {
        "A level of the game keeps its ground.".into()
    } else if unsaved {
        "Save the scene first: its height maps lie in its folder.".into()
    } else if f.busy {
        "The height map is being laid already.".into()
    } else if f.reading {
        "The picture is being read.".into()
    } else if picture.is_none() {
        "Pick a height map first.".into()
    } else {
        Tx::EMPTY
    };
    let (can, busy) = (why.is_empty(), f.busy);
    let (mut open, mut browse, mut go, mut cancel) = (true, false, false, false);
    Dialog::new("Import Height Map", "dlg.heightmap", DialogSize::M).show(
        ui,
        &mut open,
        |ui| {
            let _ = text::prose(
                ui,
                "The heights of a picture as the ground of the voxel terrain. The picture is copied beside the scene; paint over it or change it later, and the ground follows.",
            );
            ui.add_space(8.0);
            PropertyGrid::new("heightmap").show(ui, |g| {
                let action = g.row(
                    "Picture",
                    "A 16-bit PNG, a TIFF or a raw file (.raw, .r16, .r32)",
                    PropFlags::REQUIRED,
                    0,
                    |ui| grid::path_field(ui, "file", &mut f.file, false),
                );
                browse = action == Some(PathAction::Browse);
                match &f.read {
                    _ if f.reading => {
                        g.block(|ui| state::busy_line(ui, "Reading the picture..."));
                    }
                    Some(Ok(p)) => {
                        g.row("Size", "The picture's pixels", PropFlags::READ_ONLY, 0, |ui| {
                            let of = if p.metres { tr!("{w} x {h} pixels, heights in metres", w = p.size[0], h = p.size[1]) } else { tr!("{w} x {h} pixels", w = p.size[0], h = p.size[1]) };
                            grid::read_only(ui, of, Clip::End);
                        });
                    }
                    Some(Err(why)) => g.message(Tone::Error, Tx::ui(format!("The picture {why}"))),
                    None => {}
                }
                if f.raw() {
                    for (i, (label, help)) in [
                        ("Pixels Across", "The width of a raw file that is no square, 0 to leave it"),
                        ("Pixels Down", "The height of a raw file that is no square, 0 to leave it"),
                    ]
                    .into_iter()
                    .enumerate()
                    {
                        g.row(label, help, PropFlags::NONE, 0, |ui| {
                            grid::integer(ui, &mut f.pixels[i], 1.0, Tx::EMPTY)
                        });
                    }
                }
                if !picture.as_ref().is_some_and(|p| p.metres) {
                    number(g, "Lowest", "The height of the picture's black, metres", &mut f.low, 0.5, "m");
                    number(g, "Highest", "The height of the picture's white, metres", &mut f.high, 0.5, "m");
                }
                if terrain.is_some() {
                    g.row("Lies Over", "How much of the terrain it is laid on", PropFlags::NONE, 0, |ui| {
                        grid::combo(ui, "over", &mut f.over, &OVER)
                    });
                }
                match f.over {
                    0 => number(
                        g,
                        "Metres per Pixel",
                        "The distance from one pixel of the picture to the next",
                        &mut f.cell,
                        0.05,
                        "m",
                    ),
                    2 => {
                        pair(g, ["Middle X", "Middle Z"], "Where the middle of the picture lies", &mut f.at);
                        pair(g, ["Along X", "Along Z"], "How far the picture reaches", &mut f.size);
                        number(
                            g,
                            "Fades Over",
                            "How far past its edge it fades into the ground",
                            &mut f.falloff,
                            0.5,
                            "m",
                        );
                    }
                    _ => {}
                }
                if let Some(spec) = &terrain {
                    let names: Vec<Tx<'static>> = std::iter::once(Tx::from("As It Is"))
                        .chain(spec.materials.iter().map(|m| Tx::raw(m.name.clone())))
                        .collect();
                    let now = f.material.as_ref().and_then(|n| spec.materials.iter().position(|m| m.name == *n));
                    let mut cur = now.map_or(0, |i| i + 1);
                    g.row("Material", "What the changed ground is made of", PropFlags::NONE, 0, |ui| {
                        if grid::combo(ui, "material", &mut cur, &names) {
                            f.material = cur.checked_sub(1).map(|i| spec.materials[i].name.clone());
                        }
                    });
                }
                if let Some(p) = &picture {
                    let [low, high] = f.heights(p);
                    let m = |v: f32| grid::format_number(f64::from(v), 1);
                    g.row("Makes", "The ground the picture makes", PropFlags::READ_ONLY, 0, |ui| {
                        let of = match f.over {
                            0 => tr!(
                                "{w} x {l} m of ground, {low} to {high} m high",
                                w = m((p.size[0].saturating_sub(1)) as f32 * f.cell),
                                l = m((p.size[1].saturating_sub(1)) as f32 * f.cell),
                                low = m(low),
                                high = m(high)
                            ),
                            _ => tr!("Ground {low} to {high} m high", low = m(low), high = m(high)),
                        };
                        grid::read_only(ui, of, Clip::End);
                    });
                }
            });
            if let Some(e) = &f.error {
                ui.add_space(6.0);
                text::status(ui, Tone::Error, Tx::ui(e.clone()));
            }
        },
        |foot| {
            if busy {
                foot.busy("Laying the height map...");
            }
            go = foot.button("Import", Kind::Primary, true, can, why);
            cancel = foot.button("Cancel", Kind::Secondary, false, true, "");
        },
    );
    if browse {
        let exts: Vec<&str> = EXTENSIONS.iter().chain(RAW_EXTENSIONS).copied().collect();
        let mut request =
            gz_ui::file_dialog::FileRequest::open("Pick a Height Map").filter("Height maps", &exts);
        if let Some(dir) = std::path::Path::new(f.file.trim()).parent().filter(|p| p.is_absolute()) {
            request = request.in_folder(dir);
        }
        let ed = editor.clone();
        let asker = crate::tools::asker(&editor);
        let picked = gz_ui::file_dialog::pick(&editor.exec, Some(ui.ctx()), asker, request, move |file| {
            form(&ed).0.lock().file = file.display().to_string();
            ed.exec.wake().ping();
        });
        if let Err(line) = picked {
            editor.log.finding(&line);
        }
    }
    if go && let Some(p) = &picture {
        f.busy = true;
        f.error = None;
        start(&editor, f.call(p));
    }
    f.open = open && !cancel;
}

pub(crate) fn install(b: &mut ShellBuilder) {
    b.dialog(DialogDesc {
        id: SmolStr::new("heightmap"),
        window: SmolStr::new("Import Height Map###dlg.heightmap"),
        needs_project: true,
        open: Box::new(|cx| {
            ask(cx.editor);
            Ok(())
        }),
        draw: Box::new(draw),
    });
}
