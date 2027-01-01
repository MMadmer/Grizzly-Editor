//! The commands of the previews: `preview.model`, `preview.texture`, `preview.sound`, `preview.mix`
//! and `shot.asset`.
//!
//! A command that changes what a tab draws applies itself, then waits for the frames that show
//! it and reads the tab again: the answer is the frame it asked for.

use std::sync::Arc;
use std::time::Duration;

use base64::Engine;
use gz_app::on_ui;
use gz_editor::{Args, CmdError, Editor, Origin, Registry, Reply, Spec};
use gz_render::{Instance, InstanceFlags, Renderer, View, ViewFlags, build_packet};
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Map, Value, json};

use crate::mix::MixDoc;
use crate::model::{ModelDoc, ModelPreload, Orbit};
use crate::model_load::{ModelSource, load as load_model};
use crate::paths::engine_name;
use crate::pending::Pending;
use crate::sound::SoundDoc;
use crate::tab::{LOAD_WAIT, doc, merge, open_tab, owe_frames};
use crate::texture::{TextureDoc, TexturePreload, parse_channel};
use crate::texture_load::{TexSource, UNREADABLE, UNREADABLE_REPLY, load as load_texture};

fn invalid(text: impl Into<String>) -> CmdError {
    CmdError::invalid(text)
}

// ---- preview.model -----------------------------------------------------------------------------

/// How the model preview lights the model.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
enum Lighting {
    /// A headlight along the view and a key from above, over an ambient.
    Studio,
    /// The textures as they are.
    Unlit,
}

#[derive(Debug, Default, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct ModelParams {
    /// A visual (`dynamics\box\box_1a`) or a library object (`props\box_wood_01`) to show; left
    /// out: the tab open now.
    #[serde(default)]
    name: Option<String>,
    /// In place of name: a model asset of the project (`models/wall.meshasset`), shown as the
    /// scene and the level compiler have it and again whenever its files change.
    #[serde(default)]
    path: Option<String>,
    /// Where `name` is looked for: `library` (the project, the library, then the game - the
    /// default), `project`, or `game` (the linked game's visuals only).
    #[serde(default)]
    source: Option<String>,
    #[serde(default)]
    lighting: Option<Lighting>,
    /// Draws the triangles' edges only.
    #[serde(default)]
    wireframe: Option<bool>,
    /// Draws the skeleton over the model.
    #[serde(default)]
    bones: Option<bool>,
    /// Shows the Details panel.
    #[serde(default)]
    details: Option<bool>,
    /// Frames the model, keeping the angle.
    #[serde(default)]
    frame: bool,
    /// Back to the three-quarter view, framed.
    #[serde(default)]
    reset: bool,
}

/// What the model tab answers: `tab`, `active` and its state.
async fn model_answer(editor: &Arc<Editor>) -> Reply {
    let (active, state) = on_ui(editor, |shell, _| {
        let active = shell.active() == "model";
        let state = doc::<ModelDoc>(shell, "model").map(|d| d.state_json());
        Ok((active, state))
    })
    .await?;
    let mut head = Map::new();
    head.insert("tab".into(), json!("model"));
    head.insert("active".into(), json!(active));
    let tail = state.unwrap_or_else(|| Map::from_iter([("open".to_owned(), json!(false))]));
    Ok(merge(head, tail))
}

async fn preview_model(editor: Arc<Editor>, p: ModelParams, _origin: Origin) -> Reply {
    if p.name.is_some() && p.path.is_some() {
        return Err(invalid("name a model with name= or a model asset with path=, not both"));
    }
    let asset = p.path.as_deref().map(engine_name).filter(|n| !n.is_empty());
    if asset.as_deref().is_some_and(|a| !crate::model_load::is_model_asset(a)) {
        return Err(invalid("path names a model asset of the project (.meshasset)"));
    }
    let name = asset.clone().unwrap_or_else(|| engine_name(p.name.as_deref().unwrap_or_default()));
    let Some(source) = ModelSource::parse(p.source.as_deref().unwrap_or_default()) else {
        return Err(invalid("source takes library, project or game"));
    };
    let source = if asset.is_some() { ModelSource::Project } else { source };
    let lighting = p.lighting.map(|l| usize::from(l == Lighting::Unlit));
    let (wireframe, bones, details) = (p.wireframe, p.bones, p.details);
    let (frame, reset) = (p.frame, p.reset);

    if !name.is_empty() {
        // already showing this one: the tab comes forward
        let (n, s) = (name.clone(), source);
        let showing = on_ui(&editor, move |shell, ctx| {
            let same = doc::<ModelDoc>(shell, "model").is_some_and(|d| d.name() == n && d.source() == s);
            if same {
                shell.activate(ctx, "model");
            }
            Ok(same)
        })
        .await?;
        if !showing {
            let pending = Pending::spawn(&editor.exec, load_model(editor.clone(), name.clone(), source));
            let loaded = pending.wait(LOAD_WAIT).await;
            if source.is_game()
                && loaded.as_ref().is_some_and(|d| d.error == "not found in the linked game install")
            {
                return Err(invalid("not found in the linked game install"));
            }
            editor.services.get_or_init(ModelPreload::default).put(&name, source, pending);
            open_tab(&editor, "model", Some(&name), Some(source.arg())).await?;
        }
    } else {
        let open = on_ui(&editor, |shell, ctx| Ok(shell.activate(ctx, "model"))).await?;
        if !open {
            return model_answer(&editor).await;
        }
    }

    let asked = !name.is_empty()
        || lighting.is_some()
        || wireframe.is_some()
        || bones.is_some()
        || details.is_some()
        || frame
        || reset;
    let (active, drawn, loading) = on_ui(&editor, move |shell, ctx| {
        let frame_nr = ctx.cumulative_frame_nr();
        let active = shell.active() == "model";
        let Some(d) = doc::<ModelDoc>(shell, "model") else { return Err(invalid("no model is open")) };
        d.apply_view(lighting, wireframe, bones, details, frame, reset);
        Ok((active, d.drawn_lately(frame_nr), d.pending()))
    })
    .await?;
    // a tab already open may be reading its model still, or again: the file has just been written
    if let Some(loading) = loading {
        loading.wait(LOAD_WAIT).await;
    }
    if active && (asked || !drawn) {
        // the tab draws once and takes the model; everything it draws is loaded; then a packet
        // made with all of it is drawn, and the frames after that show the picture
        owe_frames(&editor, 2).await;
        let ready = on_ui(&editor, |shell, ctx| {
            let Some(d) = doc::<ModelDoc>(shell, "model") else { return Ok(None) };
            Ok(d.renderer().zip(d.draw_list(ctx)))
        })
        .await?;
        if let Some((renderer, list)) = ready {
            let r = renderer.clone();
            editor.exec.io(move || r.assets().prepare(&list, Duration::from_secs(10))).await;
            let before =
                on_ui(&editor, |shell, _| Ok(doc::<ModelDoc>(shell, "model").map_or(0, |d| d.redraw())))
                    .await?;
            let mut serial = before;
            for _ in 0..30 {
                owe_frames(&editor, 1).await;
                serial = on_ui(&editor, |shell, _| {
                    Ok(doc::<ModelDoc>(shell, "model").map_or(0, |d| d.submitted()))
                })
                .await?;
                if serial > before || !editor.frames.has_window() {
                    break;
                }
            }
            if serial > before {
                editor.exec.io(move || renderer.wait_frame(serial, Duration::from_secs(10)).is_ok()).await;
            }
        }
        owe_frames(&editor, 3).await;
    }
    model_answer(&editor).await
}

