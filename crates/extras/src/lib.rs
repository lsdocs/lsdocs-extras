//! First-party plugin for content features lsdocs adds of its own: things
//! neither docutils nor Sphinx has, which lsdocs' themes support out of
//! the box.
//!
//! It defines its directives (see "Syntax extensions" in `spec/wire.md`),
//! so they work in every parser that supports them: in reStructuredText
//! (`.. tab-set::`) and in Markdown in MyST's syntax
//! (```` ```{tab-set} ````). The parsers turn them into `directive` nodes;
//! its hook `expand` (document, stage `draft`, priority 600),
//! turns those into the custom nodes renderers know (see "Custom nodes"
//! in the HTML markup reference). So it does with its role, `ii`; the
//! icons that pages name are in the collection `icons`, from which the
//! project hook `stylesheet` (stage `layout`) writes one stylesheet.
//!
//! Directives:
//!
//! | Directive | Result |
//! |---|---|
//! | `tab-set` | A `custom:tab-set` node whose children are `custom:tab-item` nodes. The names and options are sphinx-design's; `sync-group` and `class` are accepted and ignored. |
//! | `tab-item` | A `custom:tab-item` node; its argument is its label (the `label` attribute). `selected`, `sync`, `name`, `class-label` and `class-content` are accepted and ignored. |
//! | `button-link` | A `custom:button` node holding a `link` to its argument (a URL, or a path to a page, which the host resolves), with its content as the link's text (the URL if none). |
//! | `button-ref` | The same, to a page or a label: its argument is a document name (with or without its extension, relative to the page or, starting with `/`, to the source directory) or a label, as `ref-type` says (`any`, the default, tries a document first; `doc`; `ref`; `myst` is `any`). With no content, the link's text is the target's title. |
//!
//! Both take sphinx-design's options: `color`, `outline`, `expand` and
//! `align` become the `custom:button` node's attributes (`color` and
//! `align` as text, the others `true`); `tooltip` is the link's title;
//! `click-parent`, `shadow` and `class` are accepted and ignored.
//!
//! The role ``:ii:`material/library` `` is a `custom:icon` node with no
//! children, so that it adds nothing to the text of a heading. Its
//! attributes: `name`, `variable` (the CSS variable that holds the icon),
//! `ratio` (its width over its height) and, for `` `title <name>` ``,
//! `title`. An icon that does not exist is a warning, and its text stays.
//!
//! The plugin draws its nodes for every renderer, in HTML, LaTeX and Typst.
//!
//! Its settings, `[admonitions.<name>]` (see [`admonitions`]), add
//! directives that make admonitions, and change the title, icon and color
//! of kinds that exist: the hook `admonitions` (document, stage `layout`)
//! gives every admonition of such a kind its title and notes the kind in
//! the collection `admonition-kinds`, which `stylesheet` reads too. The
//! plugin's cache key covers the project's file list, which
//! `button-ref` reads.

use std::collections::BTreeMap;

use lsdocs_plugin_sdk::doctree::{
    Custom, Directive, Document, Link, LinkTarget, Node, Role, plain_text, text,
};
use lsdocs_plugin_sdk::hooks::{DocumentOutput, Hook, Rewrite, RewriteDocument};
use lsdocs_plugin_sdk::links::{UrlTarget, resolve_url};
use lsdocs_plugin_sdk::protocol::{
    ArgumentSyntax, ContentSyntax, Defines, Definition, Diagnostic, DirectiveSyntax,
    NodeDefinition, OptionSpec, OptionSyntax, Stage, Syntax,
};
use lsdocs_plugin_sdk::{Context, Kind, Plugin, PluginResult};
use serde_json::{Value, json};

use admonitions::Settings;
use icons::{ICONS, Icon};

pub mod admonitions;
mod draw;
pub mod icons;
#[cfg(test)]
mod tests;

