#[derive(Copy, Clone)]
struct TransferLayout {
    surface: Surface,
    k: *const LineKey,
    base: u32,
    skip: u32,
    cut: u32,
    first: u32,
    bg_words: u32,
}
unsafe fn render_transfer<const TIMING: bool, const PIXELS: bool>(
    surface: Surface,
    p: *mut GBPPU,
    ctx: *const GBContext,
    k: *const LineKey,
    left: u32,
    right: u32,
) {
    let (cut, first, penalty) = window_cut(k);
    let mut dots = if TIMING {
        160 + u32::from((*p).draw_startup) + penalty
    } else {
        0
    };
    let base: u32 = (surface.ly as i32 * 160) as u32;
    let skip: u32 = ((*k).scx as i32 & 7) as u32;
    let bg_words: u32 = if cut != 0 {
        skip.wrapping_add(cut).wrapping_add(7).wrapping_div(8)
    } else {
        0
    };
    let layout = TransferLayout {
        surface,
        k,
        base,
        skip,
        cut,
        first,
        bg_words,
    };
    if PIXELS {
        blit_layout(layout, left, right);
    }
    if (*k).count != 0 {
        dots = dots.wrapping_add(transfer_sprites::<TIMING, PIXELS>(p, ctx, layout));
    }
    if !TIMING {
        return;
    }
    (*p).window_rendered_line = cut < 160;
    (*p).window_active_line = (*p).window_rendered_line;
    if cut < 160 {
        (*p).window_triggered = true;
    }
    (*p).window_pixel_x = first.wrapping_add(160).wrapping_sub(cut) as u8;
    (*p).draw_startup = 0;
    (*p).draw_x = 160;
    (*p).mode_cycles = dots as u32;
}

#[inline(always)]
unsafe fn blit_layout(layout: TransferLayout, left: u32, right: u32) {
    let TransferLayout {
        surface,
        k,
        base,
        skip,
        cut,
        first,
        bg_words,
    } = layout;
    blit_tiles(
        surface,
        &raw const (*k).data as *const u16,
        base,
        skip,
        cut,
        left,
        right,
    );
    blit_tiles(
        surface,
        (&raw const (*k).data as *const u16).offset(bg_words as isize),
        base.wrapping_add(cut),
        first,
        160u32.wrapping_sub(cut),
        0,
        160,
    );
}

#[inline(always)]
unsafe fn window_cut(k: *const LineKey) -> (u32, u32, u32) {
    if (*k).lcdc as i32 & (0x20 | 0x1) == 0x20 | 0x1
        && (*k).wy_trigger as i32 != 0
        && (*k).wx as i32 <= 166
    {
        let wx = u32::from((*k).wx);
        let penalty = if wx == 0 && (*k).scx & 7 != 0 { 5 } else { 6 };
        (wx.saturating_sub(7), 7u32.saturating_sub(wx), penalty)
    } else {
        (160, 0, 0)
    }
}

#[inline(always)]
unsafe fn sprite_order(k: *const LineKey) -> [u8; 10] {
    let mut order: [u8; 10] = [0; 10];
    let mut i: u32 = 0;
    while i < (*k).count as u32 {
        let mut j: u32 = i;
        while j != 0
            && (*k).obj[order[j.wrapping_sub(1) as usize] as usize][0] as i32
                > (*k).obj[i as usize][0] as i32
        {
            order[j as usize] = order[j.wrapping_sub(1) as usize];
            j = j.wrapping_sub(1);
        }
        order[j as usize] = i as u8;
        i = i.wrapping_add(1);
    }
    order
}

#[inline(always)]
unsafe fn transfer_sprites<const TIMING: bool, const PIXELS: bool>(
    p: *mut GBPPU,
    ctx: *const GBContext,
    layout: TransferLayout,
) -> u32 {
    let k = layout.k;
    let order = sprite_order(k);
    let mut dots = 0u32;
    let mut occupied: u32 = 0;
    let mut prev: u32 = 0;
    let mut i_0: u32 = 0;
    while i_0 < (*k).count as u32 {
        let ordered_sprite: u32 = u32::from(order[i_0 as usize]);
        let s: *const u8 = &raw const *(&raw const (*k).obj as *const [u8; 4])
            .offset(ordered_sprite as isize) as *const u8;
        let right_0: u32 = *s.add(0) as u32;
        let left_0: i32 = right_0 as i32 - 8;
        let trigger: u32 = (if left_0 < 0 { 0 } else { left_0 }) as u32;
        if trigger >= 160 {
            break;
        }
        if TIMING {
            dots = dots.wrapping_add(sprite_dots(p, ctx, layout, trigger, i_0, ordered_sprite));
        }
        if PIXELS && !((*k).lcdc as i32 & 0x2 == 0 || *s.add(2) as i32 | *s.add(3) as i32 == 0) {
            let delta: u32 = right_0.wrapping_sub(prev);
            occupied = if delta >= 8 { 0 } else { occupied >> delta };
            prev = right_0;
            occupied = paint_sprite(layout, s, left_0, right_0, occupied);
        }
        i_0 = i_0.wrapping_add(1);
    }
    dots
}

#[inline(always)]
unsafe fn sprite_dots(
    p: *mut GBPPU,
    ctx: *const GBContext,
    layout: TransferLayout,
    trigger: u32,
    i_0: u32,
    ordered_sprite: u32,
) -> u32 {
    let TransferLayout { k, cut, first, .. } = layout;
    let mut dots = 0u32;
    if trigger == 0 {
        if i_0 == 0 {
            (*p).draw_x = 0;
            (*p).window_active_line = cut == 0;
            (*p).window_pixel_x = (if cut == 0 { first } else { 0 }) as u8;
            dots = dots.wrapping_add(ppu_begin_object_fetches(p, ctx));
        }
    } else {
        (*p).fetched_sprite_mask = ((*p).fetched_sprite_mask as u32 | (1) << ordered_sprite) as u16;
        if (*k).lcdc as i32 & 0x2 != 0 {
            let sx: u32 = if trigger < cut {
                trigger.wrapping_add((*k).scx as u32) & 255
            } else {
                first.wrapping_add(trigger).wrapping_sub(cut)
            };
            let tile: u32 = sx >> 3 | (if trigger < cut { 0 } else { 32 }) as u32;
            let bit: u64 = (1) << tile;
            if (*p).considered_bg_tiles & bit == 0 {
                let fine: u32 = sx & 7;
                if fine < 5 {
                    dots = dots.wrapping_add(5u32.wrapping_sub(fine));
                }
                (*p).considered_bg_tiles |= bit;
            }
            dots = dots.wrapping_add(6);
        }
    }
    dots
}