// ---- preview.texture ---------------------------------------------------------------------------

/// What `preview.texture` does.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
enum TextureAction {
    /// Answers the tab's state; the view settings given still apply.
    #[default]
    State,
    /// Opens `path` from `source`.
    Open,
    /// Closes the tab.
    Close,
}

#[derive(Debug, Default, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct TextureParams {
    #[serde(default)]
    action: TextureAction,
    /// open: the texture - a project path (`gamedata\textures\ui\x.dds`), a library name
    /// without its extension (`ui\x`) or a game path (`textures\ui\x.dds`).
    #[serde(default)]
    path: Option<String>,
    /// open: `project`, `library` or `game`.
    #[serde(default)]
    source: Option<String>,
    /// `fit`, or a factor (`1` is one texel to one pixel).
    #[serde(default)]
    zoom: Option<String>,
    /// rgba, r, g, b or a.
    #[serde(default)]
    channel: Option<String>,
    /// The mip level shown, from 0.
    #[serde(default)]
    mip: Option<u32>,
    /// Shows the Details panel.
    #[serde(default)]
    details: Option<bool>,
}

async fn texture_answer(editor: &Arc<Editor>) -> Reply {
    let (active, state) = on_ui(editor, |shell, _| {
        let active = shell.active() == "texture";
        let state = doc::<TextureDoc>(shell, "texture").map(|d| d.state_json());
        Ok((active, state))
    })
    .await?;
    let mut head = Map::new();
    head.insert("tab".into(), json!("texture"));
    head.insert("active".into(), json!(active));
    let tail = state.unwrap_or_else(|| Map::from_iter([("open".to_owned(), json!(false))]));
    Ok(merge(head, tail))
}

async fn texture_preview(editor: Arc<Editor>, p: TextureParams, _origin: Origin) -> Reply {
    let mut asked = false;
    match p.action {
        TextureAction::Open => {
            let path = p.path.as_deref().unwrap_or_default().replace('/', "\\");
            let source = TexSource::parse(p.source.as_deref().unwrap_or_default());
            let Some(source) = source.filter(|_| !path.is_empty()) else {
                return Err(invalid("open takes path= and source=project|library|game"));
            };
            let (p, s) = (path.clone(), source);
            let showing = on_ui(&editor, move |shell, ctx| {
                let same = doc::<TextureDoc>(shell, "texture").is_some_and(|d| {
                    d.name() == p && d.source() == s && d.data().is_some_and(|t| t.texture.is_some())
                });
                if same {
                    shell.activate(ctx, "texture");
                }
                Ok(same)
            })
            .await?;
            if !showing {
                let pending =
                    Pending::spawn(&editor.exec, load_texture(editor.clone(), path.clone(), source));
                let loaded = pending.wait(LOAD_WAIT).await;
                editor.services.get_or_init(TexturePreload::default).put(&path, source, pending);
                open_tab(&editor, "texture", Some(&path), Some(source.arg())).await?;
                if let Some(t) = loaded
                    && !t.error.is_empty()
                {
                    return Err(invalid(if t.error == UNREADABLE {
                        UNREADABLE_REPLY.to_owned()
                    } else {
                        t.error.clone()
                    }));
                }
            }
            asked = true;
        }
        TextureAction::Close => {
            let open = on_ui(&editor, |shell, _| Ok(shell.document_mut("texture").is_some())).await?;
            if open {
                let mut a = Args::new();
                a.insert("action".into(), json!("close"));
                a.insert("doc".into(), json!("texture"));
                a.insert("discard".into(), json!(true));
                let _ = editor.call("ui.tab", a, Origin::Mcp).await;
            }
            return texture_answer(&editor).await;
        }
        TextureAction::State => {}
    }
    let open = on_ui(&editor, |shell, _| Ok(shell.document_mut("texture").is_some())).await?;
    if !open {
        return texture_answer(&editor).await;
    }
    let zoom_text = p.zoom.clone().unwrap_or_default();
    let zoom = match zoom_text.as_str() {
        "" => None,
        "fit" => Some(0.0),
        z => Some(z.trim().parse::<f32>().unwrap_or(0.0)),
    };
    let channel_text = p.channel.as_deref().unwrap_or_default();
    let channel = if channel_text.is_empty() {
        None
    } else {
        parse_channel(channel_text).map(Some).unwrap_or(Some(usize::MAX))
    };
    if channel == Some(usize::MAX) || (zoom_text != "fit" && zoom.is_some_and(|z| z <= 0.0 || !z.is_finite()))
    {
        return Err(invalid("zoom is fit or a factor, channel rgba, r, g, b or a"));
    }
    let (mip, details) = (p.mip, p.details);
    asked = asked || zoom.is_some() || channel.is_some() || mip.is_some() || details.is_some();
    let (active, drawn) = on_ui(&editor, move |shell, ctx| {
        let frame_nr = ctx.cumulative_frame_nr();
        let active = shell.active() == "texture";
        let Some(d) = doc::<TextureDoc>(shell, "texture") else { return Err(invalid("no texture is open")) };
        d.apply_view(zoom, mip, channel, details).map_err(invalid)?;
        Ok((active, d.drawn_lately(frame_nr)))
    })
    .await?;
    if active && (asked || !drawn) {
        owe_frames(&editor, 3).await;
    }
    texture_answer(&editor).await
}

