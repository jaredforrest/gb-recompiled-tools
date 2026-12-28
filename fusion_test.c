// Compare generated fast blocks against interpreter steps. Reservation is
// mocked here. The target integration must independently check event windows.
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include "cart_internal.h"
#include "ppu.h"
#include "audio.h"
typedef struct {
    unsigned bank, start, length;
    int (*execute)(GBContext *);
} Group;
#include "groups.h"

uint8_t g_joypad_buttons=255, g_joypad_dpad=255;
void gbrt_port_detach(GBContext *ctx) { if (ctx->port_state) abort(); }
static unsigned allowance, reserved;
int gb_fuse_reserve(GBContext *ctx, unsigned ticks) {
    (void)ctx;
    if (ticks>=allowance) return 0;
    reserved=ticks;
    return 1;
}
static unsigned seed=241;
static unsigned sample(void) {
    seed=1664525u*seed+1013904223u;
    return seed>>16;
}
#define CHECK(x) do { if (!(x)) { fprintf(stderr,"group %u trial %u: %s\n",g,i,#x); return 1; } } while (0)
#define SAME(x) CHECK(a->x==b->x)
static void prepare_trial(GBContext *a, GBContext *b, Group t, unsigned i) {
    a->rom_bank=b->rom_bank=a->rom_bank_low=b->rom_bank_low=t.bank?t.bank:1;
    a->pc=b->pc=t.start;
    a->ime=b->ime=0;
    a->a=b->a=sample();
    unsigned mask=i%3?8191:65535;
    unsigned base=i%3?0xc000:0;
    a->bc=b->bc=base+(sample()&mask);
    a->de=b->de=base+(sample()&mask);
    a->hl=b->hl=base+(sample()&mask);
    a->f=b->f=sample()&0xf0;
    gb_unpack_flags(a);
    gb_unpack_flags(b);
    if (i%16==0) {
        for (unsigned j=0;j<8192;j++) a->wram[j]=b->wram[j]=sample();
        for (unsigned j=0;j<127;j++) a->hram[j]=b->hram[j]=sample();
    }
    unsigned offset=sample()&8191;
    a->wram[offset]=b->wram[offset]=sample();
    offset=sample()%127;
    a->hram[offset]=b->hram[offset]=sample();
}

static int compare_state(GBContext *a, GBContext *b, unsigned g, unsigned i) {
    a->single_step_mode=0;
    gbrt_audio_sync(a);
    gbrt_audio_sync(b);
    SAME(a); SAME(bc); SAME(de); SAME(hl); SAME(pc); SAME(sp);
    SAME(f_z); SAME(f_n); SAME(f_h); SAME(f_c); SAME(ime);
    SAME(rom_bank); SAME(div_counter); SAME(total_cycles); SAME(cycles);
    CHECK(!memcmp(a->io,b->io,129));
    CHECK(!memcmp(a->hram,b->hram,127));
    CHECK(!memcmp(a->wram,b->wram,8192));
    CHECK(!memcmp(a->vram,b->vram,8192));
    CHECK(!memcmp(a->ppu,b->ppu,sizeof(GBPPU)));
    CHECK(!memcmp(a->apu,b->apu,gb_audio_state_size()));
    return 0;
}

int main(void) {
    GBConfig cfg=*cart_default_config();
    cfg.model=GB_MODEL_DMG;
    cfg.enable_audio=true;
    GBContext *a=gb_context_create(&cfg), *b=gb_context_create(&cfg);
    if (!a || !b || !sizeof groups) return 2;
    cart_init(a);
    cart_init(b);
    unsigned done=0, declined=0, exercised=0;
    for (unsigned g=0;g<sizeof groups/sizeof *groups;g++) {
        Group t=groups[g];
        unsigned before=done;
        for (unsigned i=0;i<1024;i++) {
            prepare_trial(a, b, t, i);
            reserved=0;
            allowance=i%7?256:0;
            a->single_step_mode=i%19==0;
            if (t.execute(a)) {
                CHECK(reserved && !a->single_step_mode && allowance);
                gb_tick(a,reserved);
                unsigned elapsed=0;
                for (unsigned j=0;j<t.length;j++)
                    elapsed+=gb_debug_step(b,GB_EXECUTION_INTERPRETER);
                CHECK(reserved==elapsed);
                done++;
            } else {
                CHECK(!reserved);
                declined++;
            }
            if (compare_state(a, b, g, i)) return 1;
        }
        exercised+=done>before;
        if (done==before) fprintf(stderr,"no fast entries in group %u\n",g);
    }
    gb_context_destroy(a);
    gb_context_destroy(b);
    printf("%u/%zu groups exercised, %u fused, %u guarded exits\n",
           exercised,sizeof groups/sizeof *groups,done,declined);
    return exercised!=sizeof groups/sizeof *groups || !declined;
}
