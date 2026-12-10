//! Monokai theme: the default palette for cb (Copilot Build).
//!
//! Classic Monokai colors in RGB; [`Theme::quantized`] downgrades them on terminals without truecolor.

use ratatui::style::{Color, Modifier};

use super::tokyonight::Theme;

const fn rgb(r: u8, g: u8, b: u8) -> Color {
    Color::Rgb(r, g, b)
}

#[allow(dead_code)]
mod palette {
    use super::*;

    pub const BG: Color = rgb(39, 40, 34); // #272822
    pub const BG_DARK: Color = rgb(30, 31, 28); // #1e1f1c
    pub const BG_LIGHT: Color = rgb(62, 61, 50); // #3e3d32, line highlight
    pub const BG_HOVER: Color = rgb(52, 53, 46); // #34352e
    pub const SELECTION: Color = rgb(73, 72, 62); // #49483e
    pub const FG: Color = rgb(248, 248, 242); // #f8f8f2
    pub const FG_DIM: Color = rgb(207, 207, 194); // #cfcfc2
    pub const COMMENT: Color = rgb(117, 113, 94); // #75715e
    pub const GUTTER: Color = rgb(90, 89, 77); // #5a594d
    pub const BRIGHT_GRAY: Color = rgb(144, 144, 138); // #90908a

    pub const PINK: Color = rgb(249, 38, 114); // #f92672
    pub const ORANGE: Color = rgb(253, 151, 31); // #fd971f
    pub const YELLOW: Color = rgb(230, 219, 116); // #e6db74
    pub const GREEN: Color = rgb(166, 226, 46); // #a6e22e
    pub const BLUE: Color = rgb(102, 217, 239); // #66d9ef
    pub const PURPLE: Color = rgb(174, 129, 255); // #ae81ff

    pub const RED_DARK: Color = rgb(78, 18, 38); // #4e1226
    pub const GREEN_DARK: Color = rgb(44, 66, 12); // #2c420c
}
use palette::*;

impl Theme {
    pub const fn monokai() -> Self {
        Self {
            bg_base: BG,
            bg_light: BG_LIGHT,
            bg_dark: BG_DARK,
            bg_highlight: BG_LIGHT,
            bg_hover: BG_HOVER,
            bg_terminal: BG_DARK,

            accent_user: ORANGE,
            accent_assistant: GREEN,
            accent_thinking: PURPLE,
            accent_tool: BRIGHT_GRAY,
            accent_system: BLUE,
            accent_error: PINK,
            accent_success: GREEN,
            accent_running: PINK,
            accent_skill: BLUE,

            text_primary: FG,
            text_secondary: FG_DIM,

            gray_dim: GUTTER,
            gray: COMMENT,
            gray_bright: BRIGHT_GRAY,

            command: YELLOW,
            path: ORANGE,
            running: BLUE,
            warning: YELLOW,

            fuzzy_accent: PINK,

            accent_plan: YELLOW,
            accent_verify: PURPLE,
            accent_remember: GREEN,

            selection_border: SELECTION,
            prompt_border: GUTTER,
            prompt_border_active: PINK,
            hover_border: BG_LIGHT,

            accent_model: BLUE,

            scrollbar_bg: BG_DARK,
            scrollbar_fg: SELECTION,

            diff_delete_bg: RED_DARK,
            diff_delete_fg: PINK,
            diff_insert_bg: GREEN_DARK,
            diff_insert_fg: GREEN,
            diff_equal_fg: COMMENT,
            diff_gutter_fg: COMMENT,

            bg_visual: SELECTION,

            paste_bg: BG_DARK,
            paste_fg: FG_DIM,
            paste_dim: GUTTER,

            md_heading_h1: PINK,
            md_heading_h1_mod: Modifier::BOLD,
            md_heading_h2: GREEN,
            md_heading_h2_mod: Modifier::BOLD,
            md_heading_h3: ORANGE,
            md_heading_h3_mod: Modifier::BOLD,
            md_heading_h4: BLUE,
            md_heading_h4_mod: Modifier::BOLD,
            md_heading_h5: PURPLE,
            md_heading_h5_mod: Modifier::BOLD,
            md_heading_h6: COMMENT,
            md_heading_h6_mod: Modifier::empty(),
            md_code: YELLOW,
            md_task_checked: GREEN,
            md_task_unchecked: FG_DIM,
            md_muted: COMMENT,
            md_code_bg: BG_DARK,
            md_text: FG,
            link_fg: BLUE,
        }
    }
}