// ---- preview.sound -----------------------------------------------------------------------------

/// What `preview.sound` does.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
enum SoundAction {
    /// Plays `path` (or the game's sound `name`) from its start.
    #[default]
    Play,
    /// Stops what plays.
    Stop,
    /// Answers whether something plays, and what the Sound tab shows when it is open.
    State,
}

/// A pick list of the Sound tab put up to be looked at.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
enum SoundShow {
    /// Plays Instead's list of a copyrighted sound: its rows are answered as `picker`.
    Streamer,
}

#[derive(Debug, Default, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct SoundParams {
    /// Left out: play when a sound is named, else answer the state.
    #[serde(default)]
    action: Option<SoundAction>,
    /// A sound asset of the project (`sounds/hum.sndasset`), or a sound file of it (`.wav`, `.ogg`).
    #[serde(default)]
    path: Option<String>,
    /// play, instead of `path`: a sound of the linked game by its name (`ambient\wind`), its
    /// `sounds\<name>.ogg`.
    #[serde(default)]
    name: Option<String>,
    /// Opens the Sound tab on the sound asset `path` (nothing plays) and answers what it shows:
    /// every row with its key, title, value, default, whether the asset sets it, its problems.
    #[serde(default)]
    open: bool,
    /// Puts a pick list of the open Sound tab up and answers its rows.
    #[serde(default)]
    show: Option<SoundShow>,
    /// The open Sound tab's edits, as a person makes them in it, saved into the file as the tab
    /// saves: `{"key": value}` sets a row, `{"key": null}` takes the key out. Copyrighted off takes
    /// streamer out with it; streamer takes only a row of Plays Instead.
    #[serde(default)]
    set: Option<Map<String, Value>>,
}

/// The most rows of Plays Instead an answer names.
const PICKER_ROWS: usize = 200;

/// What the sound tab answers: `tab`, `active`, its state, and Plays Instead's rows when asked.
async fn sound_answer(editor: &Arc<Editor>, picker: bool) -> Reply {
    let (active, state, rows) = on_ui(editor, move |shell, _| {
        let active = shell.active() == "sound";
        let d = doc::<SoundDoc>(shell, "sound");
        let state = d.as_ref().map(|d| d.state_json());
        let rows = d.filter(|_| picker).map(|d| d.picker_json(PICKER_ROWS));
        Ok((active, state, rows))
    })
    .await?;
    let player = crate::audio::Player::of(editor);
    let mut head = Map::new();
    head.insert("tab".into(), json!("sound"));
    head.insert("active".into(), json!(active));
    let mut tail = state.unwrap_or_else(|| Map::from_iter([("open".to_owned(), json!(false))]));
    if !tail.contains_key("playing") {
        tail.insert("playing".into(), json!(player.is_playing()));
    }
    tail.insert("player_error".into(), json!(player.error()));
    if let Some(r) = rows {
        tail.insert("picker".into(), r);
    }
    Ok(merge(head, tail))
}

