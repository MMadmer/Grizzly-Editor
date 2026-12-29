//! The editor's own asset kinds. The extension is the kind; only a character is looked INTO,
//! to tell a template from a character. The UI maps a kind to its icon. The media kinds - a
//! model, a texture, a sound over a source file beside them, a sound event made of sounds, the mix
//! of all sounds - are kinds of their own too ([`MediaKind`], and [`AssetKind::Model`] / `Texture` /
//! `Sound` / `SoundEvent` / `SoundMix` for what lists every kind).

use serde::Serialize;

/// How much of an `.npcasset` [`kind_of`] needs: a template says so in its first line or two.
pub const HEAD_LEN: usize = 1023;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum AssetKind {
    Quest,
    Behaviour,
    Character,
    CharacterTemplate,
    Pda,
    /// An inventory item, new or a change of one that exists (`.itemasset`).
    Item,
    /// What the module puts on a trader's shelf (`.tradeasset`), what the dead carry
    /// (`.lootasset`), recipes (`.recipeasset`): the [`TableKind`]s.
    Trade,
    Loot,
    Recipes,
    /// A story of the air: what people of the game's world write to each other (`.storyasset`).
    Story,
    /// A model asset (`.meshasset`), a texture asset (`.texasset`), a sound asset (`.sndasset`), a
    /// sound event (`.sndevent`), a sound mix (`.sndmix`): the [`MediaKind`]s.
    Model,
    Texture,
    Sound,
    SoundEvent,
    SoundMix,
    /// The project file (`<Name>.grizzly`): the project itself, never a tile of the Content
    /// Browser.
    Project,
}

impl AssetKind {
    /// What the author calls it.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            AssetKind::Quest => "quest",
            AssetKind::Behaviour => "behaviour graph",
            AssetKind::Character => "character",
            AssetKind::CharacterTemplate => "character template",
            AssetKind::Pda => "PDA interface",
            AssetKind::Item => "item",
            AssetKind::Trade | AssetKind::Loot | AssetKind::Recipes => {
                self.table().map_or("", TableKind::name)
            }
            AssetKind::Story => "story",
            AssetKind::Model => MediaKind::Model.name(),
            AssetKind::Texture => MediaKind::Texture.name(),
            AssetKind::Sound => MediaKind::Sound.name(),
            AssetKind::SoundEvent => MediaKind::SoundEvent.name(),
            AssetKind::SoundMix => MediaKind::SoundMix.name(),
            AssetKind::Project => "project",
        }
    }

    /// The extension of its file, with the dot.
    #[must_use]
    pub fn extension(self) -> &'static str {
        match self {
            AssetKind::Quest => ".nqasset",
            AssetKind::Behaviour => ".behasset",
            AssetKind::Character | AssetKind::CharacterTemplate => ".npcasset",
            AssetKind::Pda => ".pdaasset",
            AssetKind::Item => ".itemasset",
            AssetKind::Trade | AssetKind::Loot | AssetKind::Recipes => {
                self.table().map_or("", TableKind::extension)
            }
            AssetKind::Story => ".storyasset",
            AssetKind::Model
            | AssetKind::Texture
            | AssetKind::Sound
            | AssetKind::SoundEvent
            | AssetKind::SoundMix => self.media().map_or("", MediaKind::extension),
            AssetKind::Project => crate::project::EXTENSION,
        }
    }

    /// The key that names the kind and its format version in the file (`nq = 2`).
    #[must_use]
    pub fn header(self) -> &'static str {
        match self {
            AssetKind::Quest => "nq",
            AssetKind::Behaviour => "beh",
            AssetKind::Character | AssetKind::CharacterTemplate => "npc",
            AssetKind::Pda => "pda",
            AssetKind::Item => "item",
            AssetKind::Trade | AssetKind::Loot | AssetKind::Recipes => {
                self.table().map_or("", TableKind::header)
            }
            AssetKind::Story => "story",
            AssetKind::Model
            | AssetKind::Texture
            | AssetKind::Sound
            | AssetKind::SoundEvent
            | AssetKind::SoundMix => self.media().map_or("", MediaKind::header),
            AssetKind::Project => crate::project::HEADER,
        }
    }

    /// The format version this editor writes and the newest it reads.
    #[must_use]
    pub fn version(self) -> u32 {
        match self {
            // 2: a signal's plain name is the graph's own module's (gz-nq's kind.rs, the step)
            AssetKind::Quest | AssetKind::Behaviour => 2,
            AssetKind::Pda | AssetKind::Item => 1,
            AssetKind::Character | AssetKind::CharacterTemplate => 1,
            AssetKind::Trade | AssetKind::Loot | AssetKind::Recipes | AssetKind::Story => 1,
            AssetKind::Model
            | AssetKind::Texture
            | AssetKind::Sound
            | AssetKind::SoundEvent
            | AssetKind::SoundMix => self.media().map_or(1, MediaKind::version),
            AssetKind::Project => crate::project::VERSION,
        }
    }

    /// The media kind it is, for a model, a texture, a sound, a sound event or a sound mix.
    #[must_use]
    pub fn media(self) -> Option<MediaKind> {
        match self {
            AssetKind::Model => Some(MediaKind::Model),
            AssetKind::Texture => Some(MediaKind::Texture),
            AssetKind::Sound => Some(MediaKind::Sound),
            AssetKind::SoundEvent => Some(MediaKind::SoundEvent),
            AssetKind::SoundMix => Some(MediaKind::SoundMix),
            _ => None,
        }
    }

    /// The table kind it is, for a trader, a loot table or recipes.
    #[must_use]
    pub fn table(self) -> Option<TableKind> {
        match self {
            AssetKind::Trade => Some(TableKind::Trade),
            AssetKind::Loot => Some(TableKind::Loot),
            AssetKind::Recipes => Some(TableKind::Recipes),
            _ => None,
        }
    }

    /// The kind of a file: the one of the extension (a character template reads as a character).
    #[must_use]
    pub fn of_extension(name: &str) -> Option<AssetKind> {
        kind_of(name, None)
    }

    /// Every kind with a file of its own, one per extension.
    pub const FILES: [AssetKind; 14] = [
        AssetKind::Quest,
        AssetKind::Behaviour,
        AssetKind::Character,
        AssetKind::Pda,
        AssetKind::Item,
        AssetKind::Trade,
        AssetKind::Loot,
        AssetKind::Recipes,
        AssetKind::Story,
        AssetKind::Model,
        AssetKind::Texture,
        AssetKind::Sound,
        AssetKind::SoundEvent,
        AssetKind::SoundMix,
    ];
}