/// The plugin, ready to serve or to run in-process.
pub fn plugin() -> Plugin {
    Plugin::new("extras", env!("CARGO_PKG_VERSION"))
        // Its directives (the parsers make `directive` nodes for them),
        // its role, and what `expand` inserts for the buttons and icons.
        .settings(admonitions::load)
        .defines(|setup| defines(&Settings::of(setup)))
        .hook_with(
            "expand",
            // Sent only documents holding one of the directives' nodes,
            // those in doc comments apidoc places included.
            // Replaces each tab directive's node with a `custom:tab-set` or
            // `custom:tab-item`, and each button directive's node with a
            // `custom:button` holding a link, unwrapping the
            // content's paragraphs into the link's text (the URL as a text
            // node if there is none). In `draft` at 600: after the hooks
            // that bring content in (500, such as apidoc's doc comments),
            // so it is expanded, and before the collectors (700; sphinx-addons' `collect` copies todos
            // for `todolist`), so every later hook, transform-links'
            // among them, sees what it made.
            |setup| Some(expand_hook(&Settings::of(setup))),
            Extras,
        )
        .hook_with("admonitions", admonitions::hook, admonitions::Admonitions)
        .hook(icons::stylesheet_hook(), icons::Stylesheet)
        .draw("tab-set", draw::MARKUPS, draw::TabSet)
        .draw("tab-item", draw::MARKUPS, draw::TabItem)
        .draw("button", draw::MARKUPS, draw::Button)
        .draw(icons::NODE, draw::MARKUPS, draw::Icon)
        // `button-ref` looks document names up in the project's files, which
        // the host's cache keys leave out.
        .cache_key(|setup| {
            Some(setup.params.project.files.join(
                "
",
            ))
        })
}

/// The `expand` hook's declaration: reads its directives, replaces them
/// (writes them) with `custom:tab-set`, `custom:tab-item` and
/// `custom:button` nodes, and its role with `custom:icon` nodes.
/// The directives that `settings` add become `admonition` nodes.
fn expand_hook(settings: &Settings) -> Hook<Rewrite> {
    let directives: Vec<&str> = DIRECTIVES
        .iter()
        .copied()
        .chain(settings.directives())
        .collect();
    let mut hook = Hook::document("expand", Stage::Draft).priority(600);
    for name in &directives {
        hook = hook.reads_directive(name);
    }
    let mut hook = hook.reads_role(icons::ROLE).writes_nodes([
        Kind::Paragraph,
        Kind::Link,
        Kind::Text,
        // What links to a heading show, without its icons' names.
        Kind::ObjectTarget,
    ]);
    if directives.len() > DIRECTIVES.len() {
        hook = hook.writes_nodes([Kind::Admonition]);
    }
    for name in &directives {
        hook = hook.writes_directive(name);
    }
    hook.writes_role(icons::ROLE)
        .writes_custom(&["tab-set", "tab-item", "button", icons::NODE])
        .writes(&ICONS)
}

/// The `expand` hook.
#[derive(Debug, Clone, Copy, Default)]
pub struct Extras;

/// The directives the plugin handles.
const DIRECTIVES: &[&str] = &["tab-set", "tab-item", "button-link", "button-ref"];

/// The page being expanded.
struct Page<'a> {
    source: &'a str,
    settings: &'a Settings,
    /// The project's files, for `button-ref`'s document names.
    files: &'a [String],
    /// The project's directory, for icons in files.
    root: Option<&'a str>,
    /// The icons found on it, by variable.
    icons: BTreeMap<String, Icon>,
    /// The texts of the roles that became icons, in order.
    icon_texts: Vec<String>,
    /// The files it depends on.
    dependencies: Vec<String>,
    diagnostics: Vec<Diagnostic>,
}

/// Directive options from `(name, kind, description)` triples.
fn options<const N: usize>(list: [(&str, OptionSyntax, &str); N]) -> BTreeMap<String, OptionSpec> {
    list.into_iter()
        .map(|(n, kind, d)| {
            let spec = OptionSpec {
                kind,
                description: Some(d.to_owned()),
            };
            (n.to_owned(), spec)
        })
        .collect()
}

/// The description of an option accepted for sphinx-design's sake and
/// ignored.
const IGNORED: &str = "Accepted for compatibility with sphinx-design; ignored.";

