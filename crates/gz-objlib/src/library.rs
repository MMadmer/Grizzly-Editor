//! The object library: `.object` files by reference name, loaded on demand,
//! parsed once and shared. The project's own `rawdata\objects` comes before the editor's.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use glam::Vec3;
use gz_base::{Rev, RevCounter, SmolStr};
use gz_fmt_level::{Aabb, Bvh};
use gz_fmt_object::MeshFlags;
use gz_fmt_object::Object as EditObject;
use parking_lot::Mutex;
use rustc_hash::FxHashMap;

/// The references of the models a scene makes of its own state: a terrain's mesh, a cut object.
pub const TERRAIN_PREFIX: &str = "@terrain\\";
pub const CUT_PREFIX: &str = "@cut\\";
/// The reference the ground's box is asked under ([`Library::box_of`]).
pub const GROUND_REFERENCE: &str = "@voxels";

/// What a surface's faces are for: whether the game draws them and whether they stop a body.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SurfaceUse {
    pub draws: bool,
    pub collides: bool,
}

impl SurfaceUse {
    pub const BOTH: Self = Self { draws: true, collides: true };
    pub const NEITHER: Self = Self { draws: false, collides: false };
}

/// How a surface's use is told: the model it belongs to and the surface. A library's rule
/// ([`Library::set_use_rule`]) knows the compiler shaders of the linked game; without one
/// [`default_use`] answers.
pub type UseRule = Arc<dyn Fn(&EditObject, &gz_fmt_object::Surface) -> SurfaceUse + Send + Sync>;

/// A surface's use from the model alone: an occluder or a sound occluder is a helper the game
/// neither draws nor stops a body with, a surface of the occluder material likewise; every
/// other surface is drawn and stops a body.
#[must_use]
pub fn default_use(object: &EditObject, surface: &gz_fmt_object::Surface) -> SurfaceUse {
    use gz_fmt_object::ObjectFlags;
    let helper = object.flags.intersects(ObjectFlags::SOUND_OCCLUDER | ObjectFlags::HOM)
        || surface.game_mtl.eq_ignore_ascii_case("materials\\occ");
    if helper { SurfaceUse::NEITHER } else { SurfaceUse::BOTH }
}

/// The faces of an object that stop a body, where they are not the faces it is drawn with: a
/// level of the game has its picture and its collision apart. Object space.
pub struct SolidMesh {
    pub verts: Arc<[Vec3]>,
    pub tris: Arc<[[u32; 3]]>,
    /// The game materials the faces are of.
    pub materials: Vec<SmolStr>,
    /// Per triangle: an index into `materials`.
    pub tri_material: Arc<[u16]>,
    pub bvh: Option<Bvh>,
}

impl SolidMesh {
    /// Builds the tree of the faces.
    #[must_use]
    pub fn new(
        verts: Vec<Vec3>,
        tris: Vec<[u32; 3]>,
        materials: Vec<SmolStr>,
        tri_material: Vec<u16>,
    ) -> Self {
        let bvh = Bvh::build(&verts, &tris).ok();
        Self { verts: verts.into(), tris: tris.into(), materials, tri_material: tri_material.into(), bvh }
    }

    /// The game material of a triangle.
    #[must_use]
    pub fn material_of(&self, tri: u32) -> Option<&str> {
        let m = *self.tri_material.get(tri as usize)?;
        self.materials.get(usize::from(m)).map(SmolStr::as_str)
    }
}

/// A voxel terrain's ground, or why it could not be made.
pub type Ground = Result<Arc<gz_voxel::World>, gz_voxel::Missing>;

/// The ground of a world as a box of the scene's.
#[must_use]
pub fn ground_box(w: &gz_voxel::World) -> Aabb {
    Aabb::new(Vec3::from(w.bounds.lo), Vec3::from(w.bounds.hi))
}