/// Waits until the open Sound tab has read its file and written its edits (and, for `picker`,
/// read Plays Instead's rows), then for the frames that show it.
async fn sound_settled(editor: &Arc<Editor>, picker: bool) -> Result<(), CmdError> {
    let deadline = tokio::time::Instant::now() + LOAD_WAIT;
    loop {
        owe_frames(editor, 1).await;
        let ready = on_ui(editor, move |shell, ctx| {
            ctx.request_repaint();
            Ok(doc::<SoundDoc>(shell, "sound")
                .is_none_or(|d| d.loaded().is_some() && !d.settling() && (!picker || d.picker_ready())))
        })
        .await?;
        if ready || tokio::time::Instant::now() > deadline || !editor.frames.has_window() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    owe_frames(editor, 3).await;
    Ok(())
}

async fn preview_sound(editor: Arc<Editor>, p: SoundParams, _origin: Origin) -> Reply {
    let player = crate::audio::Player::of(&editor);
    if p.open || p.show.is_some() || p.set.is_some() {
        // a view command puts up what it asks for: a list the last one left up goes
        if p.show.is_none() {
            on_ui(&editor, |shell, ctx| {
                if let Some(d) = doc::<SoundDoc>(shell, "sound") {
                    d.close_picker = true;
                    ctx.request_repaint();
                }
                Ok(())
            })
            .await?;
        }
        if p.open {
            let path = p.path.as_deref().map(|x| x.replace('/', "\\")).filter(|x| !x.trim().is_empty());
            let Some(path) = path.filter(|x| {
                gz_project::asset_kind::MediaKind::of_file(x)
                    == Some(gz_project::asset_kind::MediaKind::Sound)
            }) else {
                return Err(invalid("open takes path= naming a sound asset of the project (.sndasset)"));
            };
            let p2 = path.clone();
            let showing = on_ui(&editor, move |shell, ctx| {
                let same = doc::<SoundDoc>(shell, "sound").is_some_and(|d| d.rel().eq_ignore_ascii_case(&p2));
                if same {
                    shell.activate(ctx, "sound");
                }
                Ok(same)
            })
            .await?;
            if !showing {
                open_tab(&editor, "sound", Some(&path), None).await?;
            }
            sound_settled(&editor, false).await?;
        }
        if let Some(set) = p.set {
            // the replacement is a row of a list read once the sound is copyrighted: after the rest
            let (mut rest, mut instead) = (set, Map::new());
            if let Some(v) = rest.remove(gz_media::sound::REPLACEMENT_KEY) {
                instead.insert(gz_media::sound::REPLACEMENT_KEY.to_owned(), v);
            }
            for (part, picker) in [(rest, !instead.is_empty()), (instead, false)] {
                if part.is_empty() {
                    continue;
                }
                on_ui(&editor, move |shell, _| match doc::<SoundDoc>(shell, "sound") {
                    Some(d) => d.apply_set(&part).map_err(invalid),
                    None => Err(invalid(
                        "no Sound tab is open: preview.sound open=true path=<a sound asset> opens it",
                    )),
                })
                .await?;
                sound_settled(&editor, picker).await?;
            }
        }
        if p.show == Some(SoundShow::Streamer) {
            let up = on_ui(&editor, |shell, ctx| {
                let copyrighted = doc::<SoundDoc>(shell, "sound").map(|d| d.state_json())
                    .and_then(|s| s.get("copyrighted").and_then(serde_json::Value::as_bool));
                match copyrighted {
                    None => Err(invalid("no Sound tab is open: preview.sound open=true path=<a sound asset> opens it")),
                    Some(false) => Err(CmdError::new(
                        "refused",
                        "show=streamer puts up Plays Instead, which is live only while the sound is copyrighted (copyrighted = true)",
                    )),
                    Some(true) => {
                        shell.activate(ctx, "sound");
                        if let Some(d) = doc::<SoundDoc>(shell, "sound") {
                            d.open_picker = true;
                        }
                        ctx.request_repaint();
                        Ok(())
                    }
                }
            })
            .await;
            up?;
            sound_settled(&editor, true).await?;
            // the list goes up in the frame that draws the field
            on_ui(&editor, |shell, _| {
                if let Some(d) = doc::<SoundDoc>(shell, "sound") {
                    d.open_picker = true;
                }
                Ok(())
            })
            .await?;
            owe_frames(&editor, 3).await;
        }
        return sound_answer(&editor, p.show.is_some()).await;
    }
    let named = p.path.as_deref().is_some_and(|x| !x.trim().is_empty())
        || p.name.as_deref().is_some_and(|x| !x.trim().is_empty());
    match p.action.unwrap_or(if named { SoundAction::Play } else { SoundAction::State }) {
        SoundAction::Stop => {
            player.stop();
            owe_frames(&editor, 1).await;
            return Ok(json!({ "playing": false }));
        }
        SoundAction::State => return sound_answer(&editor, false).await,
        SoundAction::Play => {}
    }
    if let Some(name) = p.name.filter(|n| !n.trim().is_empty()) {
        let pcm = game_sound(&editor, &name).await.map_err(invalid)?;
        player.play(Arc::new(pcm));
        return Ok(json!({ "name": name, "playing": true }));
    }
    let path = p.path.filter(|p| !p.trim().is_empty()).ok_or_else(|| invalid("play takes path= or name="))?;
    let root = editor.project_root().ok_or_else(|| invalid("no project is open"))?;
    let rel = path.replace('\\', "/");
    let r = rel.clone();
    let (pcm, mut facts) = editor.exec.io(move || decode_sound(&root, &r)).await.map_err(invalid)?;
    let rate = pcm.rate.max(1);
    let channels = pcm.channels.max(1);
    let seconds = pcm.samples.len() as f64 / f64::from(channels) / f64::from(rate);
    player.play(Arc::new(pcm));
    if let Some(e) = player.error() {
        return Err(CmdError::new("refused", e));
    }
    if let Value::Object(m) = &mut facts {
        m.insert("path".into(), json!(rel));
        m.insert("playing".into(), json!(true));
        m.insert("seconds".into(), json!((seconds * 1000.0).round() / 1000.0));
        m.insert("channels".into(), json!(channels));
        m.insert("rate".into(), json!(rate));
    }
    Ok(facts)
}

/// A sound of the linked game, by its name, decoded for the player.
async fn game_sound(editor: &Arc<Editor>, name: &str) -> Result<gz_fmt_sound::Pcm, String> {
    let link = gz_game::GameLink::of(editor).map_err(|e| e.to_string())?;
    let files = link.files().await.map_err(|e| e.to_string())?;
    let rel = format!("sounds\\{}.ogg", gz_media::read::name_key(name));
    editor
        .exec
        .io(move || {
            files
                .read(&rel)
                .map_err(|e| e.to_string())
                .and_then(|b| gz_fmt_sound::decode_ogg(&b).map_err(|e| e.to_string()))
        })
        .await
        .map_err(|e| format!("the linked game's sound {name} could not be read: {e}"))
}

/// A sound a list offers, decoded for the player: the module's from its source, the game's from the
/// linked game.
pub(crate) async fn decode_listed(
    editor: &Arc<Editor>,
    sound: &gz_media::sound::FreeSound,
) -> Result<gz_fmt_sound::Pcm, String> {
    let Some(asset) = sound.asset.clone() else { return game_sound(editor, &sound.name).await };
    let root = editor.project_root().ok_or("no project is open")?;
    editor.exec.io(move || decode_sound(&root, &asset)).await.map(|(pcm, _)| pcm)
}

/// A WAV's samples as the player takes them: 16-bit, interleaved.
fn pcm_of_wav(w: &gz_fmt_sound::Wav) -> gz_fmt_sound::Pcm {
    let frames = w.frames();
    let channels = w.channels.len().clamp(1, 8);
    let mut samples = Vec::with_capacity(frames * channels);
    for i in 0..frames {
        for c in w.channels.iter().take(channels) {
            let v = c.get(i).copied().unwrap_or(0.0).clamp(-1.0, 1.0);
            samples.push((v * 32767.0).round() as i16);
        }
    }
    gz_fmt_sound::Pcm { channels: u8::try_from(channels).unwrap_or(1), rate: w.rate, samples }
}

/// A sound file decoded for the player. Blocking.
pub(crate) fn decode_file(source: &std::path::Path) -> Result<gz_fmt_sound::Pcm, String> {
    let bytes =
        std::fs::read(source).map_err(|e| format!("{}: {}", source.display(), gz_base::io_reason(&e)))?;
    let ext = source.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
    match ext.as_str() {
        "wav" => Ok(pcm_of_wav(&gz_fmt_sound::read_wav(&bytes).map_err(|e| e.to_string())?)),
        "ogg" => gz_fmt_sound::decode_ogg(&bytes).map_err(|e| e.to_string()),
        _ => Err(format!("{} is no sound the editor plays (.wav, .ogg)", source.display())),
    }
}

/// A sound of the project decoded for the player, and what its asset says. Blocking.
fn decode_sound(root: &std::path::Path, rel: &str) -> Result<(gz_fmt_sound::Pcm, Value), String> {
    let is_asset =
        gz_project::asset_kind::MediaKind::of_file(rel) == Some(gz_project::asset_kind::MediaKind::Sound);
    let (source, facts) = if is_asset {
        let (a, source, _) = gz_media::resolve::sound(root, rel).map_err(|f| f.to_string())?;
        let facts = json!({
            "name": a.name,
            "min_distance": a.min_distance,
            "max_distance": a.max_distance,
            "volume": a.volume,
            "ai_distance": a.ai_distance,
            "rule": a.rule,
            "bus": a.bus,
            "type": a.ty.map(|t| gz_media::fields::words_of(gz_media::fields::SOUND_TYPES, t)),
            "quality": a.quality,
            "copyrighted": a.is_copyrighted(),
            "streamer": a.streamer,
        });
        (source, facts)
    } else {
        (root.join(rel.replace('/', "\\")), Value::Null)
    };
    let pcm = decode_file(&source)?;
    let mut out = serde_json::Map::new();
    out.insert("source".into(), json!(crate::paths::json_path(&source)));
    if !facts.is_null() {
        out.insert("asset".into(), facts);
    }
    Ok((pcm, Value::Object(out)))
}

// ---- preview.mix -------------------------------------------------------------------------------

/// What `preview.mix` does with the sound the Mixer listens to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
enum MixAction {
    /// Plays the picked sound through the selected strip, from its start.
    Play,
    /// Stops it.
    Stop,
    /// Answers what the tab shows, and changes nothing.
    State,
}

/// A list of the Mixer put up to be looked at.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
enum MixShow {
    /// The sounds to listen to: its rows are answered as `sounds`.
    Sound,
    /// The states the mix can still say something of.
    States,
}

#[derive(Debug, Default, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct MixParams {
    /// The sound mix of the project (`sounds/mix.sndmix`) the Mixer opens on; left out: the one it
    /// shows.
    #[serde(default)]
    path: Option<String>,
    /// The state whose strips are shown, or `always` for the buses' own volumes.
    #[serde(default)]
    state: Option<String>,
    /// The strip selected: a bus, or `others` for Everything Else of a state.
    #[serde(default)]
    bus: Option<String>,
    /// The sound to listen to: the game name of a sound of the module or of the linked game, or the
    /// path of a sound asset.
    #[serde(default)]
    sound: Option<String>,
    /// Left out: nothing is played and nothing is stopped.
    #[serde(default)]
    action: Option<MixAction>,
    /// Puts a list of the tab up.
    #[serde(default)]
    show: Option<MixShow>,
}

