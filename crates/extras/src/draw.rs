//! What the plugin's nodes look like: in HTML, and on a printed page
//! (LaTeX and Typst).
//!
//! A printed page shows tabs one after the other, each below its label; a
//! button as its link, in a paragraph; and an icon as an image as high as
//! the text.

use lsdocs_plugin_sdk::doctree::{Custom, Image, Link, Node, Paragraph, Strong, text};
use lsdocs_plugin_sdk::draw::{Draw, Drawing};
use lsdocs_plugin_sdk::html::{escape, link_href};
use lsdocs_plugin_sdk::protocol::{FileContent, FileEntry};
use lsdocs_plugin_sdk::{Context, PluginResult};
use serde_json::Value;

use crate::icons;

/// The markups the plugin draws in.
pub(crate) const MARKUPS: &[&str] = &["html", "latex", "typst"];

/// The attribute `name` of `node`, if it is text.
fn attr<'a>(node: &'a Custom, name: &str) -> Option<&'a str> {
    node.attrs.get(name).and_then(Value::as_str)
}

fn is_html(out: &Drawing) -> bool {
    out.format().markup == "html"
}

/// `nodes` between the markup `before` and `after`.
fn wrap(out: &Drawing, before: &str, nodes: &[Node], after: &str) -> Vec<Node> {
    let mut drawn = vec![out.raw(before)];
    drawn.extend_from_slice(nodes);
    drawn.push(out.raw(after));
    drawn
}

/// Draws `custom:tab-set`.
pub(crate) struct TabSet;

impl Draw for TabSet {
    async fn draw(
        &self,
        node: &Custom,
        out: &mut Drawing,
        _ctx: &Context,
    ) -> PluginResult<Option<Vec<Node>>> {
        Ok(Some(if is_html(out) {
            wrap(
                out,
                "<lsd-tabs class=\"lsd-tabs\">\n",
                &node.children,
                "</lsd-tabs>\n",
            )
        } else {
            node.children.clone()
        }))
    }
}

/// Draws `custom:tab-item`.
pub(crate) struct TabItem;

impl Draw for TabItem {
    async fn draw(
        &self,
        node: &Custom,
        out: &mut Drawing,
        _ctx: &Context,
    ) -> PluginResult<Option<Vec<Node>>> {
        let label = attr(node, "label").unwrap_or_default();
        if is_html(out) {
            let label = escape(label);
            let start = format!(
                "<div class=\"lsd-tab\" data-label=\"{label}\" role=\"group\" \
                 aria-label=\"{label}\">\n"
            );
            return Ok(Some(wrap(out, &start, &node.children, "</div>\n")));
        }
        let mut drawn = Vec::with_capacity(node.children.len() + 1);
        if !label.is_empty() {
            let label = Strong {
                children: vec![text(label)],
                ..Strong::default()
            };
            drawn.push(Node::Paragraph(Paragraph {
                span: node.span,
                children: vec![label.into()],
            }));
        }
        drawn.extend_from_slice(&node.children);
        Ok(Some(drawn))
    }
}

/// Draws `custom:button`: in HTML a paragraph, aligned by `align`, whose
/// links are `a.lsd-button`s with the other options as data.
pub(crate) struct Button;

impl Draw for Button {
    async fn draw(
        &self,
        node: &Custom,
        out: &mut Drawing,
        _ctx: &Context,
    ) -> PluginResult<Option<Vec<Node>>> {
        if !is_html(out) {
            return Ok(Some(vec![Node::Paragraph(Paragraph {
                span: node.span,
                children: node.children.clone(),
            })]));
        }
        let mut row = String::from("<p class=\"lsd-button-row\"");
        if let Some(align) = attr(node, "align") {
            row.push_str(&format!(" data-align=\"{}\"", escape(align)));
        }
        row.push('>');
        let mut data = String::new();
        if let Some(color) = attr(node, "color") {
            data.push_str(&format!(" data-color=\"{}\"", escape(color)));
        }
        for key in ["outline", "expand"] {
            if node.attrs.get(key) == Some(&Value::Bool(true)) {
                data.push_str(&format!(" data-{key}"));
            }
        }
        let mut drawn = vec![out.raw(row)];
        for child in &node.children {
            match child {
                Node::Link(link) => {
                    let start = button_link(out.source(), link, &data);
                    drawn.extend(wrap(out, &start, &link.children, "</a>"));
                }
                other => drawn.push(other.clone()),
            }
        }
        drawn.push(out.raw("</p>\n"));
        Ok(Some(drawn))
    }
}

/// The start tag of a button's link on the page `source`.
fn button_link(source: &str, link: &Link, data: &str) -> String {
    let title = link
        .title
        .as_deref()
        .map(|title| format!(" title=\"{}\"", escape(title)))
        .unwrap_or_default();
    format!(
        "<a class=\"lsd-button\" href=\"{}\"{title}{data}>",
        escape(&link_href(source, link))
    )
}

/// Draws `custom:icon`: in HTML by the CSS variable that holds it.
pub(crate) struct Icon;

impl Draw for Icon {
    async fn draw(
        &self,
        node: &Custom,
        out: &mut Drawing,
        ctx: &Context,
    ) -> PluginResult<Option<Vec<Node>>> {
        if is_html(out) {
            return Ok(attr(node, "variable").map(|variable| vec![out.raw(html(node, variable))]));
        }
        let Some(name) = attr(node, "name") else {
            return Ok(None);
        };
        let title = attr(node, "title");
        let root = ctx.project().root.as_deref();
        if let Some(file) = icons::file(name, root) {
            out.depends_on(file);
        }
        let icon = match icons::resolve(name, root) {
            Ok(icon) => icon,
            // Its file went away since the page was read.
            Err(message) => {
                out.diagnostic(icons::warning(message, node.span));
                return Ok(Some(vec![text(title.unwrap_or(name))]));
            }
        };
        let path = format!("_icons/{}.svg", icon.variable.trim_start_matches('-'));
        out.file(FileEntry::new(
            path.clone(),
            FileContent::Bytes(icon.svg.into_bytes()),
        ));
        Ok(Some(vec![Node::Image(Image {
            span: node.span,
            url: path,
            alt: title.unwrap_or_default().to_owned(),
            width: Some(format!("{}em", icon.ratio)),
            height: Some("1em".into()),
            ..Image::default()
        })]))
    }
}

/// An icon in HTML.
fn html(node: &Custom, variable: &str) -> String {
    let ratio = node.attrs.get("ratio").and_then(Value::as_f64);
    let start = format!(
        "<span class=\"lsd-ii\" style=\"--lsd-ii: var({}); --lsd-ii-ratio: {}\"",
        escape(variable),
        ratio.unwrap_or(1.0)
    );
    match attr(node, "title").map(escape) {
        Some(title) => {
            format!("{start} role=\"img\" aria-label=\"{title}\" title=\"{title}\"></span>")
        }
        // Decoration, which screen readers pass over.
        None => format!("{start} aria-hidden=\"true\"></span>"),
    }
}