/// A library object as the scene uses it: the model, its box and its picking tree.
pub struct LibraryObject {
    pub name: SmolStr,
    pub file: PathBuf,
    pub object: EditObject,
    /// The object's bounding box, in object space.
    pub bounds: Aabb,
    /// The visible meshes' triangles, object space, for picking.
    pub verts: Arc<[Vec3]>,
    pub tris: Arc<[[u32; 3]]>,
    /// Per triangle of `tris`: its surface, an index into `object.surfaces` ([`NO_SURFACE`]
    /// for a face no surface lists).
    pub tri_surface: Arc<[u32]>,
    pub bvh: Option<Bvh>,
    /// The file's bytes as one number, the same on every machine; 0 for an object made in
    /// memory. What a build compares to know the model changed.
    pub stamp: u64,
    /// For a model the module build publishes as a model of its own (a dynamic model asset):
    /// the name the game knows it by. `None` for everything else.
    pub published: Option<SmolStr>,
    /// The use of every surface as whoever made the object states it (a level of the game: its
    /// picture and its collision are separate faces). `None`: the library's rule tells.
    pub stated_uses: Option<Arc<[SurfaceUse]>>,
    /// The faces that stop a body, when they are not the drawn ones: a ray against what is
    /// solid ([`crate::pick::RayKinds::Solid`]) and the facts read these instead.
    pub solid: Option<Arc<SolidMesh>>,
    /// A compiled model's bones, whose object carries no skeleton: each bone's name and where it
    /// stands at rest in the model's space - what the game hangs an attached model on.
    pub rest_bones: Option<Arc<[(SmolStr, gz_fmt_object::Mat4)]>>,
    /// The uses the library's rule told, with the rule's revision they were told at.
    uses: Mutex<Option<(u64, Arc<[SurfaceUse]>)>>,
}

impl std::fmt::Debug for LibraryObject {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LibraryObject")
            .field("name", &self.name)
            .field("tris", &self.tris.len())
            .finish_non_exhaustive()
    }
}

impl LibraryObject {
    /// Builds the picking data of a read `.object`.
    #[must_use]
    pub fn from_object(name: &str, file: PathBuf, object: EditObject) -> Self {
        let mut verts: Vec<Vec3> = Vec::new();
        let mut tris: Vec<[u32; 3]> = Vec::new();
        let mut tri_surface: Vec<u32> = Vec::new();
        for m in object.meshes.iter().filter(|m| m.flags.contains(MeshFlags::VISIBLE)) {
            let base = u32::try_from(verts.len()).unwrap_or(u32::MAX);
            let first = tris.len();
            verts.extend(m.points.iter().copied());
            for f in m.faces.iter() {
                tris.push([base + f.v[0].point, base + f.v[1].point, base + f.v[2].point]);
            }
            tri_surface.resize(tris.len(), NO_SURFACE);
            for sf in &m.surf_faces {
                for face in sf.faces.iter() {
                    if let Some(slot) = tri_surface.get_mut(first + *face as usize) {
                        *slot = sf.surface;
                    }
                }
            }
        }
        let bvh = Bvh::build(&verts, &tris).ok();
        let b = object.bounding_box();
        let bounds = Aabb::new(b.min, b.max);
        Self {
            name: SmolStr::new(name),
            file,
            object,
            bounds,
            verts: verts.into(),
            tris: tris.into(),
            tri_surface: tri_surface.into(),
            bvh,
            stamp: 0,
            published: None,
            stated_uses: None,
            solid: None,
            rest_bones: None,
            uses: Mutex::new(None),
        }
    }

    /// Where the bone `name` (any case) stands in the model's space: at rest in the object's own
    /// skeleton, else among a compiled model's bones - at rest, or in the first frame of the
    /// cycle a posed reference (`<name>.ogf#<cycle>`) names.
    #[must_use]
    pub fn bone_at_rest(&self, name: &str) -> Option<gz_fmt_object::Mat4> {
        let bones = &self.object.bones;
        if let Some(at) = bones.iter().position(|b| b.name.eq_ignore_ascii_case(name)) {
            return gz_fmt_object::rest_pose(bones).world.get(at).copied();
        }
        self.rest_bones.as_ref()?.iter().find(|(n, _)| n.eq_ignore_ascii_case(name)).map(|(_, m)| *m)
    }

    /// The object with faces of its own that stop a body; the drawn ones then stop nothing.
    #[must_use]
    pub fn with_solid(mut self, solid: SolidMesh) -> Self {
        let drawn = SurfaceUse { draws: true, collides: false };
        self.stated_uses = Some(vec![drawn; self.object.surfaces.len()].into());
        let mut bounds = self.bounds;
        for p in solid.verts.iter() {
            bounds.modify(*p);
        }
        self.bounds = bounds;
        self.solid = Some(Arc::new(solid));
        self
    }

    /// The object with the use of every surface stated by its maker.
    #[must_use]
    pub fn with_uses(mut self, uses: Vec<SurfaceUse>) -> Self {
        self.stated_uses = Some(uses.into());
        self
    }

