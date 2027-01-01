//! What the plugin's nodes look like in each format.

use lsdocs_plugin_sdk::doctree::{Custom, Link, LinkTarget, Node, text};
use lsdocs_plugin_sdk::protocol::{DrawParams, DrawResult, FileContent, FormatInfo};

use super::icons::{setup, temp};
use super::*;

/// Draws `node`, which is on the page `a/b.md` of the project in `root`.
async fn draw_in(root: &str, markup: &str, node: Node) -> DrawResult {
    let format = FormatInfo {
        name: markup.into(),
        markup: markup.into(),
    };
    let ctx = testing::context_for(&setup(root).unwrap(), format.clone());
    let params = DrawParams {
        format,
        source: "a/b.md".into(),
        nodes: vec![node],
    };
    plugin().draw_nodes(params, &ctx).await.unwrap()
}

fn custom(kind: &str, attrs: Value, children: Vec<Node>) -> Node {
    Node::Custom(Custom {
        kind: kind.into(),
        attrs: serde_json::from_value(attrs).unwrap(),
        children,
        ..Custom::default()
    })
}

/// What stands for `node`, with the values of `raw` nodes as they are and
/// the others as JSON.
async fn draw(markup: &str, node: Node) -> Vec<Value> {
    let root = temp();
    let mut result = draw_in(&root, markup, node).await;
    std::fs::remove_dir_all(&root).unwrap();
    assert!(result.diagnostics.is_empty(), "{:?}", result.diagnostics);
    let nodes = result.drawn.remove(0).unwrap();
    nodes
        .into_iter()
        .map(|n| match n {
            Node::Raw(raw) => {
                assert_eq!(raw.format, markup);
                json!(raw.value)
            }
            n => serde_json::to_value(n).unwrap(),
        })
        .collect()
}

fn t(value: &str) -> Value {
    json!({"type": "text", "value": value})
}

#[tokio::test]
async fn tabs() {
    let item = || custom("tab-item", json!({"label": "C & \"C\""}), vec![text("x")]);
    let set = || custom("tab-set", json!({}), vec![item()]);
    let inner = serde_json::to_value(item()).unwrap();
    assert_eq!(
        draw("html", set()).await,
        [
            json!("<lsd-tabs class=\"lsd-tabs\">\n"),
            inner.clone(),
            json!("</lsd-tabs>\n")
        ]
    );
    assert_eq!(
        draw("html", item()).await,
        [
            json!(
                "<div class=\"lsd-tab\" data-label=\"C &amp; &quot;C&quot;\" role=\"group\" \
                 aria-label=\"C &amp; &quot;C&quot;\">\n"
            ),
            t("x"),
            json!("</div>\n")
        ]
    );
    for markup in ["latex", "typst"] {
        assert_eq!(draw(markup, set()).await, std::slice::from_ref(&inner));
        assert_eq!(
            draw(markup, item()).await,
            [
                json!({"type": "paragraph", "children": [
                    {"type": "strong", "children": [t("C & \"C\"")]}
                ]}),
                t("x")
            ]
        );
    }
}

#[tokio::test]
async fn buttons() {
    let link = || {
        Node::Link(Link {
            url: "#x".into(),
            title: Some("Read <it>".into()),
            target: Some(LinkTarget {
                document: Some("c/d.rst".into()),
                anchor: Some("x".into()),
                ..LinkTarget::default()
            }),
            children: vec![text("Start")],
            ..Link::default()
        })
    };
    let all = json!({"color": "primary", "outline": true, "expand": true, "align": "center"});
    assert_eq!(
        draw("html", custom("button", all.clone(), vec![link()])).await,
        [
            json!("<p class=\"lsd-button-row\" data-align=\"center\">"),
            json!(
                "<a class=\"lsd-button\" href=\"../c/d.html#x\" title=\"Read &lt;it&gt;\" \
                 data-color=\"primary\" data-outline data-expand>"
            ),
            t("Start"),
            json!("</a>"),
            json!("</p>\n")
        ]
    );
    assert_eq!(
        draw("html", custom("button", json!({}), Vec::new())).await,
        [json!("<p class=\"lsd-button-row\">"), json!("</p>\n")]
    );
    for markup in ["latex", "typst"] {
        let link = serde_json::to_value(link()).unwrap();
        assert_eq!(
            draw(
                markup,
                custom("button", all.clone(), vec![self::link(&link)])
            )
            .await,
            [json!({"type": "paragraph", "children": [link]})]
        );
    }
}

