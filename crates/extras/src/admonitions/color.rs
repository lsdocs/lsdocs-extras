//! Colors in the settings: the forms that formats other than HTML can read
//! too.

/// CSS's named colors, sorted.
#[rustfmt::skip]
const NAMES: [&str; 148] = [
    "aliceblue", "antiquewhite", "aqua", "aquamarine", "azure",
    "beige", "bisque", "black", "blanchedalmond", "blue",
    "blueviolet", "brown", "burlywood", "cadetblue", "chartreuse",
    "chocolate", "coral", "cornflowerblue", "cornsilk", "crimson",
    "cyan", "darkblue", "darkcyan", "darkgoldenrod", "darkgray",
    "darkgreen", "darkgrey", "darkkhaki", "darkmagenta", "darkolivegreen",
    "darkorange", "darkorchid", "darkred", "darksalmon", "darkseagreen",
    "darkslateblue", "darkslategray", "darkslategrey", "darkturquoise", "darkviolet",
    "deeppink", "deepskyblue", "dimgray", "dimgrey", "dodgerblue",
    "firebrick", "floralwhite", "forestgreen", "fuchsia", "gainsboro",
    "ghostwhite", "gold", "goldenrod", "gray", "green",
    "greenyellow", "grey", "honeydew", "hotpink", "indianred",
    "indigo", "ivory", "khaki", "lavender", "lavenderblush",
    "lawngreen", "lemonchiffon", "lightblue", "lightcoral", "lightcyan",
    "lightgoldenrodyellow", "lightgray", "lightgreen", "lightgrey", "lightpink",
    "lightsalmon", "lightseagreen", "lightskyblue", "lightslategray", "lightslategrey",
    "lightsteelblue", "lightyellow", "lime", "limegreen", "linen",
    "magenta", "maroon", "mediumaquamarine", "mediumblue", "mediumorchid",
    "mediumpurple", "mediumseagreen", "mediumslateblue", "mediumspringgreen", "mediumturquoise",
    "mediumvioletred", "midnightblue", "mintcream", "mistyrose", "moccasin",
    "navajowhite", "navy", "oldlace", "olive", "olivedrab",
    "orange", "orangered", "orchid", "palegoldenrod", "palegreen",
    "paleturquoise", "palevioletred", "papayawhip", "peachpuff", "peru",
    "pink", "plum", "powderblue", "purple", "rebeccapurple",
    "red", "rosybrown", "royalblue", "saddlebrown", "salmon",
    "sandybrown", "seagreen", "seashell", "sienna", "silver",
    "skyblue", "slateblue", "slategray", "slategrey", "snow",
    "springgreen", "steelblue", "tan", "teal", "thistle",
    "tomato", "turquoise", "violet", "wheat", "white",
    "whitesmoke", "yellow", "yellowgreen",
];

/// Whether `text` is a hex color (`#rgb`, `#rgba`, `#rrggbb`,
/// `#rrggbbaa`), `rgb()` or `rgba()` (with commas or with spaces), or one
/// of CSS's color names, in any case.
pub(super) fn is_valid(text: &str) -> bool {
    // CSS has fewer kinds of white space than Rust.
    if !text.bytes().all(|b| b == b' ' || b.is_ascii_graphic()) {
        return false;
    }
    let text = text.trim().to_ascii_lowercase();
    if let Some(digits) = text.strip_prefix('#') {
        return matches!(digits.len(), 3 | 4 | 6 | 8)
            && digits.bytes().all(|b| b.is_ascii_hexdigit());
    }
    if NAMES.binary_search(&text.as_str()).is_ok() {
        return true;
    }
    text.strip_prefix("rgba(")
        .or_else(|| text.strip_prefix("rgb("))
        .and_then(|rest| rest.strip_suffix(')'))
        .is_some_and(channels)
}

/// Whether `text` is what goes between the parentheses of `rgb()`:
/// `1, 2, 3`, `1, 2, 3, 0.5`, `1 2 3` or `1 2 3 / 50%`.
fn channels(text: &str) -> bool {
    let parts: Vec<&str> = if text.contains(',') {
        text.split(',').map(str::trim).collect()
    } else {
        let (colors, alpha) = match text.split_once('/') {
            Some((colors, alpha)) => (colors, Some(alpha.trim())),
            None => (text, None),
        };
        let colors: Vec<&str> = colors.split_whitespace().collect();
        if colors.len() != 3 {
            return false;
        }
        colors.into_iter().chain(alpha).collect()
    };
    let (colors, alpha) = match parts[..] {
        [r, g, b] => ([r, g, b], None),
        [r, g, b, alpha] => ([r, g, b], Some(alpha)),
        _ => return false,
    };
    // All numbers or all percentages.
    (colors.iter().all(|c| within(c, 255.0))
        || colors
            .iter()
            .all(|c| c.strip_suffix('%').is_some_and(|c| within(c, 100.0))))
        && alpha.is_none_or(|a| match a.strip_suffix('%') {
            Some(a) => within(a, 100.0),
            None => within(a, 1.0),
        })
}

/// Whether `text` is a plain number from 0 to `max`.
fn within(text: &str, max: f64) -> bool {
    text.bytes().all(|b| b.is_ascii_digit() || b == b'.')
        && text.ends_with(|c: char| c.is_ascii_digit())
        && text.parse::<f64>().is_ok_and(|n| n <= max)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colors() {
        for color in [
            "#abc",
            "#ABCD",
            "#2b9b46",
            "#2b9b4680",
            " RebeccaPurple ",
            "aliceblue",
            "yellowgreen",
            "rgb(1, 2, 3)",
            "rgb(1,2,3,.5)",
            "rgba(100%, 0%, 50.5%, 50%)",
            "RGB(1 2 3)",
            "rgb( 1 2 3 / 50% )",
            "rgba(255 255 255 / 1)",
        ] {
            assert!(is_valid(color), "{color}");
        }
        for color in [
            "",
            "#",
            "#12345",
            "#ggg",
            "#\u{e9}a",
            "blurple",
            "currentcolor",
            "rgb()",
            "rgb(1, 2)",
            "rgb(1, 2, 3, 4)",
            "rgb(1, 2, 256)",
            "rgb(1, 2, 50%)",
            "rgb(1, 2, 3",
            "rgb(1 2, 3)",
            "rgb(1 2 3 4)",
            "rgb(1 2 3 /)",
            "rgb(1, 2, -3)",
            "rgb(1, 2, inf)",
            "rgb(1., 2, 3)",
            "rgb(1, 2, 3 / 1)",
            "red; } body { display: none",
            "rgb(1\u{a0}2\u{a0}3)",
            "\u{a0}red",
            "rgb(1\u{b}2 3)",
            "var(--x)",
            "url(x)",
        ] {
            assert!(!is_valid(color), "{color}");
        }
    }
}