    /// A library object made in memory from a model (a model asset, a terrain): every mesh's
    /// box is worked out from its points first, so a model whose boxes were never filled in has
    /// its true bounds. What a provider ([`Library::add_provider`]) answers.
    #[must_use]
    pub fn provided(name: &str, mut object: EditObject) -> Self {
        for m in &mut object.meshes {
            if !m.points.is_empty() {
                let mut b = gz_fmt_object::Aabb::INVALID;
                for p in m.points.iter() {
                    b.modify(*p);
                }
                m.bbox = b;
            }
        }
        Self::from_object(name, PathBuf::new(), object)
    }

    /// The surface of the triangle `i` (name, texture, shaders, game material).
    #[must_use]
    pub fn surface_of(&self, i: u32) -> Option<&gz_fmt_object::Surface> {
        let s = *self.tri_surface.get(i as usize)?;
        self.object.surfaces.get(s as usize)
    }

    /// A dynamic object cannot be scaled.
    #[must_use]
    pub fn is_dynamic(&self) -> bool {
        self.object.is_dynamic()
    }

    /// The triangle `i` in object space.
    #[must_use]
    pub fn tri(&self, i: u32) -> Option<[Vec3; 3]> {
        let t = self.tris.get(i as usize)?;
        Some([
            *self.verts.get(t[0] as usize)?,
            *self.verts.get(t[1] as usize)?,
            *self.verts.get(t[2] as usize)?,
        ])
    }
}

/// The reference name as the library keys it: lower case, backslashes, no `.object`.
#[must_use]
pub fn normalize(name: &str) -> String {
    let n = name.replace('/', "\\").to_lowercase();
    n.strip_suffix(".object").map_or(n.clone(), str::to_owned)
}

#[derive(Clone)]
enum Slot {
    Loaded(Arc<LibraryObject>),
    Failed(String),
}

/// A file as it was when it was read: what tells a file that changed from one that did not
/// without reading it again.
#[derive(Clone, Copy, PartialEq, Eq)]
struct Disk {
    len: u64,
    modified: Option<std::time::SystemTime>,
}

impl Disk {
    fn of(meta: &std::fs::Metadata) -> Self {
        Self { len: meta.len(), modified: meta.modified().ok() }
    }
}

/// What stands between a reference and its stamp in a [`Library::mesh_key`]: a character no
/// file name and no reference holds.
pub const MESH_STAMP: char = '|';

/// Makes a project's provider: called once for every scene service, as it makes its library,
/// with the editor and the project's root. `None` when it has nothing for that project.
pub type ProviderMaker = Arc<dyn Fn(&Arc<gz_editor::Editor>, &Path) -> Option<Provider> + Send + Sync>;

/// The provider makers of this editor: a crate whose models are no `.object` files (model
/// assets) adds its maker here when it installs, and every project's scene gets its provider.
#[derive(Default)]
pub struct ProviderMakers {
    list: parking_lot::RwLock<Vec<ProviderMaker>>,
}

impl ProviderMakers {
    /// The editor's list.
    #[must_use]
    pub fn of(editor: &gz_editor::Editor) -> Arc<Self> {
        editor.services.get_or_init(Self::default)
    }

    /// Adds a maker; scenes opened from now on get its provider.
    pub fn add(&self, maker: ProviderMaker) {
        self.list.write().push(maker);
    }

    /// Gives a new library every maker's provider for the project at `root`.
    pub fn provide(&self, editor: &Arc<gz_editor::Editor>, root: &Path, library: &Library) {
        let makers: Vec<ProviderMaker> = self.list.read().clone();
        for provider in makers.iter().filter_map(|m| m(editor, root)) {
            library.add_provider(provider);
        }
    }
}

/// The triangle of no surface in [`LibraryObject::tri_surface`].
pub const NO_SURFACE: u32 = u32::MAX;

/// A source of library objects that are no `.object` file: it answers a reference it knows with
/// its object, and `None` for every other.
pub type Provider = Arc<dyn Fn(&str) -> Option<Arc<LibraryObject>> + Send + Sync>;

