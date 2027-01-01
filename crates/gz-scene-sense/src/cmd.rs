//! What asks the scene's geometry: `scene.query`, `scene.audit` and `shot.map`. Each loads what
//! the scene names first, builds the pick tree and answers on the CPU pool.

use std::path::PathBuf;
use std::sync::Arc;

use gz_base::Origin;
use gz_editor::{CmdError, Editor, Registry, Reply, Spec};
use gz_scene::answer::r4;
use gz_scene::class::ObjClass;
use gz_scene::math::Vec3;
use gz_scene::need_scene;
use gz_scene::pick::ray_scene_objects;
use serde_json::{Value, json};

use crate::{QueryAction, QueryParams, Scene, audit, extra_refs, finite, query, shot};

/// Registers the commands.
pub fn register(reg: &mut Registry) {
    reg.cmd(
        Spec::read(
            "scene.query",
            "Asks the scene's geometry: the ground under points, heights over an area, a ray, what is in a box, whether and where a model fits, the AI map, the walls of an area.",
        )
        .example("action=fit ref=props\\box_wood_01 position=10,0,3"),
        scene_query,
    );
    reg.cmd(
        Spec::read(
            "scene.audit",
            "Checks where things stand: what floats, is buried, stands in something, is twice there, is off the AI map.",
        )
        .example("objects=crate_01,crate_02 checks=floating,overlap"),
        scene_audit,
    );
    reg.cmd(
        Spec::read(
            "shot.map",
            "A map of the scene from above, drawn without a window: every object in its colour with its name, a grid in metres.",
        )
        .example("position=120,0,-40 size=60 highlight=bunker_wall_01"),
        shot_map,
    );
}

async fn scene_query(ed: Arc<Editor>, p: QueryParams, _o: Origin) -> Reply {
    let svc = need_scene(&ed).await?;
    let snap = svc.store.snapshot();
    svc.prefetch_library(&ed, &snap).await;
    // a model the scene does not name yet (fit, free) is loaded too
    for r in extra_refs(&p).into_iter().filter(|r| !r.is_empty()) {
        let lib = svc.library.clone();
        let _ = ed.exec.io(move || lib.load(&r)).await;
    }
    let (snap, pick) = svc.pick().await;
    let lib = svc.library.clone();
    match p.action {
        QueryAction::Walls => {
            let at = finite(
                p.position.ok_or_else(|| CmdError::invalid("action=walls takes position: its height"))?,
                "position",
            )?;
            let [x0, z0, x1, z1] =
                p.area.ok_or_else(|| CmdError::invalid("action=walls takes area: [x0, z0, x1, z1]"))?;
            if x1 <= x0 || z1 <= z0 || (x1 - x0) > 80.0 || (z1 - z0) > 80.0 {
                return Err(CmdError::invalid("the area must be non-empty and at most 80 x 80 m"));
            }
            let step = p.step.unwrap_or(0.5).max(0.1);
            let reach = p.reach.unwrap_or(6.0).max(0.5);
            let res = p.cell.unwrap_or(0.1).max(0.02);
            let rays = p.rays.unwrap_or(24).max(4);
            let y = at.y;
            let w = ((x1 - x0) / res).ceil() as u32;
            let h = ((z1 - z0) / res).ceil() as u32;
            // every count has its cap, named: the rays a point, the rays in all, the grid's cells
            const RAYS: usize = 64;
            const CASTS: f64 = 1_000_000.0;
            const CELLS: u64 = 1 << 20;
            if rays > RAYS {
                return Err(CmdError::invalid(format!("rays takes at most {RAYS} a point, not {rays}")));
            }
            let points =
                (f64::from((x1 - x0) / step).floor() + 1.0) * (f64::from((z1 - z0) / step).floor() + 1.0);
            if points * rays as f64 > CASTS {
                return Err(CmdError::invalid(format!(
                    "that is {:.0} rays: at most {CASTS:.0} - a larger step or fewer rays (step={:.2} fits these rays)",
                    points * rays as f64,
                    (f64::from((x1 - x0) * (z1 - z0)) * rays as f64 / CASTS).sqrt().max(0.1) * 1.05
                )));
            }
            if u64::from(w) * u64::from(h) > CELLS {
                return Err(CmdError::invalid(format!(
                    "the grid is {w} x {h} cells: at most {CELLS} - a larger cell (cell={:.2} fits)",
                    (f64::from((x1 - x0) * (z1 - z0)) / CELLS as f64).sqrt() * 1.05
                )));
            }
            let mut origins = Vec::new();
            let mut ox = x0;
            while ox <= x1 {
                let mut oz = z0;
                while oz <= z1 {
                    origins.push(Vec3::new(ox, y, oz));
                    oz += step;
                }
                ox += step;
            }
            let cast = origins.len() * rays;
            let mut cells = ed
                .exec
                .cpu(move || {
                    use rayon::prelude::*;
                    origins
                        .par_iter()
                        .flat_map_iter(|o| {
                            let (snap, pick, lib) = (&snap, &pick, &lib);
                            (0..rays).filter_map(move |i| {
                                let ang = std::f32::consts::TAU * i as f32 / rays as f32;
                                let dir = Vec3::new(ang.sin(), 0.0, ang.cos());
                                let hit = ray_scene_objects(pick, snap, lib, *o, dir, reach, None)?;
                                let q = hit.point;
                                if !q.is_finite() || q.x < x0 || q.x >= x1 || q.z < z0 || q.z >= z1 {
                                    return None;
                                }
                                let ix = (((q.x - x0) / res) as u32).min(w - 1);
                                let iz = (((q.z - z0) / res) as u32).min(h - 1);
                                Some(iz * w + ix)
                            })
                        })
                        .collect::<Vec<u32>>()
                })
                .await;
            cells.sort_unstable();
            cells.dedup();
            Ok(
                json!({ "area": [r4(x0), r4(z0), r4(x1), r4(z1)], "cell": r4(res), "width": w, "height": h, "rays": cast, "cells": cells }),
            )
        }
        _ => ed.exec.cpu(move || query(&Scene { state: &snap, lib: &lib, pick: &pick }, &p)).await,
    }
}

