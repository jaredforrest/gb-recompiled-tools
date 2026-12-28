// Single-step both engines, with deterministic inputs and continuous device clocks.
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include "cart.h"
#include "ppu.h"
#include "audio.h"

void gbrt_port_detach(GBContext *ctx) { if (ctx->port_state) abort(); }
uint8_t g_joypad_buttons=255, g_joypad_dpad=255;
static uint32_t seed=187;
static unsigned sample(void) {
    seed=1664525u*seed+1013904223u;
    return seed>>16;
}
#define CHECK(expr) do { if (!(expr)) { fprintf(stderr,"trial %d PC %04x: %s\n",i,start,#expr); return 1; } } while (0)
#define SAME(field) CHECK(a->field==b->field)
static void prepare_trial(GBContext *a, GBContext *b, unsigned bank, unsigned start) {
    a->rom_bank=b->rom_bank=a->rom_bank_low=b->rom_bank_low=bank?bank:1;
    a->pc=b->pc=start;
    a->sp=b->sp=0xdff0;
    a->ime=b->ime=0;
    a->a=b->a=sample();
    a->bc=b->bc=sample();
    a->de=b->de=sample();
    a->hl=b->hl=0xc000+(sample()&8191);
    a->f=b->f=sample()&0xf0;
    gb_unpack_flags(a);
    gb_unpack_flags(b);
}

static int compare_steps(GBContext *a, GBContext *b, int i, unsigned start,
                         unsigned join, unsigned length, unsigned *steps) {
    for (unsigned k=0;k<length && a->pc!=join;k++) {
        ++*steps;
        uint64_t before=a->total_interpreter_cycles;
        unsigned ticks=gb_debug_step(a,GB_EXECUTION_GENERATED);
        CHECK(ticks && ticks==gb_debug_step(b,GB_EXECUTION_INTERPRETER));
        CHECK(!a->used_dispatch_fallback && before==a->total_interpreter_cycles);
        gbrt_audio_sync(a);
        gbrt_audio_sync(b);
        SAME(pc); SAME(sp); SAME(a); SAME(bc); SAME(de); SAME(hl);
        SAME(f_z); SAME(f_n); SAME(f_h); SAME(f_c); SAME(ime);
        SAME(rom_bank); SAME(div_counter); SAME(total_cycles); SAME(cycles);
        CHECK(!memcmp(a->io,b->io,129));
        CHECK(!memcmp(a->wram,b->wram,8192));
        CHECK(!memcmp(a->vram,b->vram,8192));
        CHECK(!memcmp(a->ppu,b->ppu,sizeof(GBPPU)));
        CHECK(a->apu && b->apu && !memcmp(a->apu,b->apu,gb_audio_state_size()));
    }
    return 0;
}

static int valid_arm(unsigned bank, unsigned count, unsigned first, unsigned join) {
    return bank<=255 && count>=1 && count<=8 && first<join && join<0x8000;
}

int main(int argc, char **argv) {
    int branches=argc==3 && !strcmp(argv[2],"branches");
    if (argc!=2 && !branches) return 2;
    FILE *file=fopen(argv[1],"r");
    char line[256];
    if (!file || !fgets(line,sizeof line,file)) return 2;
    unsigned bank,source,first,join,count,selected,arms=0,steps=0;
    GBConfig cfg=*cart_default_config();
    cfg.model=GB_MODEL_DMG;
    cfg.enable_audio=true;
    GBContext *a=gb_context_create(&cfg), *b=gb_context_create(&cfg);
    if (!a || !b) return 2;
    cart_init(a);
    cart_init(b);
    while (fgets(line,sizeof line,file)) {
        if (sscanf(line,"%u,%u,%u,%u,%u,%u",&bank,&source,&first,&join,&count,&selected)!=6)
            return 2;
        if (!selected) continue;
        if (!valid_arm(bank, count, first, join)) return 2;
        ++arms;
        for (int i=0;i<1024;i++) {
            unsigned start=branches?source:first;
            prepare_trial(a, b, bank, start);
            if (compare_steps(a, b, i, start, join, count+branches, &steps)) return 1;
            CHECK(a->pc==join);
        }
    }
    gb_context_destroy(a);
    gb_context_destroy(b);
    fclose(file);
    if (!arms) return 2;
    printf("%u arms, %u trials, %u steps passed\n",arms,arms*1024,steps);
}