/// What the plugin defines: its directives, its role and the nodes that
/// these become.
fn defines(settings: &Settings) -> Defines {
    let syntax = syntax(settings);
    Defines {
        nodes: ["button", icons::NODE, "tab-item", "tab-set"]
            .map(|kind| NodeDefinition {
                name: format!("custom:{kind}"),
                ..NodeDefinition::default()
            })
            .into(),
        directives: syntax
            .directives
            .into_iter()
            .map(|syntax| Definition {
                syntax,
                is_override: false,
            })
            .collect(),
        roles: syntax
            .roles
            .into_iter()
            .map(|syntax| Definition {
                syntax,
                is_override: false,
            })
            .collect(),
    }
}

/// The directives, those of `settings` included, and the role the plugin
/// declares.
pub(crate) fn syntax(settings: &Settings) -> Syntax {
    use OptionSyntax::{Flag, Required, Value};
    let mut directives = vec![
        DirectiveSyntax {
            name: "tab-set".into(),
            description: Some(
                "A set of tabs, of which the reader sees one at a time.\n\n\
                 Content: `tab-item` directives, one per tab."
                    .into(),
            ),
            options: options([("sync-group", Required, IGNORED), ("class", Value, IGNORED)]),
            content: ContentSyntax::Blocks,
            ..DirectiveSyntax::default()
        },
        DirectiveSyntax {
            name: "tab-item".into(),
            description: Some(
                "One tab of a `tab-set`.\n\n\
                 Argument: the tab's label. Content: what the tab shows."
                    .into(),
            ),
            required_arguments: 1,
            final_argument_whitespace: true,
            argument: ArgumentSyntax::Text,
            options: options([
                ("selected", Flag, IGNORED),
                ("sync", Required, IGNORED),
                ("name", Required, IGNORED),
                ("class-label", Value, IGNORED),
                ("class-content", Value, IGNORED),
            ]),
            content: ContentSyntax::Blocks,
            ..DirectiveSyntax::default()
        },
        button(
            "button-link",
            "A button linking to a URL or a page.\n\n\
             Argument: the URL or the page's path. Content: the button's text \
             (the URL if none).",
            &[],
        ),
        button(
            "button-ref",
            "A button linking to a document or a label.\n\n\
             Argument: the document name or label. Content: the button's text \
             (the target's title if none).",
            &[(
                "ref-type",
                OptionSyntax::Required,
                "What the argument names: `any` (the default; a document, \
                 else a label), `doc`, `ref` (a label) or `myst` (as `any`).",
            )],
        ),
    ];
    directives.extend(settings.syntax());
    Syntax {
        directives,
        roles: vec![icons::role()],
    }
}

/// A button directive: one argument (its target), sphinx-design's
/// options, and its text as content.
fn button(name: &str, description: &str, extra: &[(&str, OptionSyntax, &str)]) -> DirectiveSyntax {
    use OptionSyntax::{Flag, Required, Value};
    let mut options = options([
        (
            "color",
            Required,
            "The button's color, a name such as `primary` or `secondary`.",
        ),
        ("outline", Flag, "Draws the button as an outline."),
        (
            "align",
            Required,
            "The button's alignment: `left`, `center` or `right`.",
        ),
        ("expand", Flag, "Makes the button as wide as its container."),
        ("click-parent", Flag, IGNORED),
        (
            "tooltip",
            Required,
            "Text shown when hovering over the button.",
        ),
        ("shadow", Flag, IGNORED),
        ("class", Value, IGNORED),
    ]);
    options.extend(extra.iter().map(|(n, kind, d)| {
        let spec = OptionSpec {
            kind: *kind,
            description: Some((*d).to_owned()),
        };
        ((*n).to_owned(), spec)
    }));
    DirectiveSyntax {
        name: name.into(),
        description: Some(description.to_owned()),
        required_arguments: 1,
        argument: ArgumentSyntax::Text,
        options,
        content: ContentSyntax::Blocks,
        ..DirectiveSyntax::default()
    }
}