/// The library: the folders it reads, and what it has read.
///
/// **Providers.** Before a reference is looked for in the roots, every provider added with
/// [`Library::add_provider`] is asked in the order they were added, with the reference
/// normalized ([`normalize`]: lower case, backslashes, no `.object`); the first answer wins.
/// That is how models that are no `.object` take part: a model asset (a reference ending in
/// `.meshasset`) or a terrain (`@terrain\<name>`) is made by its provider, usually with
/// [`LibraryObject::provided`]. A provided object is cached, counted in [`Library::rev`],
/// answered by [`Library::cached`] and [`Library::load`] and stands in the pick tree exactly
/// like one read from a file. A provider may block (it runs where `load` runs, on the IO pool);
/// when what it answers changes, its owner calls [`Library::forget`] with the reference.
pub struct Library {
    roots: Vec<PathBuf>,
    providers: parking_lot::RwLock<Vec<Provider>>,
    /// The providers of what a scene itself makes (`@...`): bound to that scene, so a fork gets
    /// none of them and none of what they made.
    of_scene: parking_lot::RwLock<Vec<Provider>>,
    cache: Mutex<FxHashMap<String, Slot>>,
    /// The file of each object read from one, as it was then.
    disk: Mutex<FxHashMap<String, Disk>>,
    listing: Mutex<Option<Arc<Vec<String>>>>,
    rev: RevCounter,
    /// The ground of the scene's voxel terrain (`crate::objects::voxels`), or why there is none.
    ground: parking_lot::RwLock<Option<Ground>>,
    /// What tells a surface's use, and how many times it was set.
    use_rule: parking_lot::RwLock<(u64, Option<UseRule>)>,
}

impl Library {
    /// `roots` in the order they win: the project's `rawdata\objects`, then the editor's.
    #[must_use]
    pub fn new(roots: Vec<PathBuf>) -> Self {
        Self {
            roots,
            providers: parking_lot::RwLock::new(Vec::new()),
            of_scene: parking_lot::RwLock::new(Vec::new()),
            cache: Mutex::new(FxHashMap::default()),
            disk: Mutex::new(FxHashMap::default()),
            listing: Mutex::new(None),
            rev: RevCounter::new(),
            ground: parking_lot::RwLock::new(None),
            use_rule: parking_lot::RwLock::new((0, None)),
        }
    }

    /// Sets what tells a surface's use (the compiler shaders of the linked game). The uses told
    /// before are told again when next asked for.
    pub fn set_use_rule(&self, rule: UseRule) {
        let mut slot = self.use_rule.write();
        *slot = (slot.0 + 1, Some(rule));
    }

    /// The use of every surface of an object, in the order of its surfaces: what its maker
    /// stated, else what the library's rule tells, else [`default_use`].
    #[must_use]
    pub fn uses(&self, o: &LibraryObject) -> Arc<[SurfaceUse]> {
        if let Some(stated) = &o.stated_uses {
            return stated.clone();
        }
        let (rev, rule) = {
            let slot = self.use_rule.read();
            (slot.0, slot.1.clone())
        };
        let mut held = o.uses.lock();
        if let Some((at, uses)) = held.as_ref()
            && *at == rev
        {
            return uses.clone();
        }
        let uses: Arc<[SurfaceUse]> = o
            .object
            .surfaces
            .iter()
            .map(|s| match &rule {
                Some(rule) => rule(&o.object, s),
                None => default_use(&o.object, s),
            })
            .collect();
        *held = Some((rev, uses.clone()));
        uses
    }

    /// A library of its own over the same roots and providers, holding what this one has read.
    /// What a long job reads (a level build): an object forgotten here afterwards - its file
    /// changed, the watcher lost count and everything is checked again - stays readable there,
    /// so nothing takes a model from under the job half way. What the scene itself makes of its
    /// own state (a terrain, a cut model: [`Self::add_scene_provider`]) is not taken over: the
    /// job makes it from the state of the scene it works on, with a provider of its own. What a
    /// provider of the library makes of the game (`@level\<name>`: a level whole) is the same
    /// for every state and is kept - made again it is seconds and the level twice in memory.
    #[must_use]
    pub fn fork(&self) -> Self {
        let cache: FxHashMap<String, Slot> = self
            .cache
            .lock()
            .iter()
            .filter(|(k, _)| !(k.starts_with(TERRAIN_PREFIX) || k.starts_with(CUT_PREFIX)))
            .map(|(k, s)| (k.clone(), s.clone()))
            .collect();
        Self {
            roots: self.roots.clone(),
            providers: parking_lot::RwLock::new(self.providers.read().clone()),
            of_scene: parking_lot::RwLock::new(Vec::new()),
            cache: Mutex::new(cache),
            disk: Mutex::new(self.disk.lock().clone()),
            listing: Mutex::new(self.listing.lock().clone()),
            rev: RevCounter::new(),
            ground: parking_lot::RwLock::new(None),
            use_rule: parking_lot::RwLock::new(self.use_rule.read().clone()),
        }
    }