/// What the Mixer answers: `tab`, `active`, its state, and the sounds to pick from when asked.
async fn mix_answer(editor: &Arc<Editor>, sounds: bool) -> Reply {
    let (active, state, rows) = on_ui(editor, move |shell, _| {
        let active = shell.active() == "mix";
        let d = doc::<MixDoc>(shell, "mix");
        let state = d.as_ref().map(|d| d.state_json());
        let rows = d.filter(|_| sounds).map(|d| d.sounds_json(PICKER_ROWS));
        Ok((active, state, rows))
    })
    .await?;
    let mut head = Map::new();
    head.insert("tab".into(), json!("mix"));
    head.insert("active".into(), json!(active));
    let mut tail = state.unwrap_or_else(|| Map::from_iter([("open".to_owned(), json!(false))]));
    tail.insert("player_error".into(), json!(crate::audio::Player::of(editor).error()));
    if let Some(r) = rows {
        tail.insert("sounds".into(), r);
    }
    Ok(merge(head, tail))
}

/// Waits until the open Mixer has read its file and made the copy of the sound that plays (and, for
/// `sounds`, read the sounds to pick from), then for the frames that show it.
async fn mix_settled(editor: &Arc<Editor>, sounds: bool) -> Result<(), CmdError> {
    let deadline = tokio::time::Instant::now() + LOAD_WAIT;
    loop {
        owe_frames(editor, 1).await;
        let ready = on_ui(editor, move |shell, ctx| {
            ctx.request_repaint();
            Ok(doc::<MixDoc>(shell, "mix").is_none_or(|d| d.settled(sounds)))
        })
        .await?;
        if ready || tokio::time::Instant::now() > deadline || !editor.frames.has_window() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    owe_frames(editor, 3).await;
    Ok(())
}

async fn preview_mix(editor: Arc<Editor>, p: MixParams, _origin: Origin) -> Reply {
    // a view command puts up what it asks for: a list the last one left up goes
    on_ui(&editor, |shell, ctx| {
        if let Some(d) = doc::<MixDoc>(shell, "mix") {
            d.close_lists = true;
            ctx.request_repaint();
        }
        Ok(())
    })
    .await?;
    let filled = |text: Option<String>| text.filter(|x| !x.trim().is_empty());
    if let Some(path) = filled(p.path).map(|x| x.replace('/', "\\")) {
        if gz_project::asset_kind::MediaKind::of_file(&path)
            != Some(gz_project::asset_kind::MediaKind::SoundMix)
        {
            return Err(invalid("path takes a sound mix of the project (.sndmix)"));
        }
        let p2 = path.clone();
        let showing = on_ui(&editor, move |shell, ctx| {
            let same = doc::<MixDoc>(shell, "mix").is_some_and(|d| d.rel().eq_ignore_ascii_case(&p2));
            if same {
                shell.activate(ctx, "mix");
            }
            Ok(same)
        })
        .await?;
        if !showing {
            open_tab(&editor, "mix", Some(&path), None).await?;
        }
    }
    let (state, bus, sound) = (filled(p.state), filled(p.bus), filled(p.sound));
    let (action, show) = (p.action.filter(|a| *a != MixAction::State), p.show);
    let sounds = sound.is_some() || show == Some(MixShow::Sound);
    let asks = state.is_some() || bus.is_some() || sounds || action.is_some() || show.is_some();
    mix_settled(&editor, sounds).await?;
    if asks {
        on_ui(&editor, move |shell, ctx| {
            let Some(d) = doc::<MixDoc>(shell, "mix") else {
                return Err(invalid("no Mixer tab is open: preview.mix path=<a sound mix> opens it"));
            };
            d.select(state.as_deref(), bus.as_deref()).map_err(invalid)?;
            if let Some(name) = &sound {
                d.pick_sound(name).map_err(invalid)?;
            }
            match action {
                Some(MixAction::Play) => d.play().map_err(invalid)?,
                Some(MixAction::Stop) => d.stop(),
                _ => {}
            }
            d.open_sounds = show == Some(MixShow::Sound);
            d.open_states = show == Some(MixShow::States);
            // only a tab that is drawn makes the copy that plays and puts its lists up
            if show.is_some() || action == Some(MixAction::Play) {
                shell.activate(ctx, "mix");
            }
            ctx.request_repaint();
            Ok(())
        })
        .await?;
        mix_settled(&editor, sounds).await?;
    }
    mix_answer(&editor, show == Some(MixShow::Sound)).await
}

// ---- shot.asset --------------------------------------------------------------------------------

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct AssetShotParams {
    /// The asset: a library object (`props\box_wood_01`), a model asset of the project
    /// (`models/wall.meshasset`, kind objects), a group, a texture name (`ui\x`) or a visual
    /// (`dynamics\box\box_1a`).
    name: String,
    /// objects (the default), groups, textures, raw_textures, or visuals - which the name is.
    #[serde(default)]
    kind: Option<String>,
    /// visuals: `game` takes the linked game's visual only.
    #[serde(default)]
    source: Option<String>,
}

/// The renderer the thumbnails are drawn with, made on first use from the window's device; one
/// picture at a time.
struct ThumbRenderer {
    renderer: tokio::sync::Mutex<Option<Result<Arc<Renderer>, String>>>,
}

async fn thumb_renderer(editor: &Arc<Editor>) -> Result<Arc<Renderer>, String> {
    let svc = editor.services.get_or_init(|| ThumbRenderer { renderer: tokio::sync::Mutex::new(None) });
    let mut slot = svc.renderer.lock().await;
    if slot.is_none() {
        let Some(gpu) = editor.services.get::<gz_app::WindowLink>().and_then(|l| l.gpu()) else {
            return Err("the editor runs without a graphics device".to_owned());
        };
        let (device, queue, exec) = (gpu.device.clone(), gpu.queue.clone(), editor.exec.clone());
        let gate = gz_app::gpu_gate(editor);
        let made = editor
            .exec
            .cpu(move || Renderer::new(device, queue, gate, exec).map(Arc::new).map_err(|e| e.to_string()))
            .await;
        if let Ok(r) = &made {
            // the window stops the render thread while its loop still runs
            let r = r.clone();
            gz_app::GpuOwners::of(editor).on_exit("the thumbnails' renderer", move || r.shutdown());
        }
        *slot = Some(made);
    }
    slot.clone().unwrap_or_else(|| Err("the renderer did not start".to_owned()))
}

const THUMB_SIDE: u32 = 256;

/// A model drawn offscreen at the three-quarter view, framed: what a game mesh shows instead of a
/// baked thumbnail.
async fn render_model(editor: &Arc<Editor>, name: &str, source: ModelSource) -> Result<Vec<u8>, String> {
    let (img, _) = render_model_image(editor, name, source, THUMB_SIDE).await?;
    gz_app::encode_png(img.width, img.height, &img.rgba).map_err(|e| e.message)
}

/// The same picture as pixels, `side` px square, with the model's box (model space).
pub(crate) async fn render_model_image(
    editor: &Arc<Editor>,
    name: &str,
    source: ModelSource,
    side: u32,
) -> Result<(gz_render::Image, gz_render::Aabb), String> {
    let data = load_model(editor.clone(), name.to_owned(), source).await;
    if !data.shown() {
        return Err(data.error.clone());
    }
    let renderer = thumb_renderer(editor).await?;
    let p = gz_app::EditorSettings::of(editor).theme().palette();
    let bg = gz_render::Color::rgb(p.canvas.r(), p.canvas.g(), p.canvas.b());
    editor
        .exec
        .io(move || {
            let assets = renderer.assets();
            if let Some(s) = &data.sources {
                assets.set_loader(Some(Arc::new(s.clone())));
            }
            let Some(mesh) = &data.mesh else { return Err("the model has no geometry to draw".to_owned()) };
            let handle = assets.add_mesh("gz-ui-previews\\thumbnail", mesh.clone());
            let mut list = gz_render::DrawList::new();
            let mut inst = Instance::new(handle, glam::Mat4::IDENTITY)
                .with_flags(InstanceFlags::NO_ID | InstanceFlags::NO_CULL);
            inst.bounds = Some(data.bounds);
            if let Some(pose) = &data.pose {
                inst = inst.with_pose(pose.clone());
            }
            list.push(inst);
            let size = [side, side];
            let mut view = View::new(Orbit::new(&data.bounds).camera(), size);
            view.flags = ViewFlags::PREVIEW;
            view.background = bg;
            assets.prepare(&list, Duration::from_secs(10));
            let packet = build_packet(&list, &view, assets);
            let img = renderer.render_offscreen(&packet, size).map_err(|e| e.to_string())?;
            Ok((img, data.bounds))
        })
        .await
}

fn png_of_pixels(side: u32, rgba: &[u8]) -> Result<Vec<u8>, String> {
    gz_app::encode_png(side, side, rgba).map_err(|e| e.message)
}

/// A baked thumbnail of a library category: an object's or a group's `.thm` picture, a
/// texture's tile.
fn category_thumbnail(sources: &crate::loader::Sources, category: &str, name: &str) -> Option<Vec<u8>> {
    let thm_pixels = |path: std::path::PathBuf| -> Option<Vec<u8>> {
        let bytes = std::fs::read(path).ok()?;
        let pixels = match gz_fmt_tex::read_thm(&bytes).ok()? {
            gz_fmt_tex::Thm::Object(o) => o.pixels,
            gz_fmt_tex::Thm::Group(g) => g.pixels,
            gz_fmt_tex::Thm::Texture(t) => t.pixels?,
            _ => return None,
        };
        png_of_pixels(gz_fmt_tex::THUMB_SIDE, &pixels).ok()
    };
    let rel = name.replace('/', "\\");
    match category {
        "Objects" => {
            let mut dirs = Vec::new();
            if let Some(p) = &sources.project {
                dirs.push(p.join("rawdata").join("objects"));
            }
            dirs.push(sources.dirs.objects.clone());
            dirs.into_iter().find_map(|d| thm_pixels(d.join(format!("{rel}.thm"))))
        }
        "Groups" => {
            let mut dirs = Vec::new();
            if let Some(p) = &sources.project {
                dirs.push(p.join("rawdata").join("groups"));
            }
            dirs.push(sources.dirs.root.join("rawdata").join("groups"));
            dirs.into_iter().find_map(|d| thm_pixels(d.join(format!("{rel}.thm"))))
        }
        "Textures" | "Textures (raw)" => {
            let path = if category == "Textures" {
                sources.dirs.game_textures.join(format!("{rel}.dds"))
            } else {
                sources.dirs.textures.join(format!("{rel}.tga"))
            };
            let bytes = std::fs::read(&path).ok()?;
            let ext = path.extension().map(|e| e.to_string_lossy().to_lowercase());
            let tile = gz_fmt_tex::texture_tile(&bytes, ext.as_deref(), gz_fmt_tex::THUMB_SIDE).ok()?;
            gz_app::encode_png(tile.image.width, tile.image.height, &tile.image.rgba).ok()
        }
        _ => None,
    }
}

fn png_reply(name: &str, png: &[u8], rendered: bool) -> Value {
    let mut out = Map::new();
    if rendered {
        out.insert("rendered".into(), json!(true));
    }
    out.insert("name".into(), json!(crate::paths::json_path_str(name)));
    out.insert("png_base64".into(), json!(base64::engine::general_purpose::STANDARD.encode(png)));
    Value::Object(out)
}

async fn asset_shot(editor: Arc<Editor>, p: AssetShotParams, _origin: Origin) -> Reply {
    let name = engine_name(&p.name);
    if name.is_empty() {
        return Err(invalid("name names the asset (see file.list source=library)"));
    }
    let category = match p.kind.as_deref().unwrap_or("objects").trim().to_ascii_lowercase().as_str() {
        "objects" | "object" => "Objects",
        "groups" | "group" => "Groups",
        "textures" | "texture" => "Textures",
        "raw_textures" => "Textures (raw)",
        "visuals" | "visual" => "Visuals",
        _ => return Err(invalid("kind takes objects, groups, textures, raw_textures or visuals")),
    };
    if category == "Visuals" && p.source.as_deref() == Some("game") {
        let sources = crate::loader::Sources::of(&editor).await;
        if sources.game.is_none() {
            return Err(invalid("no game is linked: link one with game.link"));
        }
        if sources.find_game_visual(&name).is_none() {
            return Err(invalid("not found in the game's files (see file.list source=game)"));
        }
        let png = render_model(&editor, &name, ModelSource::Game)
            .await
            .map_err(|_| invalid("cannot render a preview for this model"))?;
        return Ok(png_reply(&name, &png, true));
    }
    let sources = crate::loader::Sources::of(&editor).await;
    let (n, c) = (name.clone(), category);
    let baked = editor.exec.io(move || category_thumbnail(&sources, c, &n)).await;
    let png = match baked {
        Some(p) => p,
        // the visual hook answers through a per-frame queue: a one-shot call renders instead
        None if matches!(category, "Visuals" | "Objects") => {
            render_model(&editor, &name, ModelSource::Library)
                .await
                .map_err(|_| invalid("no preview for this asset (missing thumbnail or wrong name)"))?
        }
        None => return Err(invalid("no preview for this asset (missing thumbnail or wrong name)")),
    };
    Ok(png_reply(&name, &png, false))
}

/// Registers `preview.model`, `preview.texture`, `preview.sound`, `preview.mix`, `shot.asset` and
/// `shot.models`.
pub fn register(reg: &mut Registry) {
    reg.area("preview", "The model and texture previews: one asset in a tab of its own");
    reg.cmd(
        Spec::view(
            "preview.model",
            "Shows a model or a model asset in the model preview, or changes how it is shown.",
        )
        .example("path=models/wall.meshasset lighting=unlit"),
        preview_model,
    );
    reg.cmd(
        Spec::view("preview.texture", "Shows a texture in the texture preview, or changes how it is shown.")
            .example("action=open path=ui\\ui_icon source=library zoom=fit"),
        texture_preview,
    );
    reg.cmd(
        Spec::write(
            "preview.sound",
            "Plays a sound asset or a sound file of the project, or stops it; open=true shows a sound asset in the Sound tab, set= makes the tab's edits, and it answers what the tab shows.",
        )
        .example("path=sounds/hum.sndasset open=true set={\"copyrighted\":true}"),
        preview_sound,
    );
    reg.cmd(
        Spec::view(
            "preview.mix",
            "Opens a sound mix in the Mixer, picks a state and a strip, and plays a sound through it; it answers what the tab shows.",
        )
        .example("path=sounds/mix.sndmix state=stunned bus=weapons sound=ambient\\wind action=play"),
        preview_mix,
    );
    reg.cmd(
        Spec::read("shot.asset", "A picture of an asset: its thumbnail, or the model rendered.")
            .example("name=props\\box_wood_01 kind=objects"),
        asset_shot,
    );
    reg.cmd(
        Spec::read(
            "shot.models",
            "A sheet of models side by side, each with its reference and its size in metres.",
        )
        .example("refs=props\\box_wood_01,props\\barrel_01"),
        crate::sheet::shot_models,
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_parameters_read_what_a_caller_writes() {
        let m: ModelParams =
            serde_json::from_value(json!({ "lighting": "unlit", "wireframe": true })).unwrap();
        assert_eq!((m.lighting, m.wireframe), (Some(Lighting::Unlit), Some(true)));
        let m: ModelParams = serde_json::from_value(json!({ "path": "models/wall.meshasset" })).unwrap();
        assert_eq!(m.path.as_deref(), Some("models/wall.meshasset"));
        let s: SoundParams = serde_json::from_value(json!({ "path": "sounds/hum.sndasset" })).unwrap();
        assert_eq!((s.action, s.open), (None, false));
        let s: SoundParams = serde_json::from_value(
            json!({ "path": "sounds/hum.sndasset", "open": true, "show": "streamer" }),
        )
        .unwrap();
        assert_eq!((s.open, s.show), (true, Some(SoundShow::Streamer)));
        assert!(serde_json::from_value::<SoundParams>(json!({ "nme": "x" })).is_err());
        let x: MixParams = serde_json::from_value(
            json!({ "path": "sounds/mix.sndmix", "state": "psi", "action": "play", "show": "states" }),
        )
        .unwrap();
        assert_eq!((x.state.as_deref(), x.action), (Some("psi"), Some(MixAction::Play)));
        assert_eq!((x.show, x.bus), (Some(MixShow::States), None));
        assert!(serde_json::from_value::<MixParams>(json!({ "volume": 1 })).is_err());
        let w = gz_fmt_sound::Wav { rate: 8000, channels: vec![vec![0.0, 1.0], vec![-1.0, 0.5]] };
        let pcm = pcm_of_wav(&w);
        assert_eq!(
            (pcm.channels, pcm.rate, pcm.samples.as_slice()),
            (2, 8000, [0, -32767, 32767, 16384].as_slice())
        );
        let t: TextureParams = serde_json::from_value(json!({ "action": "open", "mip": 2 })).unwrap();
        assert_eq!((t.action, t.mip), (TextureAction::Open, Some(2)));
    }
}
