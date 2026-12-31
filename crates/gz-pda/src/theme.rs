//! The looks of the game's interface as far as a layout names them (`look`, `row_look`): the named
//! colours and styles of `configs\\ui\\ui_theme.xml`, then of every `ui_theme_<name>.xml` in name
//! order, the later one replacing what it names. A look is read as its fill, line, corners and text
//! in the four states an item of a layout has; the material it is made of is the game's to draw.

use std::collections::BTreeMap;

use gz_fmt_xml::{Document, Kind, NodeId};

/// The state an item is drawn in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LookState {
    Normal,
    Highlight,
    Pushed,
    Checked,
}

const STATES: [(&str, LookState); 4] = [
    ("normal", LookState::Normal),
    ("highlight", LookState::Highlight),
    ("pushed", LookState::Pushed),
    ("checked", LookState::Checked),
];

/// The kinds of a look whose fill covers what it lies on; the others are drawn with it: a sign,
/// the lines of a screen.
const COVERS: [&str; 11] =
    ["box", "glass", "well", "plate", "slab", "pressed", "rail", "net", "raster", "stencil", "torn"];

/// A look in one state: colours as ARGB, lengths in units of the game's 768-line screen. The fill
/// of a look that covers nothing is 0.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Face {
    pub fill: u32,
    pub line: u32,
    pub border: f32,
    pub radius: f32,
    pub text: Option<u32>,
}

/// What a node of a style says; nothing where it is silent.
#[derive(Clone, Copy, Debug, Default)]
struct Said {
    covers: Option<bool>,
    fill: Option<u32>,
    line: Option<u32>,
    border: Option<f32>,
    radius: Option<f32>,
    text: Option<u32>,
}

impl Said {
    fn over(self, below: Self) -> Self {
        Self {
            covers: self.covers.or(below.covers),
            fill: self.fill.or(below.fill),
            line: self.line.or(below.line),
            border: self.border.or(below.border),
            radius: self.radius.or(below.radius),
            text: self.text.or(below.text),
        }
    }
}

/// A named look: what each state says itself, the normal one first.
#[derive(Clone, Debug, Default)]
pub struct ThemeLook {
    said: [Said; 4],
}

impl ThemeLook {
    /// The look in a state: what the state does not say is the normal look's.
    #[must_use]
    pub fn face(&self, state: LookState) -> Face {
        let [normal, ..] = self.said;
        let said = self.said.get(state as usize).copied().unwrap_or_default().over(normal);
        Face {
            fill: said.fill.filter(|_| said.covers != Some(false)).unwrap_or(0),
            line: said.line.unwrap_or(0),
            border: said.border.unwrap_or(0.0),
            radius: said.radius.unwrap_or(0.0),
            text: said.text,
        }
    }
}

/// The theme of the interface: the colours and the looks by their names.
#[derive(Clone, Debug, Default)]
pub struct Theme {
    colors: BTreeMap<String, u32>,
    looks: BTreeMap<String, ThemeLook>,
}

/// `#rrggbb`, `#rrggbbaa` as ARGB.
fn hex(text: &str) -> Option<u32> {
    let digits = text.strip_prefix('#')?;
    let value = u32::from_str_radix(digits, 16).ok()?;
    match digits.len() {
        6 => Some(0xFF00_0000 | value),
        8 => Some(value.rotate_right(8)),
        _ => None,
    }
}

impl Theme {
    /// The theme of these files' texts, the first one first.
    #[must_use]
    pub fn read(files: &[String]) -> Self {
        let mut theme = Self::default();
        for text in files {
            theme.add(&Document::parse(text));
        }
        theme
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.looks.is_empty()
    }

    #[must_use]
    pub fn look(&self, name: &str) -> Option<&ThemeLook> {
        self.looks.get(name)
    }