    /// What "something under the roots changed and nobody says what" means: an object whose
    /// file is gone, is another file now or is no longer the one its reference names is
    /// forgotten, and so is every load that failed; what did not change stays, so a reader of
    /// the cache keeps every model that is still there. Objects a provider made are their
    /// owners'. Answers how many were dropped. Blocking.
    pub fn revalidate(&self) -> usize {
        let held: Vec<(String, PathBuf, Option<Disk>)> = {
            let cache = self.cache.lock();
            let disk = self.disk.lock();
            cache
                .iter()
                .filter_map(|(k, s)| match s {
                    Slot::Loaded(o) if !o.file.as_os_str().is_empty() => {
                        Some((k.clone(), o.file.clone(), disk.get(k).copied()))
                    }
                    _ => None,
                })
                .collect()
        };
        let stale: Vec<String> = held
            .into_iter()
            .filter(|(k, file, was)| {
                self.file_of(k).as_deref() != Some(file.as_path())
                    || std::fs::metadata(file).ok().map(|m| Disk::of(&m)) != *was
            })
            .map(|(k, _, _)| k)
            .collect();
        let mut cache = self.cache.lock();
        let before = cache.len();
        for k in &stale {
            cache.remove(k);
            self.disk.lock().remove(k);
        }
        cache.retain(|_, s| !matches!(s, Slot::Failed(_)));
        let dropped = before - cache.len();
        drop(cache);
        *self.listing.lock() = None;
        if dropped > 0 {
            self.rev.bump();
        }
        dropped
    }

    /// Adds a provider, asked after the ones added before it and before the roots.
    pub fn add_provider(&self, provider: Provider) {
        self.providers.write().push(provider);
    }

    /// Adds a provider of what one scene makes (`@terrain\...`, `@cut\...`): asked like any other, and left
    /// behind by [`Self::fork`].
    pub fn add_scene_provider(&self, provider: Provider) {
        self.of_scene.write().push(provider);
    }

    /// Every provider, the scene's first.
    fn asked(&self) -> Vec<Provider> {
        let mut all = self.of_scene.read().clone();
        all.extend(self.providers.read().iter().cloned());
        all
    }

    /// Drops one reference from what was read (loaded or failed), so the next load reads it
    /// again: its file or its provider's answer changed. Moves [`Self::rev`] when something
    /// was dropped; answers whether it was.
    pub fn forget(&self, reference: &str) -> bool {
        let key = normalize(reference);
        let gone = self.cache.lock().remove(&key).is_some();
        if gone {
            self.disk.lock().remove(&key);
            self.rev.bump();
        }
        gone
    }

    /// What a changed file of the roots means: an `.object` under a root is forgotten (and the
    /// listing read again). Answers whether the file was one of the library's.
    pub fn forget_file(&self, file: &Path) -> bool {
        if !file.extension().is_some_and(|x| x.eq_ignore_ascii_case("object")) {
            return false;
        }
        let Some(rel) = self.roots.iter().find_map(|r| file.strip_prefix(r).ok()) else { return false };
        let reference = normalize(&rel.to_string_lossy());
        *self.listing.lock() = None;
        self.forget(&reference);
        true
    }

    /// Moves whenever an object is loaded: what a pick tree over the scene's boxes depends on.
    #[must_use]
    pub fn rev(&self) -> Rev {
        self.rev.get()
    }

    #[must_use]
    pub fn roots(&self) -> &[PathBuf] {
        &self.roots
    }

    /// The ground of the scene's voxel terrain, as last made.
    #[must_use]
    pub fn ground(&self) -> Option<Arc<gz_voxel::World>> {
        self.ground.read().as_ref().and_then(|g| g.as_ref().ok().cloned())
    }

    /// Why the voxel terrain of the scene has no ground; `None` while it has one, or while the
    /// scene has no such terrain.
    #[must_use]
    pub fn ground_missing(&self) -> Option<gz_voxel::Missing> {
        self.ground.read().as_ref().and_then(|g| g.as_ref().err().cloned())
    }

    /// Puts a ground in the place of the one there is; answers whether it is another one.
    pub fn set_ground(&self, ground: Option<Ground>) -> bool {
        let mut slot = self.ground.write();
        let same = match (&*slot, &ground) {
            (Some(Ok(a)), Some(Ok(b))) => {
                a.stamp == b.stamp && a.refused == b.refused && a.field.of_one_library(&b.field)
            }
            (Some(Err(a)), Some(Err(b))) => a == b,
            (None, None) => true,
            _ => false,
        };
        if same {
            return false;
        }
        *slot = ground;
        drop(slot);
        self.rev.bump();
        true
    }

    /// The box of what a reference names, in its own space; the ground's in the world.
    #[must_use]
    pub fn box_of(&self, name: &str) -> Option<Aabb> {
        if name == GROUND_REFERENCE {
            return self.ground().map(|w| ground_box(&w));
        }
        self.cached(name).map(|o| o.bounds)
    }