/// The names of the objects the game's own level has, lower case: the names its base scene
/// writes - an X-Ray SDK scene named as the scene's level, in the project or in the editor's
/// library. `None` when there is none or its parts are not text.
fn base_names(roots: &[PathBuf], level: &str) -> Option<rustc_hash::FxHashSet<String>> {
    if level.is_empty() {
        return None;
    }
    let dir = roots
        .iter()
        .map(|r| r.join("rawdata").join("levels"))
        .find(|d| d.join(format!("{level}.level")).is_file())?
        .join(level);
    let mut names = rustc_hash::FxHashSet::default();
    for entry in std::fs::read_dir(dir).ok()?.flatten() {
        let path = entry.path();
        if !path.extension().is_some_and(|x| x.eq_ignore_ascii_case("part")) {
            continue;
        }
        // the painted layers are binary in every scene and name no object
        let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or_default().to_ascii_lowercase();
        if matches!(stem.as_str(), "ai_map" | "detail_object" | "wallmark") {
            continue;
        }
        let Ok(bytes) = std::fs::read(&path) else { continue };
        // a part of the binary form names nothing a line at a time: the set would be wrong
        if bytes.iter().take(4096).any(|b| *b == 0) {
            return None;
        }
        for line in String::from_utf8_lossy(&bytes).lines() {
            let Some((key, value)) = line.split_once('=') else { continue };
            if key.trim() == "name" {
                names.insert(value.trim().to_lowercase());
            }
        }
    }
    (!names.is_empty()).then_some(names)
}

