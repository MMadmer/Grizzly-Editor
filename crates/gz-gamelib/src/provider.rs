//! Models of the game as objects of the scene's library: a reference that ends in `.ogf` is a
//! compiled model by its engine name - the project's own `gamedata\meshes` first, then the
//! linked game's files - read into the model everything downstream uses
//! (`docs/GAME_LIBRARY.md`, 7). `<name>.ogf#<cycle>` is the model in the first frame of one of
//! its cycles, as the game shows a model that plays it.

use std::path::Path;
use std::sync::Arc;

use gz_editor::Editor;
use gz_objlib::library::{LibraryObject, Provider, ProviderMakers};

use crate::service::GameLibrary;

/// The bytes of a compiled model by its engine name (`dynamics\box\box_wood_01`), from the
/// project's `gamedata\meshes` or the game there is now. Blocking.
pub fn model_bytes(editor: &Editor, project: Option<&Path>, name: &str) -> Option<Vec<u8>> {
    mesh_file(editor, project, name, "ogf")
}

/// A file of `meshes` by its engine name and extension, found as [`model_bytes`] finds a model.
fn mesh_file(editor: &Editor, project: Option<&Path>, name: &str, extension: &str) -> Option<Vec<u8>> {
    // a name under `meshes`, never a way out of it: no drive, no root, no step up - nothing a
    // scene or a command names is read from outside the project and the game
    let plain = !name.contains(':')
        && name.split(['\\', '/']).all(|part| !part.is_empty() && part != "." && part != "..");
    if !plain {
        return None;
    }
    let rel = format!("{}.{extension}", name.replace('\\', "/"));
    if let Some(root) = project {
        let own = root.join("gamedata").join("meshes").join(&rel);
        if own.is_file() {
            return std::fs::read(own).ok();
        }
    }
    let game = GameLibrary::game_root(editor);
    if game.is_empty() {
        return None;
    }
    let files = GameLibrary::of(editor).files_blocking(editor, &game).ok()?;
    files.read(&format!("meshes/{rel}")).ok()
}

fn provider(editor: &Arc<Editor>, project: &Path) -> Provider {
    let (ed, root) = (editor.clone(), project.to_path_buf());
    Arc::new(move |key: &str| {
        if let Some(level) = key.strip_prefix(crate::levels::GEOMETRY_PREFIX) {
            return crate::levels::geometry(&ed, level).map(Arc::new);
        }
        let (model, cycle) = key
            .split_once(gz_scene::objects::decor::POSE_MARK)
            .map_or((key, None), |(model, cycle)| (model, Some(cycle)));
        let name = model.strip_suffix(".ogf")?;
        let bytes = model_bytes(&ed, Some(&root), name)?;
        let mut visual = gz_fmt_ogf::Visual::read(&bytes).ok()?;
        let skeleton = gz_fmt_ogf::Skeleton::of(&visual);
        // FNV-1a over the file: a model whose file changed is another model
        let mut stamp = fnv(FNV_START, &bytes);
        let mut bones = skeleton.bind.clone();
        // a cycle the model does not play leaves it in its bind pose, as the game does
        if let Some(cycle) = cycle
            && let Some((model, read)) = cycle_start(&ed, &root, &visual, &skeleton, cycle)
        {
            visual = gz_fmt_ogf::posed(&visual, &skeleton.skinning(&model));
            bones = model;
            stamp = fnv(fnv(stamp, cycle.as_bytes()), &read.to_le_bytes());
        }
        let src = gz_fmt_mesh::object_of_ogf(&visual, key).ok()?;
        let mut made = LibraryObject::provided(key, src.object);
        // the skeleton stays the compiled model's: what hangs on a bone reads where it stands
        if !skeleton.is_empty() {
            made.rest_bones = Some(skeleton.names.iter().cloned().zip(bones).collect());
        }
        made.stamp = stamp;
        Some(Arc::new(made))
    })
}

const FNV_START: u64 = 0xcbf2_9ce4_8422_2325;

fn fnv(start: u64, bytes: &[u8]) -> u64 {
    bytes.iter().fold(start, |h, b| (h ^ u64::from(*b)).wrapping_mul(0x0100_0000_01b3))
}

/// Every bone's model-space transform in the first frame of `cycle`, looked for in the model's
/// own motions, then in the motion files it names, in their order; with the hash of the motions
/// read, which the posed model's stamp follows. Blocking.
fn cycle_start(
    editor: &Editor,
    project: &Path,
    visual: &gz_fmt_ogf::Visual,
    skeleton: &gz_fmt_ogf::Skeleton,
    cycle: &str,
) -> Option<(Vec<gz_fmt_object::Mat4>, u64)> {
    if skeleton.is_empty() {
        return None;
    }
    let mut sets: Vec<gz_fmt_ogf::MotionSet> = visual.motions.iter().cloned().collect();
    let mut read = FNV_START;
    for part in visual.motion_refs.iter().flat_map(|r| r.split(',')).map(str::trim).filter(|p| !p.is_empty())
    {
        if let Some(bytes) = mesh_file(editor, Some(project), part, "omf")
            && let Ok(set) = gz_fmt_ogf::read_omf(&bytes)
        {
            read = fnv(read, &bytes);
            sets.push(set);
        }
    }
    Some((skeleton.cycle_start(&sets, cycle)?, read))
}

/// Adds the provider to every scene library made from now on.
pub fn install(editor: &Arc<Editor>) {
    ProviderMakers::of(editor).add(Arc::new(|ed, root| Some(provider(ed, root))));
    // a model asset over a model of the game reads it the way the scene does
    gz_media::GameModels::of(editor).provide(Arc::new(|ed, root, name| model_bytes(ed, Some(root), name)));
}