    /// What is loaded, without touching a file.
    #[must_use]
    pub fn cached(&self, name: &str) -> Option<Arc<LibraryObject>> {
        match self.cache.lock().get(&normalize(name)) {
            Some(Slot::Loaded(o)) => Some(o.clone()),
            _ => None,
        }
    }

    /// The object a provider answers for a reference: a model that is no file. `None` for a
    /// reference no provider knows - the roots are not asked. Loaded once and shared like any
    /// other. Blocking: call it on the IO pool.
    pub fn provided(&self, name: &str) -> Option<Arc<LibraryObject>> {
        let key = normalize(name);
        if let Some(slot) = self.cache.lock().get(&key) {
            return match slot {
                Slot::Loaded(o) if o.file.as_os_str().is_empty() => Some(o.clone()),
                _ => None,
            };
        }
        let providers = self.asked();
        let made = providers.iter().find_map(|p| p(&key))?;
        let mut cache = self.cache.lock();
        if let Some(Slot::Loaded(o)) = cache.get(&key) {
            return Some(o.clone());
        }
        cache.insert(key, Slot::Loaded(made.clone()));
        self.rev.bump();
        Some(made)
    }

    /// The name the renderer keeps a reference's mesh under: the reference itself for a file,
    /// and for an object made in memory the reference with its stamp, so a model whose source
    /// changed is a new mesh and the old one is simply no longer asked for.
    #[must_use]
    pub fn mesh_key(&self, name: &str) -> String {
        match self.cached(name) {
            Some(o) if o.file.as_os_str().is_empty() => format!("{name}{MESH_STAMP}{:016x}", o.stamp),
            _ => name.to_owned(),
        }
    }

    /// The reference of a [`Self::mesh_key`].
    #[must_use]
    pub fn reference_of(mesh_key: &str) -> &str {
        mesh_key.rsplit_once(MESH_STAMP).map_or(mesh_key, |(r, _)| r)
    }

    /// The file a reference names, in the first root that has it. Blocking.
    #[must_use]
    pub fn file_of(&self, name: &str) -> Option<PathBuf> {
        let rel = format!("{}.object", normalize(name));
        self.roots.iter().map(|r| r.join(&rel)).find(|p| p.is_file())
    }

    /// A reference loaded once and shared. Blocking: call it on the IO pool.
    pub fn load(&self, name: &str) -> Result<Arc<LibraryObject>, String> {
        let key = normalize(name);
        match self.cache.lock().get(&key) {
            Some(Slot::Loaded(o)) => return Ok(o.clone()),
            Some(Slot::Failed(e)) => return Err(e.clone()),
            None => {}
        }
        let result = self.read(&key);
        let mut cache = self.cache.lock();
        // another thread loaded it meanwhile: keep the one there, the revision moved for it
        if let Some(Slot::Loaded(o)) = cache.get(&key) {
            return Ok(o.clone());
        }
        match &result {
            Ok(o) => {
                cache.insert(key, Slot::Loaded(o.clone()));
                self.rev.bump();
            }
            Err(e) => {
                // what a provider makes from the scene itself (`@terrain\...`, `@cut\...`) may
                // only not be there yet - asked for before the scene that holds it was published:
                // such a miss is not remembered, the next asker gets it made
                if !key.starts_with('@') {
                    cache.insert(key, Slot::Failed(e.clone()));
                }
            }
        }
        result
    }

    fn read(&self, key: &str) -> Result<Arc<LibraryObject>, String> {
        let providers = self.asked();
        if let Some(o) = providers.iter().find_map(|p| p(key)) {
            return Ok(o);
        }
        let file = self.file_of(key).ok_or_else(|| format!("Can't find file '{key}.object'"))?;
        let cannot = |e: std::io::Error| format!("Can't read '{}': {e}", file.display());
        // one open for the file's state and its bytes
        let mut opened = std::fs::File::open(&file).map_err(cannot)?;
        let disk = opened.metadata().ok().map(|m| Disk::of(&m));
        let mut bytes = Vec::with_capacity(disk.map_or(0, |d| usize::try_from(d.len).unwrap_or(0)));
        std::io::Read::read_to_end(&mut opened, &mut bytes).map_err(cannot)?;
        drop(opened);
        if let Some(d) = disk {
            self.disk.lock().insert(key.to_owned(), d);
        }
        let object = EditObject::read(&bytes).map_err(|e| format!("Can't load '{}': {e}", file.display()))?;
        let mut made = LibraryObject::from_object(key, file, object);
        // FNV-1a over the file: stable, and cheap beside reading the model
        made.stamp = bytes
            .iter()
            .fold(0xcbf2_9ce4_8422_2325_u64, |h, b| (h ^ u64::from(*b)).wrapping_mul(0x0100_0000_01b3));
        Ok(Arc::new(made))
    }