impl From<MediaKind> for AssetKind {
    fn from(kind: MediaKind) -> Self {
        match kind {
            MediaKind::Model => AssetKind::Model,
            MediaKind::Texture => AssetKind::Texture,
            MediaKind::Sound => AssetKind::Sound,
            MediaKind::SoundEvent => AssetKind::SoundEvent,
            MediaKind::SoundMix => AssetKind::SoundMix,
        }
    }
}

impl From<TableKind> for AssetKind {
    fn from(kind: TableKind) -> Self {
        match kind {
            TableKind::Trade => AssetKind::Trade,
            TableKind::Loot => AssetKind::Loot,
            TableKind::Recipes => AssetKind::Recipes,
        }
    }
}

/// The table kinds: what a module adds to a table of the game that many things share, written in a
/// file of the side that owns the rows - a trader's shelf, what the dead carry, recipes. An item
/// never says any of it; the game reads the rows (`docs/ASSETS.md`, "One thing, one place").
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum TableKind {
    Trade,
    Loot,
    Recipes,
}

impl TableKind {
    pub const ALL: [TableKind; 3] = [TableKind::Trade, TableKind::Loot, TableKind::Recipes];

    /// What the author calls it.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            TableKind::Trade => "trader",
            TableKind::Loot => "loot table",
            TableKind::Recipes => "recipes",
        }
    }

    /// The extension of its file, with the dot.
    #[must_use]
    pub fn extension(self) -> &'static str {
        match self {
            TableKind::Trade => ".tradeasset",
            TableKind::Loot => ".lootasset",
            TableKind::Recipes => ".recipeasset",
        }
    }

    /// The key that names the kind and its format version in the file (`trade = 1`).
    #[must_use]
    pub fn header(self) -> &'static str {
        match self {
            TableKind::Trade => "trade",
            TableKind::Loot => "loot",
            TableKind::Recipes => "recipe",
        }
    }

    /// The key of the file's rows.
    #[must_use]
    pub fn rows(self) -> &'static str {
        match self {
            TableKind::Trade => "stock",
            TableKind::Loot => "drops",
            TableKind::Recipes => "recipes",
        }
    }

    /// The table kind of a file, by its extension (any case).
    #[must_use]
    pub fn of_file(name: &str) -> Option<TableKind> {
        let ext = name.rfind('.').and_then(|d| name.get(d..))?;
        Self::ALL.into_iter().find(|k| k.extension().eq_ignore_ascii_case(ext))
    }
}

