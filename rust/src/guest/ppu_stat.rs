unsafe extern "C" fn update_stat(ppu: *mut GBPPU, ctx: *mut GBContext) {
    (*ppu).stat = ((*ppu).stat as i32 & !(0x3) | (*ppu).visible_mode as i32 & 0x3) as u8;
    if (*ppu).ly as i32 == (*ppu).lyc as i32 {
        (*ppu).stat = ((*ppu).stat as i32 | 0x4) as u8;
    } else {
        (*ppu).stat = ((*ppu).stat as i32 & !(0x4) as u8 as i32) as u8;
    }
    *(*ctx).io.add(0x41) = (*ppu).stat;
    *(*ctx).io.add(0x44) = (*ppu).ly;
}
unsafe extern "C" fn update_stat_deferring_lyc_rise(ppu: *mut GBPPU, ctx: *mut GBContext) {
    let previous_match: u8 = ((*ppu).stat as i32 & 0x4) as u8;
    update_stat(ppu, ctx);
    if previous_match == 0 && (*ppu).stat as i32 & 0x4 != 0 {
        (*ppu).stat = ((*ppu).stat as i32 & !(0x4) as u8 as i32) as u8;
        *(*ctx).io.add(0x41) = (*ppu).stat;
    }
}
/// The four enabled STAT sources share one interrupt line. Only its rising
/// edge requests an interrupt, even if the active source changes mid-pulse.
#[derive(Clone, Copy)]
#[repr(transparent)]
pub(super) struct StatLine(bool);

impl StatLine {
    fn from_sources(active: u8) -> Self {
        Self(active != 0)
    }

    fn rose_from(self, previous: Self) -> bool {
        self.0 && !previous.0
    }

    pub(super) fn asserted(self) -> bool {
        self.0
    }
}

#[cfg_attr(all(target_arch = "xtensa", hot_iram), link_section = ".iram1")]
unsafe extern "C" fn check_stat_interrupt(
    ppu: *mut GBPPU,
    ctx: *mut GBContext,
    reason: *const ::core::ffi::c_char,
) {
    if (*ppu).stat as i32 & 0x78 == 0 && (*ctx).ppu_trace_file.is_null() {
        (*ppu).stat_irq_state = false;
        return;
    }
    let source_state_mask = stat_sources(ppu);
    let source_enable_mask = ((*ppu).stat >> 3) & 15;
    let previous_state = StatLine((*ppu).stat_irq_state);
    let active_source_mask = source_state_mask & source_enable_mask;
    let current_state = StatLine::from_sources(active_source_mask);
    if !(*ctx).ppu_trace_file.is_null() {
        gbrt_log_stat_irq_check(
            ctx,
            StatCheck {
                reason,
                ly: (*ppu).ly,
                mode: (*ppu).mode as u8,
                stat: (*ppu).stat,
                source_state_mask,
                source_enable_mask,
                active_source_mask,
                previous_line_state: previous_state,
                current_line_state: current_state,
            },
        );
    }
    if current_state.rose_from(previous_state) {
        #[cfg(video_events)]
        if raster::PPU_OWNER {
            super::gbrt::video_events::request_stat();
            (*ppu).stat_irq_state = current_state.asserted();
            return;
        }
        let if_before: u8 = *(*ctx).io.add(0xf);
        let ref mut fresh1 = *(*ctx).io.add(0xf);
        *fresh1 = (*fresh1 as i32 | 0x2) as u8;
        if !(*ctx).ppu_trace_file.is_null() {
            gbrt_log_stat_irq_request(
                ctx,
                StatRequest {
                    reason,
                    ly: (*ppu).ly,
                    mode: (*ppu).mode as u8,
                    stat: (*ppu).stat,
                    active_source_mask,
                    if_before,
                    if_after: *(*ctx).io.add(0xf),
                },
            );
        }
    }
    (*ppu).stat_irq_state = current_state.asserted();
}

#[inline(always)]
unsafe fn stat_sources(ppu: *const GBPPU) -> u8 {
    let mut source_state_mask: u8 = 0;
    if (*ppu).stat_irq_mode as i32 == PPU_MODE_HBLANK as i32 {
        source_state_mask = (source_state_mask as i32 | 0x1) as u8;
    }
    if (*ppu).stat_irq_mode as i32 == PPU_MODE_VBLANK as i32 {
        source_state_mask = (source_state_mask as i32 | 0x2) as u8;
    }
    if (*ppu).stat_irq_mode as i32 == PPU_MODE_OAM as i32 {
        source_state_mask = (source_state_mask as i32 | 0x4) as u8;
    }
    if (*ppu).vblank_oam_irq_source {
        source_state_mask = (source_state_mask as i32 | 0x4) as u8;
    }
    if (*ppu).stat as i32 & 0x4 != 0 {
        source_state_mask = (source_state_mask as i32 | 0x8) as u8;
    }
    source_state_mask
}
