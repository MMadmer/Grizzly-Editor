//! The scenes of a project are what the level build is made from (`docs/ASSETS.md` section 7): the
//! game reads none of their files, so a module build passes them by - the `.scene`, the files of
//! its folder and the height maps and masks an edit of its voxel terrain reads.

use std::path::Path;
use std::sync::Arc;

use futures::future::BoxFuture;
use gz_base::RelPath;
use gz_build::{MediaPlan, MediaPublisher, Publication, Sources, source_key};
use gz_editor::{Editor, ProjectSession};

use gz_project::{FileTree, Project};
use gz_scene::format::{CLASS_FILES, layers::LAYERS};

/// Whether a file of a scene's folder is the scene's: a part of it, a painted layer, a picture of
/// its terrain.
fn of_scene(name: &str) -> bool {
    let is = |other: &str| name.eq_ignore_ascii_case(other);
    let picture = name.rsplit_once('.').is_some_and(|(_, ext)| {
        gz_voxel::EXTENSIONS.iter().chain(gz_voxel::RAW_EXTENSIONS).any(|e| ext.eq_ignore_ascii_case(e))
    });
    picture || CLASS_FILES.iter().any(|f| is(f.file)) || LAYERS.iter().any(|l| is(l.file))
}

/// The files of every scene of the project.
#[must_use]
pub fn scene_sources(tree: &FileTree) -> Sources {
    let mut out = Sources::default();
    for scene in tree.files_with_extension("scene") {
        out.insert(source_key(scene.as_str()));
        let folder = gz_scene::format::folder_of(Path::new(scene.as_str()));
        let Ok(folder) = RelPath::new(&folder.to_string_lossy().replace('\\', "/")) else { continue };
        let Some(dir) = tree.dir(&folder) else { continue };
        for e in dir.entries.iter().filter(|e| e.is_file() && of_scene(&e.name)) {
            out.insert(source_key(&format!("{folder}/{}", e.name)));
        }
    }
    out
}

pub struct SceneSources;

impl SceneSources {
    fn of(editor: &Arc<Editor>) -> Sources {
        Project::of(editor).map(|(_, p)| scene_sources(&p.tree.snapshot())).unwrap_or_default()
    }
}

impl MediaPublisher for SceneSources {
    fn plan(&self, editor: Arc<Editor>, _: Arc<ProjectSession>) -> BoxFuture<'static, MediaPlan> {
        Box::pin(async move { MediaPlan { sources: Self::of(&editor), ..MediaPlan::default() } })
    }

    fn publish(&self, editor: Arc<Editor>, _: Arc<ProjectSession>) -> BoxFuture<'static, Publication> {
        Box::pin(async move { Publication { sources: Self::of(&editor), ..Publication::default() } })
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn the_files_of_a_scene_are_sources_and_its_neighbours_are_not() {
        let dir = tempfile::tempdir().unwrap();
        for f in [
            "levels/hills.scene",
            "levels/hills/voxels.lua",
            "levels/hills/AI_map.bin",
            "levels/hills/valley.r16",
            "levels/hills/notes.txt",
            "levels/other/objects.lua",
            "gamedata/scripts/a.script",
        ] {
            let p = dir.path().join(f);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, b"x").unwrap();
        }
        let found = scene_sources(&FileTree::scan(dir.path()));
        let mut found: Vec<&str> = found.iter().map(String::as_str).collect();
        found.sort_unstable();
        assert_eq!(
            found,
            [
                "levels/hills.scene",
                "levels/hills/ai_map.bin",
                "levels/hills/valley.r16",
                "levels/hills/voxels.lua"
            ]
        );
    }
}