    /// Loads many references at once on the rayon pool this is called in. Blocking.
    pub fn prefetch(&self, names: &[SmolStr]) {
        use rayon::prelude::*;
        let missing: Vec<&SmolStr> = {
            let cache = self.cache.lock();
            names.iter().filter(|n| !n.is_empty() && !cache.contains_key(&normalize(n))).collect()
        };
        missing.par_iter().for_each(|n| {
            let _ = self.load(n);
        });
    }

    /// Forgets what was read: the files changed.
    pub fn clear(&self) {
        self.cache.lock().clear();
        self.disk.lock().clear();
        *self.listing.lock() = None;
        self.rev.bump();
    }

    /// Every reference name the roots hold, sorted, each once. Read once and kept
    /// until [`Self::clear`]. Blocking.
    pub fn list(&self) -> Arc<Vec<String>> {
        if let Some(l) = self.listing.lock().as_ref() {
            return l.clone();
        }
        let mut names: Vec<String> = Vec::new();
        for root in &self.roots {
            collect(root, root, &mut names);
        }
        names.sort();
        names.dedup();
        let names = Arc::new(names);
        *self.listing.lock() = Some(names.clone());
        names
    }
}

fn collect(root: &Path, dir: &Path, out: &mut Vec<String>) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let p = e.path();
        let name = e.file_name().to_string_lossy().into_owned();
        if gz_project::is_tooling_entry(&name) {
            continue;
        }
        if p.is_dir() {
            collect(root, &p, out);
        } else if p.extension().is_some_and(|x| x.eq_ignore_ascii_case("object"))
            && let Ok(rel) = p.with_extension("").strip_prefix(root)
        {
            out.push(normalize(&rel.to_string_lossy()));
        }
    }
}

