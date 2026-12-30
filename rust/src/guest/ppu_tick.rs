// A single call may end between the internal and visible mode edges.
#[derive(Clone, Copy, PartialEq, Eq)]
enum ScanlineStep {
    Wait,
    AdvanceOam,
    FinishDraw,
}
#[no_mangle]
#[cfg_attr(target_arch = "xtensa", link_section = ".iram1")]
pub unsafe extern "C" fn ppu_tick(ppu: *mut GBPPU, ctx: *mut GBContext, mut cycles: u32) {
    gbrt_note_ppu_tick(
        ctx,
        if (*ppu).lcdc as i32 & 0x80 != 0 {
            cycles
        } else {
            0
        },
    );
    if (*ppu).lcdc as i32 & 0x80 == 0 {
        return;
    }

    prepare_tick(ppu, ctx, cycles);
    #[cfg(fused_lines)]
    if halt_line(ppu, ctx, cycles) { return; }
    while cycles > 0 {
        let phase;
        (cycles, phase) = match (*ppu).mode {
            PPU_MODE_OAM => tick_oam(ppu, ctx, cycles),
            PPU_MODE_DRAW => tick_draw(ppu, ctx, cycles),
            PPU_MODE_HBLANK => (tick_hblank(ppu, ctx, cycles), ScanlineStep::Wait),
            PPU_MODE_VBLANK => (tick_vblank(ppu, ctx, cycles), ScanlineStep::Wait),
            _ => (cycles, ScanlineStep::Wait),
        };
        if phase == ScanlineStep::FinishDraw {
            cycles = finish_draw(ppu, ctx, cycles);
        }
    }
}

#[inline(always)]
unsafe fn prepare_tick(ppu: *mut GBPPU, ctx: *mut GBContext, cycles: u32) {
    line_objects.active = cycles >= 350 && (*ctx).config.model == GB_MODEL_DMG;
    if line_objects.active {
        index_objects(ppu, ctx);
    }
    if line_owner != ppu as *const GBPPU {
        #[cfg(raster)]
        raster::finish();
        ink_refresh();
        memset(
            &raw mut clean as *mut u32 as *mut ::core::ffi::c_void,
            0,
            ::core::mem::size_of::<[u32; 5]>() as usize,
        );
        memset(
            &raw mut saved_lines as *mut LineResult as *mut ::core::ffi::c_void,
            0,
            ::core::mem::size_of::<[LineResult; 144]>() as usize,
        );
        line_owner = ppu;
    }
    if (*ppu).mode == PPU_MODE_DRAW && ((*ppu).ly as i32) < 144 {
        saved_lines[(*ppu).ly as usize].dots = 0;
    }
}

#[inline(always)]
unsafe fn tick_draw(ppu: *mut GBPPU, ctx: *mut GBContext, mut cycles: u32) -> (u32, ScanlineStep) {
    let phase;
    ink_dirty((*ppu).ly as u32);
    if (*ppu).visible_mode as i32 != PPU_MODE_DRAW as i32
        && (*ppu).mode_cycles < 3
        && (*ppu).draw_startup as i32 >= 3
        && (*ctx).ppu_trace_file.is_null()
        && (*ctx).config.model == GB_MODEL_DMG
    {
        // No pixel or fetch is observable until startup
        // completes. Preserve the visible mode transition at
        // dot three even when the CPU stops partway through.
        let step = cycles.min(u32::from((*ppu).draw_startup));
        (*ppu).draw_startup -= step as u8;
        (*ppu).mode_cycles += step;
        cycles -= step;
        if (*ppu).mode_cycles >= 3 {
            (*ppu).visible_mode = PPU_MODE_DRAW as u8;
            update_stat(ppu, ctx);
        }
        phase = ScanlineStep::Wait;
    } else {
        let run = dmg_advance(ppu, ctx, cycles as u32);
        if run != 0 {
            (*ppu).mode_cycles = ((*ppu).mode_cycles as u32).wrapping_add(run) as u32;
            cycles = (cycles as u32).wrapping_sub(run) as u32;
            phase = if (*ppu).draw_x == 160 {
                ScanlineStep::FinishDraw
            } else {
                ScanlineStep::Wait
            };
        } else {
            let previous_draw_x = (*ppu).draw_x;
            (*ppu).mode_cycles = (*ppu).mode_cycles.wrapping_add(1);
            cycles = cycles.wrapping_sub(1);
            if (*ppu).visible_mode as i32 != PPU_MODE_DRAW as i32 && (*ppu).mode_cycles >= 3 {
                (*ppu).visible_mode = PPU_MODE_DRAW as u8;
                update_stat(ppu, ctx);
            }
            let transfer_complete = ppu_draw_one_dot(ppu, ctx);
            gbrt_note_ppu_draw_dot(ctx, (*ppu).draw_x as i32 != previous_draw_x as i32);
            if !transfer_complete {
                phase = ScanlineStep::Wait;
            } else {
                phase = ScanlineStep::FinishDraw;
            }
        }
    }
    (cycles, phase)
}

#[cfg(fused_lines)]
include!("ppu_halt_line.rs");