/// The media kinds: a text asset that describes a source file of a common format beside it (a
/// model, a texture, a sound), or what has no source: what other sounds make together (a sound
/// event) and how the buses of all sounds are mixed (a sound mix). The module build publishes the
/// description and the data baked from the source under the game's place for the asset's name; the
/// asset where it lies and its source never ship. The extension is the kind; nothing in the file
/// needs to be looked into.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum MediaKind {
    Model,
    Texture,
    Sound,
    SoundEvent,
    SoundMix,
}

impl MediaKind {
    pub const ALL: [MediaKind; 5] =
        [MediaKind::Model, MediaKind::Texture, MediaKind::Sound, MediaKind::SoundEvent, MediaKind::SoundMix];

    /// What the author calls it.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            MediaKind::Model => "model",
            MediaKind::Texture => "texture",
            MediaKind::Sound => "sound",
            MediaKind::SoundEvent => "sound event",
            MediaKind::SoundMix => "sound mix",
        }
    }

    /// The extension of its file, with the dot.
    #[must_use]
    pub fn extension(self) -> &'static str {
        match self {
            MediaKind::Model => ".meshasset",
            MediaKind::Texture => ".texasset",
            MediaKind::Sound => ".sndasset",
            MediaKind::SoundEvent => ".sndevent",
            MediaKind::SoundMix => ".sndmix",
        }
    }

    /// The key that names the kind and its format version in the file (`mesh = 1`).
    #[must_use]
    pub fn header(self) -> &'static str {
        match self {
            MediaKind::Model => "mesh",
            MediaKind::Texture => "tex",
            MediaKind::Sound => "snd",
            MediaKind::SoundEvent => "sndevent",
            MediaKind::SoundMix => "sndmix",
        }
    }

    /// The format version this editor writes and the newest it reads.
    #[must_use]
    pub fn version(self) -> u32 {
        1
    }

    /// The media kind of a file, by its extension (any case).
    #[must_use]
    pub fn of_file(name: &str) -> Option<MediaKind> {
        let ext = name.rfind('.').and_then(|d| name.get(d..))?;
        Self::ALL.into_iter().find(|k| k.extension().eq_ignore_ascii_case(ext))
    }
}

/// The extensions of the editor's own kinds: the one list every caller asks.
pub const OWN_EXTENSIONS: [&str; 14] = [
    ".nqasset",
    ".behasset",
    ".npcasset",
    ".pdaasset",
    ".itemasset",
    ".tradeasset",
    ".lootasset",
    ".recipeasset",
    ".storyasset",
    ".meshasset",
    ".texasset",
    ".sndasset",
    ".sndevent",
    ".sndmix",
];

/// The own extension `name` ends in, as written (a slice of `name`, the dot included). A dot in
/// a folder of the path is no extension, and an extension alone is no name.
#[must_use]
pub fn own_extension(name: &str) -> Option<&str> {
    let dot = name.rfind('.')?;
    if dot == 0 {
        return None;
    }
    let ext = name.get(dot..)?;
    if ext.contains(['\\', '/']) || name[..dot].ends_with(['\\', '/']) {
        return None;
    }
    OWN_EXTENSIONS.iter().any(|e| e.eq_ignore_ascii_case(ext)).then_some(ext)
}

/// Whether [`kind_of`] needs the first [`HEAD_LEN`] bytes of this file.
#[must_use]
pub fn needs_head(name: &str) -> bool {
    name.rfind('.').and_then(|d| name.get(d..)).is_some_and(|e| e.eq_ignore_ascii_case(".npcasset"))
}

