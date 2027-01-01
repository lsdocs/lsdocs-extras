//! Icons: the role `ii`, the collection of the icons a site uses, and the
//! stylesheet made from it.
//!
//! An icon is named the same way everywhere: `<pack>/<slug>` (see
//! `lsdocs-icons`), or the path of an SVG file, which ends in `.svg` and
//! is relative to the project's directory. In the output each icon is one
//! CSS variable, so that a page holds only the variable's name.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;

use lsdocs_plugin_sdk::doctree::{Custom, Node, Role, Span};
use lsdocs_plugin_sdk::hooks::{Collection, FILES, Hook, Priority, Project, ProjectOutput};
use lsdocs_plugin_sdk::protocol::{
    Diagnostic, FileEntry, NodeDefinition, RoleSyntax, Severity, Stage,
};
use lsdocs_plugin_sdk::shape::OutputPath;
use lsdocs_plugin_sdk::{Context, PluginResult, RunProject, Shape};
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::admonitions::{KINDS, Settings, rules};

/// The role's name.
pub(crate) const ROLE: &str = "ii";

/// The `custom` node kind the role becomes.
pub(crate) const NODE: &str = "icon";

/// An icon that a page uses: an entry of [`ICONS`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Shape)]
pub struct Icon {
    /// Its name as written: `material/library`, or a file's path.
    pub name: String,
    /// The CSS variable that holds it, `--lsd-ii-...`.
    pub variable: String,
    /// The SVG.
    pub svg: String,
    /// Its width over its height.
    pub ratio: f64,
    /// The name of its pack; none for a file.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pack: Option<String>,
    /// The icon's own license, if its pack names one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub license: Option<String>,
}

/// The collection `icons`: each page's icons, those of its admonitions
/// included.
pub const ICONS: Collection<Icon> = Collection::new("icons");

/// A file every HTML page links: an entry of the HTML renderer's
/// collection `html-assets`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Shape)]
struct HtmlAsset {
    /// The file's path in the output.
    path: OutputPath,
    /// What it is.
    kind: AssetKind,
}

/// The kind of an [`HtmlAsset`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Shape)]
#[serde(rename_all = "lowercase")]
enum AssetKind {
    /// A stylesheet.
    Css,
}

const HTML_ASSETS: Collection<HtmlAsset> = Collection::new("html-assets");

/// The role's declaration.
pub(crate) fn role() -> RoleSyntax {
    RoleSyntax {
        name: ROLE.into(),
        description: Some(
            "An icon in a line of text.\n\n\
             Text: the icon's name, `material/library`, `octicons/git-branch-16`, \
             `fontawesome/solid/star` or `simple/github`, or the path of an SVG \
             file from the project's directory. With a title for those who \
             cannot see it, `written in Rust <fontawesome/brands/rust>`."
                .into(),
        ),
    }
}

/// The definition of the node the role becomes.
pub(crate) fn node() -> NodeDefinition {
    NodeDefinition {
        name: format!("custom:{NODE}"),
        ..NodeDefinition::default()
    }
}

/// The title and the icon's name in the role's text: `title <name>`, or
/// the name alone.
fn split_title(text: &str) -> (Option<&str>, &str) {
    let text = text.trim();
    text.strip_suffix('>')
        .and_then(|rest| rest.rsplit_once('<'))
        .filter(|(title, _)| title.ends_with(char::is_whitespace) && !title.trim().is_empty())
        .map_or((None, text), |(title, name)| {
            (Some(title.trim()), name.trim())
        })
}

/// The icon that the role `r` names, and the node it becomes.
pub(crate) fn expand(r: &Role, root: Option<&str>) -> Result<(Icon, Node), String> {
    let (title, name) = split_title(&r.text);
    let icon = resolve(name, root)?;
    let mut attrs = BTreeMap::from([
        ("name".to_owned(), json!(icon.name)),
        ("variable".to_owned(), json!(icon.variable)),
        ("ratio".to_owned(), json!(icon.ratio)),
    ]);
    if let Some(title) = title {
        attrs.insert("title".into(), json!(title));
    }
    let node = Node::Custom(Custom {
        span: r.span,
        kind: NODE.into(),
        attrs,
        children: Vec::new(),
    });
    Ok((icon, node))
}

/// The file the role `r` names, if it names one: as [`file`] has it.
pub(crate) fn role_file(r: &Role, root: Option<&str>) -> Option<String> {
    file(split_title(&r.text).1, root)
}