fn link(value: &Value) -> Node {
    serde_json::from_value(value.clone()).unwrap()
}

#[tokio::test]
async fn icons_in_html() {
    let variable = "--lsd-ii-material-library";
    assert_eq!(
        draw(
            "html",
            custom("icon", json!({"variable": variable}), Vec::new())
        )
        .await,
        [json!(
            "<span class=\"lsd-ii\" style=\"--lsd-ii: var(--lsd-ii-material-library); \
             --lsd-ii-ratio: 1\" aria-hidden=\"true\"></span>"
        )]
    );
    let attrs = json!({"variable": variable, "ratio": 1.25, "title": "The \"library\""});
    assert_eq!(
        draw("html", custom("icon", attrs, Vec::new())).await,
        [json!(
            "<span class=\"lsd-ii\" style=\"--lsd-ii: var(--lsd-ii-material-library); \
             --lsd-ii-ratio: 1.25\" role=\"img\" aria-label=\"The &quot;library&quot;\" \
             title=\"The &quot;library&quot;\"></span>"
        )]
    );
    // Not one of the plugin's making.
    let root = temp();
    for markup in ["html", "typst"] {
        let result = draw_in(&root, markup, custom("icon", json!({}), Vec::new())).await;
        assert_eq!(result.drawn, [None]);
    }
    std::fs::remove_dir_all(&root).unwrap();
}

const SVG: &str = "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 30 20\"/>";

/// The one file of `result`, which its one image names.
fn image(result: &DrawResult) -> (Value, String) {
    let [file] = &result.files[..] else {
        unreachable!("{result:?}")
    };
    let FileContent::Bytes(svg) = &file.content else {
        unreachable!("{file:?}")
    };
    let nodes = result.drawn[0].as_ref().unwrap();
    assert_eq!(nodes.len(), 1);
    let image = serde_json::to_value(&nodes[0]).unwrap();
    assert_eq!(image["type"], "image");
    assert_eq!(image["url"], json!(file.path));
    (image, String::from_utf8(svg.clone()).unwrap())
}

#[tokio::test]
async fn icons_in_print_are_images() {
    let root = temp();
    for markup in ["latex", "typst"] {
        let attrs = json!({"name": "material/library", "title": "Books"});
        let result = draw_in(&root, markup, custom("icon", attrs, Vec::new())).await;
        let (image, svg) = image(&result);
        assert_eq!(image["url"], "_icons/lsd-ii-material-library.svg");
        assert_eq!(image["alt"], "Books");
        assert_eq!(
            (&image["width"], &image["height"]),
            (&json!("1em"), &json!("1em"))
        );
        assert!(svg.starts_with("<svg"), "{svg}");
        assert!(result.dependencies.is_empty());
    }
    std::fs::remove_dir_all(&root).unwrap();
}

#[tokio::test]
async fn a_changed_svg_is_a_dependency() {
    let root = temp();
    std::fs::write(format!("{root}/logo.svg"), SVG).unwrap();
    let icon = || custom("icon", json!({"name": "./logo.svg"}), Vec::new());
    let result = draw_in(&root, "typst", icon()).await;
    let (image, svg) = image(&result);
    assert_eq!(
        (&image["width"], &image["height"]),
        (&json!("1.5em"), &json!("1em"))
    );
    assert_eq!(svg, SVG);
    assert_eq!(result.dependencies, ["logo.svg"]);

    // Gone: still a dependency, as it may come back.
    std::fs::remove_file(format!("{root}/logo.svg")).unwrap();
    let result = draw_in(&root, "typst", icon()).await;
    std::fs::remove_dir_all(&root).unwrap();
    assert_eq!(result.drawn, [Some(vec![text("./logo.svg")])]);
    assert_eq!(result.dependencies, ["logo.svg"]);
    assert_eq!(result.diagnostics.len(), 1);
    assert!(
        result.diagnostics[0]
            .message
            .contains("cannot read the icon")
    );
}