/// `$groups$` (`rawdata\groups`): the `.group` files Groups lists.
#[must_use]
pub fn list_groups(root: &Path) -> Vec<String> {
    // lower case, in byte order, like every list of the editor's files
    gz_project::editor_file_list(root, "group")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_compiled_model_says_where_its_bones_stand_at_rest() {
        let mut hand = gz_fmt_object::Mat4::IDENTITY;
        hand.set_c(Vec3::new(0.3, 1.2, 0.1));
        let mut made = LibraryObject::provided("actors\\stalker.ogf", EditObject::default());
        assert_eq!(made.bone_at_rest("bip01_l_hand"), None);
        made.rest_bones = Some(
            vec![
                (SmolStr::new("bip01"), gz_fmt_object::Mat4::IDENTITY),
                (SmolStr::new("bip01_l_hand"), hand),
            ]
            .into(),
        );
        // found in any case, as the game finds a bone
        assert_eq!(made.bone_at_rest("Bip01_L_Hand"), Some(hand));
        assert_eq!(made.bone_at_rest("bip01_r_hand"), None);
    }

    #[test]
    fn names_are_normalized() {
        assert_eq!(normalize("Props/Box_1.object"), "props\\box_1");
        assert_eq!(normalize("props\\box_1"), "props\\box_1");
    }

    /// A folder of the test's own with library objects `names` in it.
    fn root_with(tag: &str, names: &[&str]) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("gz-library-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        for n in names {
            std::fs::write(dir.join(format!("{n}.object")), EditObject::default().write()).unwrap();
        }
        dir
    }

    #[test]
    fn a_fork_keeps_what_the_library_forgets() {
        let dir = root_with("fork", &["a", "b"]);
        let lib = Library::new(vec![dir.clone()]);
        lib.load("a").expect("a");
        lib.load("b").expect("b");
        let own = lib.fork();
        lib.clear();
        assert!(lib.cached("a").is_none());
        assert!(own.cached("a").is_some() && own.cached("b").is_some(), "the fork holds what was read");
        // the fork reads on its own, and nothing it reads reaches the library it came from
        std::fs::write(dir.join("c.object"), EditObject::default().write()).unwrap();
        own.load("c").expect("c");
        assert!(lib.cached("c").is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_rescan_drops_only_what_changed() {
        let dir = root_with("rescan", &["a", "b", "c"]);
        let lib = Library::new(vec![dir.clone()]);
        for n in ["a", "b", "c"] {
            lib.load(n).expect(n);
        }
        assert!(lib.load("d").is_err());
        // nothing changed: every object stays, the failure is asked again
        assert_eq!(lib.revalidate(), 1);
        assert!(["a", "b", "c"].iter().all(|n| lib.cached(n).is_some()));
        assert_eq!(lib.revalidate(), 0, "nothing left to ask again");
        let rev = lib.rev();
        // b is another file now, c is gone
        std::fs::write(dir.join("b.object"), b"another file").unwrap();
        std::fs::remove_file(dir.join("c.object")).unwrap();
        assert_eq!(lib.revalidate(), 2);
        assert_ne!(lib.rev(), rev);
        assert!(lib.cached("a").is_some() && lib.cached("b").is_none() && lib.cached("c").is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_rescan_drops_an_object_another_root_now_answers() {
        let low = root_with("rescan-low", &["a"]);
        let high = root_with("rescan-high", &[]);
        let lib = Library::new(vec![high.clone(), low.clone()]);
        lib.load("a").expect("a");
        assert_eq!(lib.revalidate(), 0);
        // the project gets an object of the same name: the library's own is no longer the one
        std::fs::write(high.join("a.object"), EditObject::default().write()).unwrap();
        assert_eq!(lib.revalidate(), 1);
        assert_eq!(lib.load("a").expect("a").file, high.join("a.object"));
        let _ = std::fs::remove_dir_all(&low);
        let _ = std::fs::remove_dir_all(&high);
    }

    #[test]
    fn a_missing_reference_fails_once_and_is_remembered() {
        let lib = Library::new(vec![PathBuf::from("Z:\\nowhere")]);
        assert!(lib.load("a\\b").is_err());
        assert!(lib.load("a\\b").is_err());
        assert!(lib.cached("a\\b").is_none());
    }

    #[test]
    fn a_miss_of_a_model_the_scene_makes_is_not_remembered() {
        let lib = Library::new(vec![PathBuf::from("Z:\\nowhere")]);
        let there = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let t = there.clone();
        lib.add_provider(Arc::new(move |name: &str| {
            (name == "@terrain\\yard" && t.load(std::sync::atomic::Ordering::Relaxed))
                .then(|| Arc::new(LibraryObject::provided(name, EditObject::default())))
        }));
        // asked for before its scene holds it: not there, and not held against it
        assert!(lib.load("@terrain\\yard").is_err());
        there.store(true, std::sync::atomic::Ordering::Relaxed);
        assert!(lib.load("@terrain\\yard").is_ok());
        assert!(lib.cached("@terrain\\yard").is_some());
        // a file that is not there stays not there until it is forgotten
        assert!(lib.load("props\\box").is_err());
        assert!(lib.load("props\\box").is_err_and(|e| e.contains("Can't find")));
    }

    #[test]
    fn an_object_made_in_memory_has_a_mesh_key_that_follows_its_stamp() {
        let lib = Library::new(vec![PathBuf::from("Z:\\nowhere")]);
        let stamp = Arc::new(std::sync::atomic::AtomicU64::new(7));
        let s = stamp.clone();
        lib.add_provider(Arc::new(move |name: &str| {
            (name == "models\\wall.meshasset").then(|| {
                let mut o = LibraryObject::provided(name, EditObject::default());
                o.stamp = s.load(std::sync::atomic::Ordering::Relaxed);
                Arc::new(o)
            })
        }));
        // a reference no provider knows is not looked for in the roots
        assert!(lib.provided("props\\box").is_none());
        assert!(lib.cached("props\\box").is_none());
        // before it is loaded the key is the reference; then the reference with its stamp
        assert_eq!(lib.mesh_key("Models/Wall.meshasset"), "Models/Wall.meshasset");
        let Some(o) = lib.provided("Models/Wall.meshasset") else { panic!("not provided") };
        assert!(o.file.as_os_str().is_empty() && o.stamp == 7);
        let key = lib.mesh_key("models\\wall.meshasset");
        assert_eq!(key, "models\\wall.meshasset|0000000000000007");
        assert_eq!(Library::reference_of(&key), "models\\wall.meshasset");
        assert_eq!(Library::reference_of("props\\box"), "props\\box");
        // its source changed: forgotten, made again, a new key
        stamp.store(9, std::sync::atomic::Ordering::Relaxed);
        assert!(lib.forget("models\\wall.meshasset"));
        assert!(lib.provided("models\\wall.meshasset").is_some_and(|o| o.stamp == 9));
        assert_eq!(lib.mesh_key("models\\wall.meshasset"), "models\\wall.meshasset|0000000000000009");
    }
}