/// The path of the file that the icon `name` is, if it is one: relative to
/// the project's directory `root` unless it was given as an absolute path
/// to somewhere else, without `.` and `..` where they can be resolved.
pub(crate) fn file(name: &str, root: Option<&str>) -> Option<String> {
    let extension = name.len().checked_sub(4).and_then(|i| name.get(i..))?;
    if !extension.eq_ignore_ascii_case(".svg") {
        return None;
    }
    let path = clean(name);
    Some(
        root.and_then(|root| path.strip_prefix(&clean(root))?.strip_prefix('/'))
            .map_or(path.clone(), str::to_owned),
    )
}

/// `path` with `/` separators, without `.` parts and `..` parts that have
/// a directory before them.
fn clean(path: &str) -> String {
    let path = path.replace('\\', "/");
    let mut parts: Vec<&str> = Vec::new();
    for (i, part) in path.split('/').enumerate() {
        match part {
            "." => {}
            // The first is the root of an absolute path.
            "" if i > 0 => {}
            ".." if parts.last().is_some_and(|p| !matches!(*p, "" | "..")) => {
                parts.pop();
            }
            part => parts.push(part),
        }
    }
    parts.join("/")
}

/// The icon `name`, files being relative to the project's directory
/// `root`; or why there is none.
pub(crate) fn resolve(name: &str, root: Option<&str>) -> Result<Icon, String> {
    if let Some(path) = file(name, root) {
        return from_file(name, &path, root);
    }
    if let Some(found) = lsdocs_icons::find(name) {
        return Ok(Icon {
            name: name.to_owned(),
            variable: format!("--lsd-ii-{}", identifier(name)),
            svg: found.svg.to_owned(),
            ratio: rounded(found.ratio),
            pack: Some(found.pack.name.to_owned()),
            license: found.license.map(str::to_owned),
        });
    }
    let (pack, slug) = name.split_once('/').unwrap_or((name, ""));
    Err(match lsdocs_icons::PACKS.iter().find(|p| p.name == pack) {
        Some(pack) if slug.is_empty() => {
            format!("`{name}` names no icon of {}", pack.title)
        }
        Some(pack) => format!("{} has no icon `{slug}` (see {})", pack.title, pack.url),
        None => {
            let packs: Vec<String> = lsdocs_icons::PACKS
                .iter()
                .map(|p| format!("`{}/`", p.name))
                .collect();
            format!(
                "no icon `{name}`: a name starts with {}, and the path of a file ends in `.svg`",
                packs.join(", ")
            )
        }
    })
}

/// The icon in the file `path` (see [`file`]), written as `name`.
fn from_file(name: &str, path: &str, root: Option<&str>) -> Result<Icon, String> {
    let full = std::path::Path::new(root.unwrap_or_default()).join(path);
    if root.is_none() && !full.is_absolute() {
        return Err(format!(
            "cannot read the icon `{name}`: no project directory"
        ));
    }
    let bytes = std::fs::read(&full).map_err(|e| format!("cannot read the icon `{name}`: {e}"))?;
    let svg = String::from_utf8(bytes).ok();
    let svg = svg.as_deref().map(|s| s.trim_start_matches('\u{feff}'));
    let Some((svg, ratio)) = svg.and_then(|s| Some((s.trim(), lsdocs_icons::ratio(s.trim())?)))
    else {
        return Err(format!(
            "the icon `{name}` is not an SVG file: XML in UTF-8 that starts with \
             `<svg xmlns=\"http://www.w3.org/2000/svg\">`"
        ));
    };
    let stem = path.rsplit('/').next().unwrap_or(path);
    let stem = &stem[..stem.len() - ".svg".len()];
    Ok(Icon {
        name: name.to_owned(),
        variable: format!(
            "--lsd-ii-file-{}-{}",
            identifier(stem),
            hash(path.as_bytes())
        ),
        svg: svg.to_owned(),
        ratio: rounded(ratio),
        pack: None,
        license: None,
    })
}

/// `name` with `-` for what is not an ASCII letter, a digit or `-`.
fn identifier(name: &str) -> String {
    name.chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect()
}

/// `ratio` with as many digits as a page needs.
fn rounded(ratio: f64) -> f64 {
    let rounded = (ratio * 10_000.0).round() / 10_000.0;
    if rounded > 0.0 { rounded } else { ratio }
}

