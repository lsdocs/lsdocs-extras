#![doc = include_str!("../README.md")]

#[cfg(test)]
mod tests;

/// An icon pack.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Pack {
    /// What the names of its icons start with, before the first slash.
    pub name: &'static str,
    /// What the pack calls itself.
    pub title: &'static str,
    /// The license of its icons, as an SPDX expression.
    pub license: &'static str,
    /// Where its icons can be looked up.
    pub url: &'static str,
}

const MATERIAL: Pack = Pack {
    name: "material",
    title: "Material Design Icons",
    license: "Apache-2.0",
    url: "https://pictogrammers.com/library/mdi/",
};
const OCTICONS: Pack = Pack {
    name: "octicons",
    title: "Octicons",
    license: "MIT",
    url: "https://primer.style/octicons/",
};
const FONTAWESOME: Pack = Pack {
    name: "fontawesome",
    title: "Font Awesome Free",
    license: "CC-BY-4.0",
    url: "https://fontawesome.com/search?ic=free",
};
const SIMPLE: Pack = Pack {
    name: "simple",
    title: "Simple Icons",
    license: "CC0-1.0",
    url: "https://simpleicons.org/",
};

/// The packs, whether their features are on or not.
pub const PACKS: [Pack; 4] = [MATERIAL, OCTICONS, FONTAWESOME, SIMPLE];

/// An icon of a pack.
#[derive(Debug, Clone, PartialEq)]
pub struct Found {
    /// The SVG.
    pub svg: &'static str,
    /// Its width over its height.
    pub ratio: f64,
    /// What it is, for people: the brand or label where the pack has one,
    /// else its name's words.
    pub title: String,
    /// The pack it is from.
    pub pack: Pack,
    /// The icon's own license, if it has one: an SPDX expression or the
    /// address of its terms.
    pub license: Option<&'static str>,
}

/// The icon `name` (`material/library`), if there is one in a pack whose
/// feature is on.
pub fn find(name: &str) -> Option<Found> {
    let (pack, slug) = name.split_once('/')?;
    let pack = PACKS.into_iter().find(|p| p.name == pack)?;
    let (svg, title, license) = icon(&pack, slug)?;
    Some(Found {
        svg,
        ratio: ratio(svg).unwrap_or(1.0),
        title,
        pack,
        license,
    })
}

/// Whether `name` starts with a pack's name and a slash, its feature on
/// or not.
pub fn is_pack_name(name: &str) -> bool {
    name.split_once('/')
        .is_some_and(|(pack, _)| PACKS.iter().any(|p| p.name == pack))
}

/// The SVG, title and own license of the icon `slug` of `pack`.
#[cfg_attr(
    not(any(
        feature = "material",
        feature = "octicons",
        feature = "fontawesome",
        feature = "simple"
    )),
    allow(unused_variables)
)]
fn icon(pack: &Pack, slug: &str) -> Option<(&'static str, String, Option<&'static str>)> {
    match pack.name {
        #[cfg(feature = "material")]
        "material" => {
            let icon = material_design_icons_pack::get_icon(slug)?;
            Some((icon.svg, words(slug), None))
        }
        #[cfg(feature = "octicons")]
        "octicons" => {
            let icon = octicons_pack::get_icon(slug)?;
            // The last part is the size it is drawn for.
            let name = slug
                .rsplit_once('-')
                .filter(|(_, size)| size.bytes().all(|b| b.is_ascii_digit()))
                .map_or(slug, |(name, _)| name);
            Some((icon.svg, words(name), None))
        }
        #[cfg(feature = "fontawesome")]
        "fontawesome" => {
            let icon = fontawesome_free_pack::get_icon(slug)?;
            Some((icon.svg, icon.label.to_owned(), None))
        }
        #[cfg(feature = "simple")]
        "simple" => {
            let icon = simple_icons_pack::get_icon(slug)?;
            Some((icon.svg, icon.title.to_owned(), icon.license))
        }
        _ => None,
    }
}

/// The words of a slug: `account-box` is `Account box`.
#[cfg(any(feature = "material", feature = "octicons"))]
fn words(slug: &str) -> String {
    let words = slug.replace('-', " ");
    let mut chars = words.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect(),
        None => words,
    }
}

/// The width of `svg` over its height: from its `viewBox`, else its
/// `width` and `height`, else 1. `None` if it is not an SVG document (XML
/// whose root is an `svg` element in SVG's namespace), which a browser
/// would not draw.
pub fn ratio(svg: &str) -> Option<f64> {
    let options = roxmltree::ParsingOptions {
        allow_dtd: true,
        ..roxmltree::ParsingOptions::default()
    };
    let document = roxmltree::Document::parse_with_options(svg, options).ok()?;
    let root = document.root_element();
    if !root.has_tag_name(("http://www.w3.org/2000/svg", "svg")) {
        return None;
    }
    let view_box = || {
        let numbers: Vec<f64> = root
            .attribute("viewBox")?
            .split(|c: char| c == ',' || c.is_ascii_whitespace())
            .filter(|n| !n.is_empty())
            .map(str::parse)
            .collect::<Result<_, _>>()
            .ok()?;
        match numbers[..] {
            [_, _, width, height] => quotient(width, height),
            _ => None,
        }
    };
    let size = || {
        let (width, unit) = length(root.attribute("width")?)?;
        let (height, other) = length(root.attribute("height")?)?;
        (unit == other).then(|| quotient(width, height)).flatten()
    };
    Some(view_box().or_else(size).unwrap_or(1.0))
}

/// `width` over `height`, if both are more than nothing.
fn quotient(width: f64, height: f64) -> Option<f64> {
    let ratio = width / height;
    (width > 0.0 && height > 0.0 && ratio.is_finite() && ratio > 0.0).then_some(ratio)
}

/// A length's number and its unit (`px` for none); a percentage is of
/// something unknown, so none.
fn length(text: &str) -> Option<(f64, &str)> {
    let text = text.trim();
    let number = text.trim_end_matches(|c: char| c.is_ascii_alphabetic() || c == '%');
    let unit = match &text[number.len()..] {
        "%" => return None,
        "" => "px",
        unit => unit,
    };
    Some((number.parse().ok()?, unit))
}