/// What the file `name` is. `head` is the start of the file, for an `.npcasset` only (see
/// [`needs_head`]); without it a character reads as a character.
#[must_use]
pub fn kind_of(name: &str, head: Option<&[u8]>) -> Option<AssetKind> {
    let ext = name.rfind('.').and_then(|d| name.get(d..))?;
    let is = |e: &str| ext.eq_ignore_ascii_case(e);
    if is(".nqasset") {
        Some(AssetKind::Quest)
    } else if is(".behasset") {
        Some(AssetKind::Behaviour)
    } else if is(".pdaasset") {
        Some(AssetKind::Pda)
    } else if is(".itemasset") {
        Some(AssetKind::Item)
    } else if is(".storyasset") {
        Some(AssetKind::Story)
    } else if let Some(table) = TableKind::of_file(name) {
        Some(table.into())
    } else if let Some(media) = MediaKind::of_file(name) {
        Some(media.into())
    } else if is(crate::project::EXTENSION) {
        Some(AssetKind::Project)
    } else if is(".npcasset") {
        let head = head.map(|h| h.get(..HEAD_LEN).unwrap_or(h));
        if head.is_some_and(|h| head_says(h, "abstract", "true")) {
            Some(AssetKind::CharacterTemplate)
        } else {
            Some(AssetKind::Character)
        }
    } else {
        None
    }
}

fn is_word(c: u8) -> bool {
    c.is_ascii_alphanumeric() || c == b'_'
}

