//! Lucide icon set, embedded and served through the app asset source.
//!
//! GPUI paints an SVG as an alpha mask in `style.text.color`, so every icon
//! must be given an explicit `.text_color()` or it renders nothing.

use gpui::{img, px, svg, Img, Rgba, SharedString, Styled, Svg};

macro_rules! icon_set {
    ($($name:literal),* $(,)?) => {
        pub const ICONS: &[(&str, &[u8])] = &[
            $(( $name, include_bytes!(concat!("../../assets/icons/", $name, ".svg")) )),*
        ];
    };
}

icon_set!(
    "arrow-up",
    "braces",
    "brand-9router",
    "brand-anthropic",
    "brand-deepseek",
    "brand-gemini",
    "brand-groq",
    "brand-lmstudio",
    "brand-mistral",
    "brand-ollama",
    "brand-omniroute",
    "brand-openai",
    "brand-openrouter",
    "brand-vibe-assembly",
    "brand-vibe-router",
    "brand-xai",
    "check",
    "chevron-down",
    "chevron-left",
    "chevron-right",
    "code",
    "copy",
    "external-link",
    "file-code",
    "file-text",
    "files",
    "folder",
    "folder-open",
    "gauge",
    "git-branch",
    "github",
    "globe",
    "history",
    "image",
    "info",
    "lock",
    "message-circle",
    "mic",
    "minus",
    "monitor",
    "moon",
    "more-horizontal",
    "network",
    "panel-bottom",
    "panel-left",
    "panel-right",
    "pin",
    "play",
    "plus",
    "refresh-cw",
    "scale",
    "search",
    "settings",
    "sparkles",
    "square",
    "sun",
    "triangle-alert",
    "undo-2",
    "upload",
    "x",
);

const PREFIX: &str = "icon/";
const SUFFIX: &str = ".svg";

pub fn asset(path: &str) -> Option<&'static [u8]> {
    let name = path.strip_prefix(PREFIX)?.strip_suffix(SUFFIX)?;
    ICONS
        .iter()
        .find(|(candidate, _)| *candidate == name)
        .map(|(_, bytes)| *bytes)
}

pub fn list(prefix: &str) -> Vec<SharedString> {
    ICONS
        .iter()
        .map(|(name, _)| format!("{PREFIX}{name}{SUFFIX}"))
        .filter(|path| path.starts_with(prefix))
        .map(SharedString::from)
        .collect()
}

pub fn icon(name: &'static str, size: f32, color: Rgba) -> Svg {
    svg()
        .path(format!("{PREFIX}{name}{SUFFIX}"))
        .size(px(size))
        .flex_shrink_0()
        .text_color(color)
}

/// A full-colour artwork rendered as an image instead of an alpha mask,
/// for app icons that ship with their own ground baked in. The caller
/// clips it to the tile (the tile's corner radius does the rounding).
pub fn icon_img(name: &'static str, size: f32) -> Img {
    img(format!("{PREFIX}{name}{SUFFIX}"))
        .size(px(size))
        .flex_shrink_0()
}

/// An icon at an explicit width and height, for artwork whose canvas is
/// not square (GPUI scales SVG uniformly by width, so a wide element
/// letterboxes the mark instead of stretching it).
pub fn icon_wide(name: &'static str, width: f32, height: f32, color: Rgba) -> Svg {
    svg()
        .path(format!("{PREFIX}{name}{SUFFIX}"))
        .w(px(width))
        .h(px(height))
        .flex_shrink_0()
        .text_color(color)
}