/// Eight hex digits that say whether two texts are the same (FNV-1a, its
/// halves combined).
fn hash(bytes: &[u8]) -> String {
    let hash = bytes.iter().fold(0xcbf2_9ce4_8422_2325_u64, |hash, byte| {
        (hash ^ u64::from(*byte)).wrapping_mul(0x0100_0000_01b3)
    });
    format!("{:08x}", (hash >> 32) ^ (hash & 0xffff_ffff))
}

/// The hook `stylesheet`'s declaration: after the hooks that note icons.
pub(crate) fn stylesheet_hook() -> Hook<Project> {
    Hook::project("stylesheet", Stage::Layout)
        .priority(Priority::LAST)
        .reads(&ICONS)
        .reads(&KINDS)
        .writes(&FILES)
        .writes(&HTML_ASSETS)
}

/// The hook `stylesheet`: writes the site's icons, and the look of its
/// admonitions, to one file, which every page links. It warns about icons
/// of the settings that are not there.
#[derive(Debug, Clone, Copy, Default)]
pub struct Stylesheet;

impl RunProject for Stylesheet {
    async fn run(&self, out: &mut ProjectOutput, ctx: &Context) -> PluginResult<()> {
        for message in Settings::of_context(ctx).icon_problems(ctx) {
            out.diagnostic(warning(message, None));
        }
        let kinds = ctx.entries(&KINDS)?;
        let icons = ctx.entries(&ICONS)?;
        let icons: BTreeMap<&str, &Icon> = icons
            .iter()
            .map(|e| (e.value.variable.as_str(), &e.value))
            .collect();
        let Some(css) = stylesheet(&icons, &rules(kinds.iter().map(|k| &k.value))) else {
            return Ok(());
        };
        // A page that is not in a browser's cache then never gets a
        // stylesheet that is, without its icons.
        let path = format!("_assets/icons.{}.css", hash(css.as_bytes()));
        let content = ctx.stash().write(&path, css.as_bytes())?;
        out.add(&FILES, FileEntry::new(path.clone(), content.0))?;
        out.add(
            &HTML_ASSETS,
            HtmlAsset {
                path: path.into(),
                kind: AssetKind::Css,
            },
        )
    }
}

/// The stylesheet of `icons` by variable, followed by `rules`; none for
/// neither.
fn stylesheet(icons: &BTreeMap<&str, &Icon>, rules: &str) -> Option<String> {
    let mut css = credits(icons);
    if !icons.is_empty() {
        css.push_str(":root {\n");
        for (variable, icon) in icons {
            let _ = writeln!(css, "  {variable}: url(\"{}\");", data_url(&icon.svg));
        }
        css.push_str("}\n");
    }
    css.push_str(rules);
    (!css.is_empty()).then_some(css)
}

/// A warning about an icon that is not there.
pub(crate) fn warning(message: String, span: Option<Span>) -> Diagnostic {
    Diagnostic {
        severity: Severity::Warning,
        message,
        span,
        code: Some("unknown-icon".into()),
        ..Diagnostic::default()
    }
}

/// A comment with the packs that `icons` are from, and the icons with a
/// license of their own; empty if there is neither.
fn credits(icons: &BTreeMap<&str, &Icon>) -> String {
    let used: BTreeSet<&str> = icons.values().filter_map(|i| i.pack.as_deref()).collect();
    let packs = lsdocs_icons::PACKS
        .iter()
        .filter(|p| used.contains(p.name))
        .map(|p| format!("{}: {}, {}", p.title, p.license, p.url));
    let own = icons
        .values()
        .filter_map(|i| Some(format!("{}: {}", i.name, i.license.as_deref()?)));
    let lines: Vec<String> = packs
        .chain(own)
        .map(|line| format!(" * {}\n", line.replace("*/", "* /")))
        .collect();
    if lines.is_empty() {
        return String::new();
    }
    format!("/*\n * Icons\n{} */\n", lines.concat())
}

/// `svg` as a URL that can stand between double quotes in CSS.
fn data_url(svg: &str) -> String {
    let mut url = String::from("data:image/svg+xml,");
    for byte in svg.bytes() {
        match byte {
            b'"'
            | b'#'
            | b'%'
            | b'<'
            | b'>'
            | b'\\'
            | b'^'
            | b'`'
            | b'{'
            | b'|'
            | b'}'
            | 0..0x20
            | 0x7f.. => {
                let _ = write!(url, "%{byte:02X}");
            }
            byte => url.push(char::from(byte)),
        }
    }
    url
}