/// Expands the plugin's directives and role in `nodes` and below them.
fn expand(page: &mut Page<'_>, nodes: Vec<Node>) -> Vec<Node> {
    let mut out = Vec::with_capacity(nodes.len());
    // The last heading, while only labels follow it: its text before, its
    // icons and its text now.
    let mut heading: Option<(String, Vec<String>, String)> = None;
    for node in nodes {
        let node = match node {
            Node::Directive(d) if d.name == "button-link" || d.name == "button-ref" => {
                button_node(page, d)
            }
            Node::Directive(d) if DIRECTIVES.contains(&d.name.as_str()) => directive(page, d),
            Node::Directive(mut d) if page.settings.adds(&d.name) => {
                let mut children = std::mem::take(&mut d.children);
                // The parsers put a parsed argument first. It becomes
                // text, so its icons are not on the page.
                let mut argument = None;
                if let Some(Node::Custom(a)) = children.first_mut()
                    && a.kind == "directive_argument"
                {
                    let nodes = std::mem::take(&mut a.children);
                    children.remove(0);
                    let icons = page.icons.clone();
                    argument = Some(expand(page, nodes));
                    page.icons = icons;
                }
                let children = expand(page, children);
                out.extend(admonitions::admonition(&d, argument, children));
                heading = None;
                continue;
            }
            Node::Role(r) if r.name == icons::ROLE => icon(page, r),
            Node::Heading(mut h) => {
                let (before, icons) = (plain_text(&h.children), page.icon_texts.len());
                h.children = expand(page, h.children);
                heading = Some((
                    before,
                    page.icon_texts[icons..].to_vec(),
                    plain_text(&h.children),
                ));
                out.push(Node::Heading(h));
                continue;
            }
            Node::ObjectTarget(mut t) => {
                if let (Some((before, icons, now)), Some(display)) = (&heading, &mut t.display)
                    && !icons.is_empty()
                {
                    *display = without_icons(display, before, icons, now);
                }
                out.push(Node::ObjectTarget(t));
                continue;
            }
            Node::Anchor(a) => {
                out.push(Node::Anchor(a));
                continue;
            }
            mut node => {
                if let Some(children) = node.children_mut() {
                    let expanded = expand(page, std::mem::take(children));
                    *children = expanded;
                }
                node
            }
        };
        heading = None;
        out.push(node);
    }
    out
}

/// What a label shows, `display`, without the names of its heading's
/// icons: the parsers take it from the heading, whose text was `before`
/// and is `now`.
fn without_icons(display: &str, before: &str, icons: &[String], now: &str) -> String {
    let text = if display == before {
        now.to_owned()
    } else {
        icons.iter().fold(display.to_owned(), |text, icon| {
            text.replacen(icon.as_str(), "", 1)
        })
    };
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The role `ii` as a `custom:icon` node; its text, with a warning, if
/// there is no such icon.
fn icon(page: &mut Page<'_>, r: Role) -> Node {
    if let Some(file) = icons::role_file(&r, page.root)
        && !page.dependencies.contains(&file)
    {
        page.dependencies.push(file);
    }
    match icons::expand(&r, page.root) {
        Ok((icon, node)) => {
            page.icons.insert(icon.variable.clone(), icon);
            page.icon_texts.push(r.text);
            node
        }
        Err(message) => {
            page.diagnostics.push(icons::warning(message, r.span));
            let mut node = text(&r.text);
            *node.span_mut() = r.span;
            node
        }
    }
}

/// A `button-link` or `button-ref` as a `custom:button` node holding a
/// link to its target.
fn button_node(page: &mut Page<'_>, c: Directive) -> Node {
    let argument = c.argument.as_deref().unwrap_or_default().trim().to_owned();
    let option = |name: &str| c.options.get(name);
    let text_option = |name: &str| {
        option(name)
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|v| !v.is_empty())
    };
    // The content's paragraphs, as the link's text.
    let mut children: Vec<Node> = c
        .children
        .into_iter()
        .filter(|n| !matches!(n, Node::Custom(a) if a.kind == "directive_argument"))
        .flat_map(|n| match n {
            Node::Paragraph(p) => p.children,
            other => vec![other],
        })
        .collect();
    let (url, target) = if c.name == "button-ref" {
        reference(page, &argument, text_option("ref-type").unwrap_or("any"))
    } else {
        if children.is_empty() {
            children.push(text(&argument));
        }
        (argument, None)
    };
    let mut attrs = BTreeMap::new();
    for name in ["color", "align"] {
        if let Some(v) = text_option(name) {
            attrs.insert(name.to_owned(), json!(v));
        }
    }
    for name in ["outline", "expand"] {
        if option(name).is_some() {
            attrs.insert(name.to_owned(), json!(true));
        }
    }
    Node::Custom(Custom {
        span: c.span,
        kind: "button".into(),
        attrs,
        children: vec![Node::Link(Link {
            span: c.span,
            url,
            title: text_option("tooltip").map(str::to_owned),
            target,
            children: expand(page, children),
        })],
    })
}

