// Capture values at the point of the PPU operation, before subsequent register changes.
pub(super) struct Scanline {
    pub(super) ly: u8,
    pub(super) mode: u8,
    pub(super) lcdc: u8,
    pub(super) stat: u8,
    pub(super) scx: u8,
    pub(super) scy: u8,
    pub(super) wx: u8,
    pub(super) wy: u8,
    pub(super) bgp: u8,
    pub(super) obp0: u8,
    pub(super) obp1: u8,
    pub(super) window_line: u8,
    pub(super) window_triggered: bool,
}

pub(super) struct RegisterWrite {
    pub(super) addr: u16,
    pub(super) old_value: u8,
    pub(super) new_value: u8,
    pub(super) ly: u8,
    pub(super) mode: u8,
}

pub(super) struct StatCheck {
    pub(super) reason: *const ::core::ffi::c_char,
    pub(super) ly: u8,
    pub(super) mode: u8,
    pub(super) stat: u8,
    pub(super) source_state_mask: u8,
    pub(super) source_enable_mask: u8,
    pub(super) active_source_mask: u8,
    pub(super) previous_line_state: StatLine,
    pub(super) current_line_state: StatLine,
}

pub(super) struct StatRequest {
    pub(super) reason: *const ::core::ffi::c_char,
    pub(super) ly: u8,
    pub(super) mode: u8,
    pub(super) stat: u8,
    pub(super) active_source_mask: u8,
    pub(super) if_before: u8,
    pub(super) if_after: u8,
}

pub(super) struct LcdTransition {
    pub(super) lcd_enabled: bool,
    pub(super) old_lcdc: u8,
    pub(super) new_lcdc: u8,
    pub(super) ly: u8,
    pub(super) mode: u8,
}
