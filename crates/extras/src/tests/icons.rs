//! The role `ii` and the stylesheet of the icons a site uses.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use lsdocs_plugin_sdk::doctree::{Node, plain_text};
use lsdocs_plugin_sdk::protocol::{ConfigInfo, HookDocumentParams, Syntax};
use lsdocs_plugin_sdk::testing::{self, TestRun};

use super::*;

/// A new directory of its own, as a project's.
pub(super) fn temp() -> String {
    static N: AtomicUsize = AtomicUsize::new(0);
    let n = N.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("lsdocs-extras-{}-{n}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir.to_str().unwrap().replace('\\', "/")
}

/// The setup of the project in `root`, which also has its `.config` and
/// the stash.
pub(super) fn setup(root: &str) -> Result<lsdocs_plugin_sdk::Setup, String> {
    let params = InitializeParams {
        project: ProjectInfo {
            root: Some(root.to_owned()),
            ..ProjectInfo::default()
        },
        config: ConfigInfo {
            dir: format!("{root}/.config"),
            name: "extras".into(),
        },
        stash: format!("{root}/stash"),
        ..InitializeParams::default()
    };
    plugin().setup(&params)
}

fn parse(source: &str, text: &str, syntax: &Syntax) -> Document {
    let (document, diagnostics) = if source.ends_with(".rst") {
        lsdocs_parser_rst::parse(source, text, None, syntax)
    } else {
        lsdocs_parser_markdown::myst::parse_with_syntax(source, text, syntax)
    };
    assert!(diagnostics.is_empty(), "{source}: {diagnostics:?}");
    document
}

/// Runs the plugin over `files` in the project `root`.
pub(super) async fn run(root: &str, files: &[(&str, &str)]) -> TestRun {
    let setup = setup(root).unwrap();
    let syntax = crate::syntax(&crate::Settings::of(&setup));
    let documents = files.iter().map(|(s, t)| parse(s, t, &syntax)).collect();
    testing::run(&plugin(), &testing::context(&setup), documents)
        .await
        .unwrap()
}

/// The stylesheet `run` left in `root`: its path in the output and text.
pub(super) fn stylesheet(run: &TestRun, root: &str) -> Option<(String, String)> {
    let files = run.entries("files");
    let assets = run.entries("html-assets");
    assert_eq!(files.len(), assets.len());
    let file = files.first()?;
    assert_eq!(files.len(), 1, "one stylesheet");
    let path = file.value["path"].as_str().unwrap().to_owned();
    assert_eq!(assets[0].value, json!({"path": path, "kind": "css"}));
    let text = std::fs::read_to_string(Path::new(root).join("stash").join(&path)).unwrap();
    Some((path, text))
}

pub(super) const SVG: &str =
    "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 30 20\"><path d=\"M0 0\"/></svg>";

pub(super) fn write(root: &str, path: &str, text: &str) {
    let path = PathBuf::from(root).join(path);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
}

/// The role's text in both markups.
fn both(text: &str) -> [(&'static str, String); 2] {
    [
        ("a.rst", format!("x :ii:`{text}` y\n")),
        ("a.md", format!("x {{ii}}`{text}` y\n")),
    ]
}

#[tokio::test]
async fn icon_role() {
    for (source, text) in both("material/library") {
        let run = run(&temp(), &[(source, &text)]).await;
        let (document, diagnostics) = &run.documents[0];
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
        let Node::Paragraph(p) = &document.children[0] else {
            unreachable!()
        };
        assert!(p.children[1].span().is_some(), "{source}");
        assert_eq!(
            without_spans(serde_json::to_value(&p.children).unwrap()),
            json!([
                {"type": "text", "value": "x "},
                {"type": "custom", "kind": "icon", "children": [], "attrs": {
                    "name": "material/library",
                    "variable": "--lsd-ii-material-library",
                    "ratio": 1.0,
                }},
                {"type": "text", "value": " y"},
            ]),
            "{source}"
        );
        let entries = run.entries("icons");
        assert_eq!(entries.len(), 1);
        let icon = &entries[0].value;
        assert_eq!(icon["variable"], "--lsd-ii-material-library");
        assert_eq!(icon["pack"], "material");
        assert!(icon["svg"].as_str().unwrap().starts_with("<svg"));
    }
}

/// The `custom:icon` node in `document`.
fn icon_attrs(document: &Document) -> Value {
    document
        .descendants()
        .find_map(|n| match n {
            Node::Custom(c) if c.kind == "icon" => Some(json!(c.attrs)),
            _ => None,
        })
        .unwrap()
}

#[tokio::test]
async fn icon_role_with_a_title() {
    for (source, text) in both("written in Rust <fontawesome/brands/rust>") {
        let run = run(&temp(), &[(source, &text)]).await;
        let attrs = icon_attrs(&run.documents[0].0);
        assert_eq!(attrs["title"], "written in Rust", "{source}");
        assert_eq!(attrs["name"], "fontawesome/brands/rust");
        assert_eq!(attrs["variable"], "--lsd-ii-fontawesome-brands-rust");
    }
}

/// Files are relative to the project, whatever page names them, and the
/// page depends on them, there or not.
#[tokio::test]
async fn icon_files() {
    let root = temp();
    write(&root, "img/logo.SVG", &format!("\u{feff}{SVG}\n"));
    write(&root, "img/not.svg", "<html/>");
    std::fs::write(format!("{root}/img/latin.svg"), b"<svg>\xe9</svg>").unwrap();
    let plugin = plugin();
    let context = testing::context(&setup(&root).unwrap());
    let absolute = format!("{root}/img/logo.SVG");
    for (name, dependency, problem) in [
        ("img/logo.SVG", "img/logo.SVG", None),
        ("./docs/../img/logo.SVG", "img/logo.SVG", None),
        (absolute.as_str(), "img/logo.SVG", None),
        (
            "img/none.svg",
            "img/none.svg",
            Some("cannot read the icon `img/none.svg`"),
        ),
        ("img/not.svg", "img/not.svg", Some("is not an SVG file")),
        ("img/latin.svg", "img/latin.svg", Some("is not an SVG file")),
    ] {
        for source in ["guide/a.rst", "guide/a.md"] {
            let text = if source.ends_with("rst") {
                format!(":ii:`{name}`\n")
            } else {
                format!("{{ii}}`{name}`\n")
            };
            let result = plugin
                .hook_document(
                    HookDocumentParams {
                        hook: "expand".into(),
                        document: parse(source, &text, &syntax()),
                        format: Default::default(),
                    },
                    &context,
                )
                .await
                .unwrap();
            assert_eq!(result.dependencies, [dependency], "{name}");
            if let Some(problem) = problem {
                let message = &result.diagnostics[0].message;
                assert!(message.contains(problem), "{message}");
                continue;
            }
            assert!(result.diagnostics.is_empty(), "{:?}", result.diagnostics);
            let attrs = icon_attrs(&result.document.unwrap());
            assert_eq!(attrs["ratio"], 1.5);
            let variable = attrs["variable"].as_str().unwrap();
            let hash = variable.strip_prefix("--lsd-ii-file-logo-").unwrap();
            assert!(hash.len() == 8 && hash.bytes().all(|b| b.is_ascii_hexdigit()));
            let entry = &result.entries["icons"][0];
            assert_eq!(entry["svg"], SVG);
            assert!(entry.get("pack").is_none());
        }
    }
}

#[tokio::test]
async fn unknown_icons_warn() {
    for (name, problem) in [
        (
            "material/no-such",
            "Material Design Icons has no icon `no-such`",
        ),
        ("nopack/library", "no icon `nopack/library`"),
        ("library", "no icon `library`"),
        ("Books <material/no-such>", "has no icon `no-such`"),
    ] {
        for (source, text) in both(name) {
            let run = run(&temp(), &[(source, &text)]).await;
            let (document, diagnostics) = &run.documents[0];
            assert_eq!(diagnostics.len(), 1);
            let d = &diagnostics[0];
            assert!(d.message.contains(problem), "{}", d.message);
            assert_eq!(d.code.as_deref(), Some("unknown-icon"));
            assert_eq!(d.severity, lsdocs_plugin_sdk::protocol::Severity::Warning);
            let span = d.span.as_ref().unwrap();
            let marked = &text[span.start as usize..span.end as usize];
            assert!(marked.contains(name) && !marked.contains("x "), "{marked}");
            assert_eq!(
                plain_text(&document.children),
                format!("x {name} y"),
                "the text is kept"
            );
            assert!(run.entries("icons").is_empty());
        }
    }
}

#[tokio::test]
async fn names_never_share_a_variable() {
    let root = temp();
    write(&root, "a/logo.svg", SVG);
    write(&root, "b/logo.svg", SVG);
    let run = run(
        &root,
        &[(
            "a.md",
            "{ii}`a/logo.svg` {ii}`b/logo.svg` {ii}`./a/logo.svg`\n",
        )],
    )
    .await;
    assert_eq!(run.entries("icons").len(), 2);
}

/// The page title, the navigation and the search index are the text of a
/// heading; what links to its label show is `display`.
#[tokio::test]
async fn icons_leave_no_text() {
    for (source, text) in [
        (
            "a.rst",
            ".. _top:\n\n:ii:`material/library` The :ii:`a b <simple/github>` *shelf*\n====================================================================\n",
        ),
        (
            "a.md",
            "(top)=\n# {ii}`material/library` The {ii}`a b <simple/github>` *shelf*\n",
        ),
    ] {
        let run = run(&temp(), &[(source, text)]).await;
        let document = &run.documents[0].0;
        let heading = document
            .descendants()
            .find(|n| matches!(n, Node::Heading(_)))
            .unwrap();
        let shown = plain_text(heading.children());
        assert_eq!(
            shown.split_whitespace().collect::<Vec<_>>(),
            ["The", "shelf"]
        );
        let displays: Vec<&str> = document
            .descendants()
            .filter_map(|n| match n {
                Node::ObjectTarget(t) => t.display.as_deref(),
                _ => None,
            })
            .collect();
        assert!(!displays.is_empty(), "{source}");
        assert!(
            displays.iter().all(|d| *d == "The shelf"),
            "{source}: {displays:?}"
        );
    }
}

/// A label's text that is not the heading's as the plugin sees it (the
/// parsers differ on math) loses the icon's name too; one of a heading
/// without icons, or of something else, is left alone.
#[test]
fn labels_without_icons() {
    let icons = ["material/library".to_owned()];
    assert_eq!(
        crate::without_icons(
            "material/library x^2 is",
            "material/library  is",
            &icons,
            "  is"
        ),
        "x^2 is"
    );
    assert_eq!(
        crate::without_icons(
            "material/library: material/library",
            "material/library: material/library",
            &icons,
            "material/library: "
        ),
        "material/library:"
    );
}

#[tokio::test]
async fn one_stylesheet() {
    let pages = [
        ("a.md", "{ii}`simple/github` {ii}`material/library`\n"),
        (
            "b.rst",
            ":ii:`octicons/git-branch-16` :ii:`material/library`\n",
        ),
    ];
    let root = temp();
    let (path, css) = stylesheet(&run(&root, &pages).await, &root).unwrap();
    let variables: Vec<&str> = css
        .lines()
        .filter_map(|l| l.trim_start().split_once(": url(\"data:image/svg+xml,"))
        .map(|(v, _)| v)
        .collect();
    assert_eq!(
        variables,
        [
            "--lsd-ii-material-library",
            "--lsd-ii-octicons-git-branch-16",
            "--lsd-ii-simple-github",
        ]
    );
    let root = temp();
    let other = run(&root, &[pages[1], pages[0]]).await;
    assert_eq!(stylesheet(&other, &root).unwrap(), (path.clone(), css));
    let hash = path
        .strip_prefix("_assets/icons.")
        .and_then(|p| p.strip_suffix(".css"))
        .unwrap();
    assert!(hash.len() == 8 && hash.bytes().all(|b| b.is_ascii_hexdigit()));
}

#[tokio::test]
async fn no_icons_no_file() {
    let root = temp();
    let run = run(&root, &[("a.md", "Text.\n\n{ii}`material/no-such`\n")]).await;
    assert_eq!(stylesheet(&run, &root), None);
}

/// Any SVG is one valid `url("...")`, which is the SVG again.
#[tokio::test]
async fn svg_in_css() {
    let svg = "<?xml version=\"1.0\"?>\r\n<!-- 50% \\ `{|}^` */ caf\u{e9} -->\n\
               <svg xmlns='http://www.w3.org/2000/svg'>\t<path fill=\"#fff\" d='M0 0'/></svg>";
    let root = temp();
    write(&root, "a.svg", svg);
    let run = run(&root, &[("a.md", "{ii}`a.svg`\n")]).await;
    let (_, css) = stylesheet(&run, &root).unwrap();
    let url = css.split_once("url(\"").unwrap().1;
    let (url, rest) = url.split_once('"').unwrap();
    assert!(rest.starts_with(");\n}"), "{rest}");
    assert!(css.is_ascii() && !url.contains(['#', '<', '>', '\\', '\n', '\r', '\t']));
    let encoded = url.strip_prefix("data:image/svg+xml,").unwrap();
    let mut bytes = Vec::new();
    let mut rest = encoded.as_bytes().iter();
    while let Some(byte) = rest.next() {
        if *byte == b'%' {
            let hex = [*rest.next().unwrap(), *rest.next().unwrap()];
            let hex = std::str::from_utf8(&hex).unwrap();
            bytes.push(u8::from_str_radix(hex, 16).unwrap());
        } else {
            bytes.push(*byte);
        }
    }
    assert_eq!(String::from_utf8(bytes).unwrap(), svg);
}

#[tokio::test]
async fn stylesheet_names_licenses() {
    let root = temp();
    write(&root, "a.svg", SVG);
    let run1 = run(
        &root,
        &[(
            "a.md",
            "{ii}`simple/sass` {ii}`simple/github` {ii}`fontawesome/solid/star` {ii}`a.svg`\n",
        )],
    )
    .await;
    let (_, css) = stylesheet(&run1, &root).unwrap();
    let comment = css.split_once("*/").unwrap().0;
    for (line, count) in [
        ("Font Awesome Free: CC-BY-4.0, https://", 1),
        ("Simple Icons: CC0-1.0, https://", 1),
        ("simple/sass: CC-BY-NC-SA-3.0", 1),
        ("Material", 0),
        ("simple/github", 0),
    ] {
        assert_eq!(comment.matches(line).count(), count, "{line}: {comment}");
    }
    let root = temp();
    write(&root, "a.svg", SVG);
    let (_, css) = stylesheet(&run(&root, &[("a.md", "{ii}`a.svg`\n")]).await, &root).unwrap();
    assert!(css.starts_with(":root"), "no credits to give: {css}");
}

#[tokio::test]
async fn the_name_follows_the_content() {
    let root = temp();
    let pages = [("a.md", "{ii}`a.svg`\n")];
    write(&root, "a.svg", SVG);
    let first = stylesheet(&run(&root, &pages).await, &root).unwrap();
    assert_eq!(stylesheet(&run(&root, &pages).await, &root).unwrap(), first);
    write(&root, "a.svg", &SVG.replace("M0 0", "M1 1"));
    let second = stylesheet(&run(&root, &pages).await, &root).unwrap();
    assert_ne!(first.0, second.0);
}
