//! tddy-tui: Ratatui View layer for tddy-coder.
//!
//! Implements PresenterView for the TUI. Key mapping: KeyEvent → UserIntent.
//! View-local state: scroll, text buffers, selection cursor.

pub mod capturing_writer;
pub mod ctrl_interrupt;
pub mod event_loop;
pub mod feature_input_buffer;
mod headless_backend;
pub mod key_map;
pub mod layout;
pub mod mouse_map;
pub mod raw;
mod red_phase;
pub mod render;
pub mod status_bar_activity;
pub mod tui_view;
pub mod ui;
pub mod view_state;
pub mod virtual_tui;
mod virtual_tui_session;

pub use tddy_tui_api::api;

pub use capturing_writer::{ByteCallback, CapturingWriter};
pub use event_loop::run_event_loop;
pub use key_map::key_event_to_intent;
pub use mouse_map::{
    enter_button_rect, handle_mouse_event, right_chrome_reserve_cols, stop_button_rect,
    LayoutAreas, ENTER_BUTTON_COLS, ENTER_BUTTON_ROWS, ENTER_STRIP_MARGIN_COLS, STOP_BUTTON_COLS,
};
pub use raw::{disable_raw_mode, enable_raw_mode_keep_sig};
pub use tui_view::TuiView;
pub use view_state::ViewState;
pub use virtual_tui::{apply_event, run_virtual_tui};
pub use virtual_tui_session::{start_virtual_tui_session, PresenterVirtualTuis};
