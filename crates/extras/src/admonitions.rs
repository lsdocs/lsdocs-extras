//! Admonitions of a site's own: the settings `[admonitions.<name>]`, which
//! add kinds of admonitions, each with a directive, and change the title,
//! icon and color of kinds that exist.

use std::collections::BTreeMap;

use lsdocs_plugin_sdk::config::{self, Loaded};
use lsdocs_plugin_sdk::doctree::{
    Admonition, Collapsible, Directive, Document, Node, ObjectTarget, Value, plain_text,
};
use lsdocs_plugin_sdk::hooks::{Collection, DocumentOutput, Hook, Priority, Rewrite};
use lsdocs_plugin_sdk::protocol::{
    ArgumentSyntax, ConfigInfo, ContentSyntax, DirectiveSyntax, OptionSyntax, Stage,
};
use lsdocs_plugin_sdk::{Context, Kind, PluginResult, RewriteDocument, Setup, Shape};
use serde::{Deserialize, Serialize};

use crate::icons::{self, ICONS, Icon};

mod color;

/// The kinds that lsdocs' parsers and sphinx-addons have directives for.
const EXISTING: [&str; 16] = [
    "admonition",
    "attention",
    "caution",
    "danger",
    "deprecated",
    "error",
    "hint",
    "important",
    "note",
    "seealso",
    "tip",
    "todo",
    "versionadded",
    "versionchanged",
    "versionremoved",
    "warning",
];

/// The plugin's settings.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct Settings {
    /// Kinds of admonitions, by name.
    admonitions: BTreeMap<String, Look>,
}

/// A kind of admonition in the settings.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(
    default,
    deny_unknown_fields,
    expecting = "a table with an admonition's settings"
)]
struct Look {
    /// The title of an admonition that is given none.
    title: Option<String>,
    /// An icon's name or file.
    icon: Option<String>,
    /// A CSS color.
    color: Option<String>,
    /// Whether the kind exists already.
    #[serde(rename = "override")]
    is_override: bool,
}

/// A kind of admonition that a page has and the settings name: an entry of
/// [`KINDS`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Shape)]
pub struct AdmonitionKind {
    /// The kind, as in the page's `admonition` nodes.
    pub kind: String,
    /// The title of an admonition that is given none, if the settings have
    /// one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    /// The CSS variable of its icon (see [`ICONS`]), if they have one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub variable: Option<String>,
    /// Its color, if they have one: a CSS hex color, `rgb()`, `rgba()` or
    /// a name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
}

/// The collection `admonition-kinds`: the kinds of each page that the
/// settings say something about.
pub const KINDS: Collection<AdmonitionKind> = Collection::new("admonition-kinds");

/// Reads and checks the settings. The icons' files are settings too: a
/// change to one is a change of the site's look.
pub(crate) fn load(config: &ConfigInfo) -> Result<Loaded, String> {
    let mut loaded = config::settings_toml_as::<Settings>(config)?;
    let file = settings_file(config);
    let settings: Settings = config::parse(&loaded.settings, &file)?;
    settings.check().map_err(|e| format!("{file}: {e}"))?;
    // `.config` is in the project's directory.
    let root = std::path::Path::new(&config.dir)
        .parent()
        .and_then(|p| p.to_str());
    for look in settings.admonitions.values() {
        if let Some(path) = look.icon.as_deref().and_then(|i| icons::file(i, root)) {
            let path = std::path::Path::new(root.unwrap_or_default()).join(path);
            loaded.files.push(path.to_string_lossy().replace('\\', "/"));
        }
    }
    Ok(loaded)
}

/// The settings file, for messages.
fn settings_file(config: &ConfigInfo) -> String {
    format!(".config/{}", config::recommended(config, "settings.toml"))
}

impl Settings {
    /// The settings of a session; the loader has checked them.
    pub(crate) fn of(setup: &Setup) -> Self {
        config::parse(&setup.settings, "").unwrap_or_default()
    }

    /// The settings of the session a hook runs in.
    pub(crate) fn of_context(ctx: &Context) -> Self {
        config::parse(ctx.settings(), "").unwrap_or_default()
    }

