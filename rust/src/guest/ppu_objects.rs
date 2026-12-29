unsafe extern "C" fn ppu_render_dot(ppu: *mut GBPPU, ctx: *mut GBContext) {
    let framebuffer_index: usize = ((*ppu).ly as usize)
        .wrapping_mul(160)
        .wrapping_add((*ppu).draw_x as usize);
    let cgb_mode: bool = ppu_is_cgb_mode(ctx);
    let bg: DotBackgroundPixel = ppu_fetch_background_dot(ppu, ctx);
    let obj: DotObjectPixel = ppu_fetch_object_dot(ppu, ctx);
    let mut use_object: bool = obj.present;
    if use_object as i32 != 0 && bg.raw_color as i32 != 0 {
        if cgb_mode {
            if (*ppu).lcdc as i32 & 0x1 != 0
                && (bg.priority as i32 != 0 || obj.behind_bg as i32 != 0)
            {
                use_object = false;
            }
        } else if obj.behind_bg {
            use_object = false;
        }
    }
    if use_object {
        let palette_reg: u8 = (if obj.palette as i32 != 0 {
            (*ppu).obp1 as i32
        } else {
            (*ppu).obp0 as i32
        }) as u8;
        *(&raw mut (*ppu).framebuffer)
            .cast::<u8>()
            .add(framebuffer_index as usize) = (if cgb_mode as i32 != 0 {
            obj.raw_color as i32
        } else {
            apply_palette(obj.raw_color, palette_reg) as i32
        }) as u8;
    } else {
        *(&raw mut (*ppu).framebuffer)
            .cast::<u8>()
            .add(framebuffer_index as usize) = (if cgb_mode as i32 != 0 {
            bg.raw_color as i32
        } else {
            apply_palette(bg.raw_color, (*ppu).bgp) as i32
        }) as u8;
    };
}
static mut line_objects: LineObjects = LineObjects {
    count: [0; 144],
    slot: [[0; 10]; 144],
    oam: [0; 160],
    height: 0,
    active: false,
};
// Only the tracked renderer owns all writes. For external contexts the
// caller may edit the backing buffer directly, so always compare its bytes.
static mut indexed_owner: *const GBContext = core::ptr::null();

#[inline(always)]
pub(super) unsafe fn invalidate_objects() {
    indexed_owner = core::ptr::null();
    line_objects.active = false;
}

#[inline(always)]
unsafe fn objects_match(c: *const GBContext) -> bool {
    if indexed_owner == c {
        return true;
    }
    if memcmp((*c).oam.cast(), (&raw const line_objects.oam).cast(), 160) != 0 {
        return false;
    }
    if c == tracked_video {
        indexed_owner = c;
    }
    true
}

unsafe extern "C" fn index_objects(p: *const GBPPU, c: *const GBContext) {
    let height: u32 = (if (*p).lcdc as i32 & 0x4 != 0 { 16 } else { 8 }) as u32;
    if height == line_objects.height as u32 && objects_match(c) {
        return;
    }
    indexed_owner = if c == tracked_video {
        c
    } else {
        core::ptr::null()
    };
    line_objects.height = height as u8;
    memcpy(
        &raw mut line_objects.oam as *mut u8 as *mut ::core::ffi::c_void,
        (*c).oam as *const ::core::ffi::c_void,
        160,
    );
    memset(
        &raw mut line_objects.count as *mut u8 as *mut ::core::ffi::c_void,
        0,
        ::core::mem::size_of::<[u8; 144]>() as usize,
    );
    let mut i: u32 = 0;
    while i < 40 {
        let top: i32 = *(*c).oam.offset(i.wrapping_mul(4) as isize) as i32 - 16;
        let mut end: i32 = top + height as i32;
        if end > 144 {
            end = 144;
        }
        let mut y: i32 = if top < 0 { 0 } else { top };
        while y < end {
            let count: u32 = line_objects.count[y as usize] as u32;
            if count < 10 {
                line_objects.slot[y as usize][count as usize] = i as u8;
                line_objects.count[y as usize] = count.wrapping_add(1) as u8;
            }
            y += 1;
        }
        i = i.wrapping_add(1);
    }
}
unsafe extern "C" fn ppu_select_line_sprites(ppu: *mut GBPPU, ctx: *const GBContext) {
    (*ppu).visible_sprite_count = 0;
    (*ppu).line_sprite_height = (if (*ppu).lcdc as i32 & 0x4 != 0 { 16 } else { 8 }) as u8;
    if !line_objects.active
        && (*ctx).config.model == GB_MODEL_DMG
        && line_objects.height as i32 == (*ppu).line_sprite_height as i32
        && objects_match(ctx)
    {
        line_objects.active = true;
    }
    if line_objects.active as i32 != 0 && ((*ppu).ly as i32) < 144 {
        let y: u32 = (*ppu).ly as u32;
        (*ppu).visible_sprite_count = line_objects.count[y as usize];
        let mut i: u32 = 0;
        while i < (*ppu).visible_sprite_count as u32 {
            let line_sprite_idx: u32 = u32::from(line_objects.slot[y as usize][i as usize]);
            (*ppu).visible_sprite_indices[i as usize] = line_sprite_idx as u8;
            (*ppu).visible_sprite_x[i as usize] = *(*ctx)
                .oam
                .offset(line_sprite_idx.wrapping_mul(4).wrapping_add(1) as isize);
            (*ppu).visible_sprite_y[i as usize] =
                *(*ctx).oam.offset(line_sprite_idx.wrapping_mul(4) as isize);
            i = i.wrapping_add(1);
        }
        return;
    }
    let mut index_0: u8 = 0;
    while (index_0 as i32) < 40 && ((*ppu).visible_sprite_count as i32) < 10 {
        let offset: usize = (index_0 as usize).wrapping_mul(4);
        let y_0: u8 = *(*ctx).oam.offset(offset as isize);
        let screen_y: i32 = y_0 as i32 - 16;
        if !(((*ppu).ly as i32) < screen_y
            || (*ppu).ly as i32 >= screen_y + (*ppu).line_sprite_height as i32)
        {
            let fresh2 = (*ppu).visible_sprite_count;
            (*ppu).visible_sprite_count = (*ppu).visible_sprite_count.wrapping_add(1);
            let slot: u8 = fresh2;
            (*ppu).visible_sprite_indices[slot as usize] = index_0;
            (*ppu).visible_sprite_x[slot as usize] =
                *(*ctx).oam.offset(offset.wrapping_add(1) as isize);
            (*ppu).visible_sprite_y[slot as usize] = y_0;
        }
        index_0 = index_0.wrapping_add(1);
    }
}