/// `scene.audit`: the checks on the pools, then each finding at its object's line.
async fn scene_audit(ed: Arc<Editor>, p: audit::AuditParams, _o: Origin) -> Reply {
    let svc = need_scene(&ed).await?;
    let snap = svc.store.snapshot();
    svc.prefetch_library(&ed, &snap).await;
    let (snap, pick) = svc.pick().await;
    let lib = svc.library.clone();
    let limit = p.limit.unwrap_or(200).clamp(1, 2000);
    let root = ed.project_root();
    let mut roots: Vec<PathBuf> = root.iter().cloned().collect();
    roots.push(gz_project::library_root(&ed));
    let level = snap.meta.level.level_path.to_string();
    let base = ed.exec.io(move || base_names(&roots, &level)).await;
    let radio = gz_scene::game::radio_cx(&ed).await;
    let names = gz_scene::names::NameSources::names(&ed).await;
    let meshes = gz_project::library_root(&ed).join("gamedata").join("meshes");
    let state = snap.clone();
    let found = ed
        .exec
        .cpu(move || {
            let sc = Scene { state: &state, lib: &lib, pick: &pick };
            let names = names
                .as_deref()
                .map(|names| gz_scene::names::WithEditorModels { names, meshes: meshes.clone() });
            let names = names.as_ref().map(|n| n as &dyn gz_scene::names::Names);
            audit::audit_with(&sc, &p, base.as_ref(), Some(&radio), names)
        })
        .await?;
    // where each object is written: the file of its kind in the scene's folder
    let scene_file = snap.meta.file.clone();
    let listed: Vec<(audit::Finding, String, ObjClass)> = found
        .findings
        .iter()
        .map(|f| {
            let o = snap.get(f.object);
            (
                f.clone(),
                o.map_or_else(String::new, |o| o.name.to_string()),
                o.map_or(ObjClass::SceneObject, |o| o.class),
            )
        })
        .collect();
    let total = listed.len();
    let problems = ed
        .exec
        .io(move || {
            let mut docs: rustc_hash::FxHashMap<&'static str, Option<gz_luadata::LuaDoc>> =
                Default::default();
            let folder = scene_file.as_deref().map(gz_scene::format::folder_of);
            listed
                .into_iter()
                .take(limit)
                .map(|(f, name, class)| {
                    let mut problem = gz_base::Problem::warning(f.code, f.text).about(name.clone());
                    if let (Some(folder), Some(root), Some((file, list))) =
                        (&folder, &root, gz_scene::format::file_of(class))
                    {
                        let doc = docs.entry(file).or_insert_with(|| {
                            std::fs::read_to_string(folder.join(file))
                                .ok()
                                .and_then(|text| gz_luadata::LuaDoc::parse(&text).ok())
                        });
                        let path = [gz_luadata::Seg::key(list), gz_luadata::Seg::item("name", &name)];
                        let rel = folder
                            .join(file)
                            .strip_prefix(root)
                            .ok()
                            .and_then(|r| gz_base::RelPath::new(&r.to_string_lossy()).ok());
                        if let (Some(doc), Some(rel)) = (doc.as_ref(), rel)
                            && let Some(s) = doc.span(&path)
                        {
                            problem = problem.in_file(rel).at(s.line, s.column, s.end_line, s.end_column);
                        }
                    }
                    let mut v = serde_json::to_value(&problem).unwrap_or(Value::Null);
                    if let Value::Object(m) = &mut v {
                        m.insert("object".into(), json!(name));
                    }
                    v
                })
                .collect::<Vec<Value>>()
        })
        .await;
    let mut out = json!({ "problems": problems, "total": total, "checked": found.checked });
    if let (false, Value::Object(m)) = (found.skipped.is_empty(), &mut out) {
        m.insert("skipped".into(), json!(found.skipped));
    }
    Ok(out)
}

/// `shot.map`: one ray a pixel from above, then the drawing - all of it on the pools.
async fn shot_map(ed: Arc<Editor>, p: shot::MapParams, _o: Origin) -> Reply {
    let svc = need_scene(&ed).await?;
    let snap = svc.store.snapshot();
    svc.prefetch_library(&ed, &snap).await;
    let (snap, pick) = svc.pick().await;
    let lib = svc.library.clone();
    ed.exec.cpu(move || shot::shot_map(&Scene { state: &snap, lib: &lib, pick: &pick }, &p)).await
}

#[cfg(test)]
mod tests {
    /// The painted layers of an X-Ray SDK scene are binary in every scene and name no object;
    /// a binary part of a kind that does name objects leaves no set to trust.
    #[test]
    fn the_base_scene_s_names_skip_the_painted_layers() {
        let root = std::env::temp_dir().join(format!("gz-base-names-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let dir = root.join("rawdata").join("levels").join("lv");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(root.join("rawdata").join("levels").join("lv.level"), b"").unwrap();
        std::fs::write(dir.join("scene_object.part"), "[object_0]\r\n  name = Hut_01\r\n").unwrap();
        std::fs::write(dir.join("spawn.part"), "[object_0]\r\n  name = actor\r\n").unwrap();
        for painted in ["ai_map.part", "detail_object.part", "wallmark.part"] {
            std::fs::write(dir.join(painted), [0u8, 0x70, 0, 0, 0x10, 0, 0, 0]).unwrap();
        }
        let roots = [root.clone()];
        let names = super::base_names(&roots, "lv").expect("the text parts name the objects");
        assert!(names.contains("hut_01") && names.contains("actor") && names.len() == 2, "{names:?}");
        assert!(super::base_names(&roots, "other").is_none(), "no such scene");
        // a part of the binary form that names objects: the set would miss them
        std::fs::write(dir.join("spawn.part"), [0u8, 0x70, 0, 0]).unwrap();
        assert!(super::base_names(&roots, "lv").is_none());
        let _ = std::fs::remove_dir_all(&root);
    }
}