    /// What is wrong with the settings beyond their types.
    fn check(&self) -> Result<(), String> {
        for (name, look) in &self.admonitions {
            if !name
                .bytes()
                .all(|b| matches!(b, b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_'))
                || !name.bytes().any(|b| b.is_ascii_alphanumeric())
            {
                return Err(format!(
                    "`{name}` cannot name an admonition: use lower-case letters, digits, \
                     `-` and `_`"
                ));
            }
            if !look.is_override {
                if EXISTING.contains(&name.as_str()) {
                    return Err(format!(
                        "admonition `{name}` exists already; set `override = true` to change it"
                    ));
                }
                if crate::DIRECTIVES.contains(&name.as_str()) {
                    return Err(format!(
                        "`{name}` is a directive already; give the admonition another name"
                    ));
                }
            }
            if let Some(color) = &look.color
                && !color::is_valid(color)
            {
                return Err(format!(
                    "`admonitions.{name}.color`: `{color}` is not a color; use `#2b9b46`, \
                     `rgb(43, 155, 70)` or one of CSS's color names"
                ));
            }
        }
        Ok(())
    }

    /// Whether they change or add anything.
    pub(crate) fn is_empty(&self) -> bool {
        self.admonitions.is_empty()
    }

    /// The names of the directives they add.
    pub(crate) fn directives(&self) -> impl Iterator<Item = &str> {
        self.admonitions
            .iter()
            .filter(|(_, look)| !look.is_override)
            .map(|(name, _)| name.as_str())
    }

    /// Whether they add a directive `name`.
    pub(crate) fn adds(&self, name: &str) -> bool {
        self.admonitions.get(name).is_some_and(|l| !l.is_override)
    }

    /// The declarations of the directives they add.
    pub(crate) fn syntax(&self) -> impl Iterator<Item = DirectiveSyntax> {
        self.directives().map(|name| DirectiveSyntax {
            name: name.to_owned(),
            description: Some(
                "An admonition of this site.\n\n\
                 Argument: its title (the kind's if none). Content: what it says."
                    .into(),
            ),
            optional_arguments: 1,
            final_argument_whitespace: true,
            argument: ArgumentSyntax::Inline,
            options: crate::options([
                ("class", OptionSyntax::Value, "Accepted; ignored."),
                (
                    "name",
                    OptionSyntax::Required,
                    "A target name, for references to the admonition.",
                ),
                (
                    "collapsible",
                    OptionSyntax::Value,
                    "Lets the reader fold the admonition: `open` starts open, \
                     `closed` (or any other value, or none) closed.",
                ),
            ]),
            content: ContentSyntax::Blocks,
            ..DirectiveSyntax::default()
        })
    }

    /// The name and settings of `kind`. A class makes a kind too
    /// (`:class: reading_list`), which the parsers write as docutils writes
    /// classes: `reading-list`.
    fn look(&self, kind: &str) -> Option<(&str, &Look)> {
        self.admonitions
            .get_key_value(kind)
            .or_else(|| {
                self.admonitions
                    .iter()
                    .find(|(name, _)| name.replace('_', "-") == kind)
            })
            .map(|(name, look)| (name.as_str(), look))
    }

    /// Why icons of the settings cannot be had, each with its key.
    pub(crate) fn icon_problems(&self, ctx: &Context) -> Vec<String> {
        let file = settings_file(ctx.config());
        self.admonitions
            .iter()
            .filter_map(|(name, look)| {
                let problem =
                    icons::resolve(look.icon.as_deref()?, ctx.project().root.as_deref()).err()?;
                Some(format!("{file}: `admonitions.{name}.icon`: {problem}"))
            })
            .collect()
    }
}

impl Look {
    /// The title of an admonition of this kind, `name`, that is given
    /// none. A kind that exists already has one.
    fn title(&self, name: &str) -> Option<String> {
        let title = self.title.as_deref().map(str::trim);
        match title.filter(|t| !t.is_empty()) {
            Some(title) => Some(title.to_owned()),
            None if self.is_override => None,
            None => {
                let words = name.replace(['-', '_'], " ");
                let words = words.trim();
                let mut chars = words.chars();
                let first = chars.next()?;
                Some(first.to_uppercase().chain(chars).collect())
            }
        }
    }
}

/// The admonition that the directive `d` of the settings makes, after the
/// label its option `name` gives it. `argument` is its parsed argument and
/// `children` its content, both expanded.
pub(crate) fn admonition(
    d: &Directive,
    argument: Option<Vec<Node>>,
    children: Vec<Node>,
) -> Vec<Node> {
    let option = |name: &str| d.options.get(name);
    let title = match argument {
        Some(nodes) => Some(title_text(&nodes)),
        None => d.argument.clone(),
    }
    .map(|title| title.trim().to_owned());
    let label = option("name")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|name| !name.is_empty())
        .map(|name| {
            Node::ObjectTarget(ObjectTarget {
                span: d.span,
                id: label_id(name),
                domain: "std".into(),
                kind: "label".into(),
                name: name.to_owned(),
                display: None,
            })
        });
    let node = Node::Admonition(Admonition {
        span: d.span,
        kind: d.name.clone(),
        title: title.filter(|t| !t.is_empty()),
        collapsible: option("collapsible").map(|v| Collapsible::from_option(v.as_str())),
        children,
    });
    label.into_iter().chain([node]).collect()
}

/// The id of the label `name`: as docutils makes ids, which have only
/// ASCII letters, or the name's words if that leaves nothing.
fn label_id(name: &str) -> String {
    let id = lsdocs_rst::make_id(name);
    if id.is_empty() {
        name.split_whitespace().collect::<Vec<_>>().join("-")
    } else {
        id
    }
}

/// The text of a title, math as written.
fn title_text(nodes: &[Node]) -> String {
    nodes
        .iter()
        .map(|node| match node {
            Node::Math(math) => math.value.clone(),
            node if node.children().is_empty() => plain_text(std::slice::from_ref(node)),
            node => title_text(node.children()),
        })
        .collect()
}

/// The hook `admonitions`' declaration; none without settings. After the
/// hooks that write admonitions, before `stylesheet`.
pub(crate) fn hook(setup: &Setup) -> Option<Hook<Rewrite>> {
    (!Settings::of(setup).is_empty()).then(|| {
        Hook::document("admonitions", Stage::Layout)
            .priority(Priority::LATE)
            .reads_nodes([Kind::Admonition])
            .writes_nodes([Kind::Admonition])
            .writes(&ICONS)
            .writes(&KINDS)
    })
}

/// The hook `admonitions`: gives the admonitions of the settings' kinds
/// their titles, whatever wrote them, and notes the kinds and their icons.
#[derive(Debug, Clone, Copy, Default)]
pub struct Admonitions;

impl RewriteDocument for Admonitions {
    async fn run(
        &self,
        document: &mut Document,
        out: &mut DocumentOutput<Rewrite>,
        ctx: &Context,
    ) -> PluginResult<()> {
        let settings = Settings::of_context(ctx);
        let mut kinds: BTreeMap<String, AdmonitionKind> = BTreeMap::new();
        let mut icons: BTreeMap<String, Icon> = BTreeMap::new();
        let mut stack: Vec<&mut Node> = document.children.iter_mut().collect();
        while let Some(node) = stack.pop() {
            if let Node::Admonition(a) = node
                && let Some((name, look)) = settings.look(&a.kind)
            {
                let kind = kinds.entry(a.kind.clone()).or_insert_with(|| {
                    // `stylesheet` warns about one that is not there.
                    let icon = look
                        .icon
                        .as_deref()
                        .and_then(|i| icons::resolve(i, ctx.project().root.as_deref()).ok());
                    let variable = icon.as_ref().map(|i| i.variable.clone());
                    icons.extend(icon.map(|i| (i.variable.clone(), i)));
                    AdmonitionKind {
                        kind: a.kind.clone(),
                        title: look.title(name),
                        variable,
                        color: look.color.as_deref().map(|c| c.trim().to_owned()),
                    }
                });
                if a.title.is_none() {
                    a.title.clone_from(&kind.title);
                }
            }
            if let Some(children) = node.children_mut() {
                stack.extend(children.iter_mut());
            }
        }
        for kind in kinds.into_values() {
            out.add(&KINDS, kind)?;
        }
        for icon in icons.into_values() {
            out.add(&ICONS, icon)?;
        }
        Ok(())
    }
}

/// The rules that give `kinds` their colors and icons; empty for none.
/// They are in no cascade layer, so they win over a theme's.
pub(crate) fn rules<'a>(kinds: impl IntoIterator<Item = &'a AdmonitionKind>) -> String {
    let kinds: BTreeMap<&str, &AdmonitionKind> =
        kinds.into_iter().map(|k| (k.kind.as_str(), k)).collect();
    let mut css = String::new();
    for (kind, look) in kinds {
        let color = look
            .color
            .iter()
            .map(|color| format!("  --lsd-kind: {color};\n"));
        let icon = look
            .variable
            .iter()
            .map(|variable| format!("  --lsd-kind-icon: var({variable});\n"));
        let declarations: String = color.chain(icon).collect();
        if !declarations.is_empty() {
            css.push_str(&format!(
                ".lsd-admonition[data-kind=\"{kind}\"] {{\n{declarations}}}\n"
            ));
        }
    }
    css
}