/// `key = "value"` or `key = value`, as the canonical writer spells it and a hand-written file
/// is likely to. ASCII case is ignored.
#[must_use]
pub fn head_says(text: &[u8], key: &str, value: &str) -> bool {
    let key = key.as_bytes();
    let value = value.as_bytes();
    let len = text.len();
    let mut i = 0;
    while i + key.len() < len {
        let starts_word = i == 0 || text.get(i - 1).is_some_and(|&c| !is_word(c));
        if starts_word && text.get(i..i + key.len()).is_some_and(|k| k.eq_ignore_ascii_case(key)) {
            let mut j = i + key.len();
            if !text.get(j).is_some_and(|&c| is_word(c)) {
                while text.get(j).is_some_and(|&c| c == b' ' || c == b'\t') {
                    j += 1;
                }
                if text.get(j) == Some(&b'=') {
                    j += 1;
                    while text.get(j).is_some_and(|&c| c == b' ' || c == b'\t' || c == b'"') {
                        j += 1;
                    }
                    if text.get(j..j + value.len()).is_some_and(|v| v.eq_ignore_ascii_case(value)) {
                        return true;
                    }
                }
            }
        }
        i += 1;
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn own_extensions() {
        assert_eq!(own_extension("Intro.NQASSET"), Some(".NQASSET"));
        assert_eq!(own_extension("route.v2.behasset"), Some(".behasset"));
        assert_eq!(own_extension(".npcasset"), None);
        assert_eq!(own_extension("a.pdaasset/x"), None);
        assert_eq!(own_extension("dir/.nqasset"), None);
        assert_eq!(own_extension("model.ogf"), None);
        assert_eq!(own_extension("noext"), None);
        assert_eq!(own_extension("walls/Brick.TexAsset"), Some(".TexAsset"));
        assert_eq!(own_extension("wall.meshasset"), Some(".meshasset"));
        assert_eq!(own_extension("hum.sndasset"), Some(".sndasset"));
        assert_eq!(own_extension("uaz/Engine.SndEvent"), Some(".SndEvent"));
        assert_eq!(own_extension("mix/Dream.SndMix"), Some(".SndMix"));
        assert_eq!(own_extension("items/Sil.ItemAsset"), Some(".ItemAsset"));
        assert_eq!(own_extension("trade/Military.TradeAsset"), Some(".TradeAsset"));
        assert_eq!(own_extension("loot/dead.lootasset"), Some(".lootasset"));
        assert_eq!(own_extension("craft/bench.recipeasset"), Some(".recipeasset"));
        assert_eq!(own_extension("air/Lost.StoryAsset"), Some(".StoryAsset"));
    }

    #[test]
    fn media_kinds_by_extension() {
        assert_eq!(MediaKind::of_file("a/b/wall.MESHASSET"), Some(MediaKind::Model));
        assert_eq!(MediaKind::of_file("brick.texasset"), Some(MediaKind::Texture));
        assert_eq!(MediaKind::of_file("hum.sndasset"), Some(MediaKind::Sound));
        assert_eq!(MediaKind::of_file("engine.SNDEVENT"), Some(MediaKind::SoundEvent));
        assert_eq!(MediaKind::of_file("dream.SndMix"), Some(MediaKind::SoundMix));
        assert_eq!(MediaKind::of_file("wall.glb"), None);
        assert_eq!(MediaKind::Texture.header(), "tex");
        // a media asset is a kind of the editor's own, told by its extension alone
        assert_eq!(kind_of("wall.meshasset", None), Some(AssetKind::Model));
        assert_eq!(kind_of("a/Brick.TEXASSET", Some(b"abstract = true")), Some(AssetKind::Texture));
        assert_eq!(kind_of("hum.sndasset", None), Some(AssetKind::Sound));
        assert_eq!(kind_of("wall.glb", None), None);
        for k in MediaKind::ALL {
            let a = AssetKind::from(k);
            assert_eq!(
                (a.media(), a.extension(), a.header(), a.name()),
                (Some(k), k.extension(), k.header(), k.name())
            );
            assert!(AssetKind::FILES.contains(&a));
        }
        assert_eq!(AssetKind::Quest.media(), None);
    }

    #[test]
    fn kinds_by_name_and_head() {
        assert_eq!(kind_of("q.nqasset", None), Some(AssetKind::Quest));
        assert_eq!(kind_of("b.behasset", None), Some(AssetKind::Behaviour));
        assert_eq!(kind_of("p.pdaasset", None), Some(AssetKind::Pda));
        assert_eq!(kind_of("w.itemasset", None), Some(AssetKind::Item));
        assert_eq!(kind_of("air/Lost.STORYASSET", None), Some(AssetKind::Story));
        for k in TableKind::ALL {
            let a = AssetKind::from(k);
            assert_eq!(kind_of(&format!("x{}", k.extension().to_ascii_uppercase()), None), Some(a));
            assert_eq!(
                (a.table(), a.extension(), a.header(), a.name()),
                (Some(k), k.extension(), k.header(), k.name())
            );
            assert!(AssetKind::FILES.contains(&a));
        }
        assert_eq!(AssetKind::Item.table(), None);
        assert_eq!(kind_of("c.npcasset", None), Some(AssetKind::Character));
        assert_eq!(
            kind_of("c.npcasset", Some(b"return {\n  abstract = true,\n")),
            Some(AssetKind::CharacterTemplate)
        );
        assert_eq!(
            kind_of("c.npcasset", Some(b"return { abstract = \"TRUE\" }")),
            Some(AssetKind::CharacterTemplate)
        );
        assert_eq!(
            kind_of("c.npcasset", Some(b"return { not_abstract = true }")),
            Some(AssetKind::Character)
        );
        assert_eq!(kind_of("c.npcasset", Some(b"return { abstract = false }")), Some(AssetKind::Character));
        assert_eq!(kind_of("x.ltx", None), None);
        assert!(needs_head("A.NpcAsset"));
        assert!(!needs_head("a.nqasset"));
    }

    #[test]
    fn names() {
        assert_eq!(AssetKind::Pda.name(), "PDA interface");
        assert_eq!(AssetKind::CharacterTemplate.extension(), ".npcasset");
        let story = AssetKind::Story;
        assert_eq!(
            (story.name(), story.extension(), story.header(), story.version()),
            ("story", ".storyasset", "story", 1)
        );
        assert_eq!((story.media(), story.table()), (None, None));
    }

    #[test]
    fn every_file_kind_is_known_by_its_extension() {
        assert_eq!(AssetKind::FILES.map(AssetKind::extension), OWN_EXTENSIONS);
        for k in AssetKind::FILES {
            assert_eq!(AssetKind::of_extension(&format!("x{}", k.extension())), Some(k));
        }
    }
}
