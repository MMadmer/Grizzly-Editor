//! The texts of an item or a character in a form: `N` of them, each in every language the module
//! writes in. `rus` and `eng` are always shown; a language of the project (a folder of its texts) and
//! one a text carries already stand after them.

use gz_characters::{text_collapse, text_languages, text_raw, text_set};
use gz_editor::Editor;
use gz_game::Languages;
use gz_game::language::with_others;
use gz_luadata::Value;

/// A form's texts in one language, in the form's order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct LangTexts<const N: usize> {
    pub lang: String,
    pub texts: [String; N],
}

impl<const N: usize> LangTexts<N> {
    pub(crate) fn new(lang: impl Into<String>) -> Self {
        Self { lang: lang.into(), texts: std::array::from_fn(|_| String::new()) }
    }
}

/// The languages the form of these texts shows.
pub(crate) fn languages(editor: &Editor, texts: &[&Value]) -> Vec<String> {
    let mut all = Languages::of_texts(editor);
    for text in texts {
        text_languages(text, &mut all);
    }
    with_others(all)
}

/// The fields take what is stored.
pub(crate) fn pulled<const N: usize>(languages: Vec<String>, texts: [&Value; N]) -> Vec<LangTexts<N>> {
    let of = |lang: String| LangTexts { texts: texts.map(|t| text_raw(t, &lang)), lang };
    languages.into_iter().map(of).collect()
}

/// The fields go back into the texts, every language kept, a `rus` alone a plain string again.
pub(crate) fn pushed<const N: usize>(fields: &[LangTexts<N>], into: [&mut Value; N]) {
    for (i, text) in into.into_iter().enumerate() {
        for of in fields {
            text_set(text, &of.lang, &of.texts[i]);
        }
        text_collapse(text);
    }
}

/// A text in a language of the fields; empty for one they lack.
pub(crate) fn said<'a, const N: usize>(fields: &'a [LangTexts<N>], lang: &str, text: usize) -> &'a str {
    fields.iter().find(|of| of.lang == lang).and_then(|of| of.texts.get(text)).map_or("", String::as_str)
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn a_text_goes_into_the_form_and_back_in_every_language() {
        let mut name = Value::from("Сова");
        let mut bio = Value::Nil;
        text_set(&mut bio, "pol", "Sowa");
        let langs = with_others(["pol".to_owned()]);
        let mut fields = pulled(langs, [&name, &bio]);
        assert_eq!(fields.iter().map(|f| f.lang.as_str()).collect::<Vec<_>>(), ["rus", "eng", "pol"]);
        assert_eq!((said(&fields, "rus", 0), said(&fields, "pol", 1)), ("Сова", "Sowa"));
        assert_eq!((said(&fields, "pol", 0), said(&fields, "ger", 0)), ("", ""));
        // what was not typed is not written
        let (was_name, was_bio) = (name.clone(), bio.clone());
        pushed(&fields, [&mut name, &mut bio]);
        assert_eq!((&name, &bio), (&was_name, &was_bio));
        fields[2].texts[0] = "Sowa".into();
        pushed(&fields, [&mut name, &mut bio]);
        assert_eq!((text_raw(&name, "rus"), text_raw(&name, "pol")), ("Сова".into(), "Sowa".into()));
        fields[2].texts[0].clear();
        pushed(&fields, [&mut name, &mut bio]);
        assert_eq!(name, was_name);
    }
}