/// A `button-ref` target as a link's URL and target: a document (by its
/// name, with or without its extension), or a label.
fn reference(page: &Page<'_>, name: &str, ref_type: &str) -> (String, Option<LinkTarget>) {
    if ref_type != "ref"
        && let Some(url) = document_url(page, name)
    {
        return (url, None);
    }
    let label = LinkTarget {
        label: Some(name.to_owned()),
        ..LinkTarget::default()
    };
    (format!("#{name}"), Some(label))
}

/// `name` as a URL to a file of the site, adding the extension if it has
/// none (the first file with that stem, in sorted order). The host gives
/// the link its target.
fn document_url(page: &Page<'_>, name: &str) -> Option<String> {
    let UrlTarget::Internal {
        path: Some(path),
        fragment: None,
    } = resolve_url(name, page.source)
    else {
        return None;
    };
    if page.files.contains(&path) {
        return Some(name.to_owned());
    }
    let prefix = format!("{path}.");
    let mut matches: Vec<&String> = page
        .files
        .iter()
        .filter(|f| {
            f.strip_prefix(&prefix)
                .is_some_and(|ext| !ext.contains(['/', '.']))
        })
        .collect();
    matches.sort();
    let ext = matches.first()?.strip_prefix(&prefix)?;
    Some(format!("{name}.{ext}"))
}

/// The `custom` node a tab directive's node stands for: of the
/// directive's name, with only its content as children, and a tab item's
/// label.
fn directive(page: &mut Page<'_>, c: Directive) -> Node {
    let label = c.argument.as_deref().map(|a| a.trim().to_owned());
    // The parsers put a parsed argument first, as a `directive_argument`.
    let children = c
        .children
        .into_iter()
        .filter(|n| !matches!(n, Node::Custom(a) if a.kind == "directive_argument"))
        .collect();
    let mut attrs = BTreeMap::new();
    if c.name == "tab-item" {
        attrs.insert("label".into(), json!(label.unwrap_or_default()));
    }
    Node::Custom(Custom {
        span: c.span,
        kind: c.name,
        attrs,
        children: expand(page, children),
    })
}

impl RewriteDocument for Extras {
    async fn run(
        &self,
        document: &mut Document,
        out: &mut DocumentOutput<Rewrite>,
        ctx: &Context,
    ) -> PluginResult<()> {
        let source = document.source.clone();
        let settings = Settings::of_context(ctx);
        let mut page = Page {
            source: &source,
            settings: &settings,
            files: &ctx.project().files,
            root: ctx.project().root.as_deref(),
            icons: BTreeMap::new(),
            icon_texts: Vec::new(),
            dependencies: Vec::new(),
            diagnostics: Vec::new(),
        };
        document.children = expand(&mut page, std::mem::take(&mut document.children));
        for icon in page.icons.into_values() {
            out.add(&ICONS, icon)?;
        }
        for file in page.dependencies {
            out.depends_on(file);
        }
        for diagnostic in page.diagnostics {
            out.diagnostic(diagnostic);
        }
        Ok(())
    }
}