    /// The names of the looks, sorted.
    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.looks.keys().map(String::as_str)
    }

    /// A colour as a node writes it: `#rrggbb[aa]`, `$name`, `$name#aa`.
    fn color(&self, text: &str) -> Option<u32> {
        let Some(name) = text.strip_prefix('$') else { return hex(text) };
        let (name, alpha) = name.split_once('#').unwrap_or((name, ""));
        let color = *self.colors.get(name)?;
        match u32::from_str_radix(alpha, 16) {
            Ok(a) if alpha.len() == 2 => Some((color & 0x00FF_FFFF) | (a << 24)),
            _ => Some(color),
        }
    }

    fn said(&self, doc: &Document, node: NodeId) -> Said {
        let color = |name: &str| doc.attr(Some(node), name).and_then(|v| self.color(v));
        let length = |name: &str| doc.attr(Some(node), name).and_then(|v| v.trim().parse::<f32>().ok());
        Said {
            covers: doc.attr(Some(node), "kind").map(|k| COVERS.iter().any(|c| k.eq_ignore_ascii_case(c))),
            fill: color("fill"),
            line: color("line"),
            border: length("border"),
            radius: length("radius"),
            text: color("text"),
        }
    }

    fn add(&mut self, doc: &Document) {
        let Some(root) = doc.root() else { return };
        let nodes = |tag: &str| -> Vec<NodeId> {
            let is = |&n: &NodeId| doc.kind(n) == Some(Kind::Element) && doc.value(n) == tag;
            doc.children(root).filter(is).collect()
        };
        for node in nodes("color") {
            let name = doc.attr_or(Some(node), "name", "");
            if !name.is_empty() {
                let value = doc.attr(Some(node), "value").and_then(|v| self.color(v));
                self.colors.insert(name.to_owned(), value.unwrap_or(0xFFFF_FFFF));
            }
        }
        for node in nodes("style") {
            let name = doc.attr_or(Some(node), "name", "");
            if name.is_empty() {
                continue;
            }
            let base = doc.attr(Some(node), "base").and_then(|b| self.looks.get(b));
            let mut look = base.cloned().unwrap_or_default();
            // the node's own words are the normal look's, a state's node adds its own over them
            for (said, (tag, state)) in look.said.iter_mut().zip(STATES) {
                let own = state == LookState::Normal;
                if let Some(at) = if own { Some(node) } else { doc.first_child(node, Some(tag)) } {
                    *said = self.said(doc, at).over(*said);
                }
            }
            self.looks.insert(name.to_owned(), look);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const THEME: &str = "<w><color name=\"plate\" value=\"#1C1B19FF\"/><color name=\"text\" value=\"#DEDAD1\"/>\
        <style name=\"button\" kind=\"slab\" fill=\"$plate\" line=\"#00000080\" border=\"0.7\" text=\"$text\">\
        <highlight fill=\"$plate#80\"/><checked text=\"#FFFFFF\"/></style>\
        <style name=\"tab\" base=\"button\" fill=\"#FF0000\"/>\
        <style name=\"lines\" kind=\"scan\" fill=\"#000000FF\"/></w>";

    #[test]
    fn a_state_says_what_changes() {
        let theme = Theme::read(&[THEME.to_owned()]);
        assert_eq!(theme.names().collect::<Vec<_>>(), ["button", "lines", "tab"]);
        let button = theme.look("button").unwrap();
        let normal = button.face(LookState::Normal);
        assert_eq!((normal.fill, normal.line, normal.text), (0xFF1C_1B19, 0x8000_0000, Some(0xFFDE_DAD1)));
        assert_eq!(button.face(LookState::Highlight).fill, 0x801C_1B19);
        assert_eq!(button.face(LookState::Checked).text, Some(0xFFFF_FFFF));
        assert_eq!(button.face(LookState::Pushed), normal);
        // a style over another keeps what the states of its base say
        let tab = theme.look("tab").unwrap();
        assert_eq!(tab.face(LookState::Normal).fill, 0xFFFF_0000);
        assert_eq!(tab.face(LookState::Highlight).fill, 0x801C_1B19);
        // lines over a screen do not cover it
        assert_eq!(theme.look("lines").unwrap().face(LookState::Normal).fill, 0);
    }

    #[test]
    fn a_later_file_replaces_what_it_names() {
        let own = "<w><color name=\"plate\" value=\"#00FF00\"/><style name=\"button\" fill=\"$plate\"/></w>";
        let theme = Theme::read(&[THEME.to_owned(), own.to_owned()]);
        let face = theme.look("button").unwrap().face(LookState::Highlight);
        assert_eq!((face.fill, face.text), (0xFF00_FF00, None));
        assert!(theme.look("nothing").is_none());
    }
}
