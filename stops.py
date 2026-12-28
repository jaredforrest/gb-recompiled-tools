"""Pack two equivalent generated return tests into a single load.

Run only on a fresh, private copy of the runtime. Rebuild all consumers.
"""
from pathlib import Path
import re
import sys
from fusion import END


def pack(source):
    pattern = r'    uint8_t stopped;[^\n]*\n(    uint8_t stop_mode_active;[^\n]*\n    uint8_t halt_bug;[^\n]*\n)    uint8_t single_step_mode;[^\n]*\n'
    replacement = r"""    union {
        struct { uint8_t stopped, single_step_mode; };
        uint16_t stop_or_step;
    };
\1"""
    source, count = re.subn(pattern, replacement, source)
    if count != 1:
        raise ValueError('expected original runtime control fields')
    return source


def run(root):
    h = root / 'runtime/include/gbrt.h'
    src = pack(h.read_text())
    pos = src.index('static inline void gbrt_note_generated_direct_transition(')
    h.write_text(src[:pos] + """static inline bool gb_stop_or_step(GBContext *ctx) {
#ifdef GBRT_ENABLE_PERFORMANCE_COUNTERS
    return gbrt_generated_safepoint(ctx) || ctx->single_step_mode;
#else
    return ctx->stop_or_step != 0;
#endif
}

""" + src[pos:])
    count = 0
    for path in sorted(root.glob('cart_funcs_*.c')):
        code = path.read_text()
        count += code.count(END)
        path.write_text(code.replace(END, '    if (gb_stop_or_step(ctx)) return;\n'))
    print('Paired returns', count)


if __name__ == '__main__':
    run(Path(sys.argv[1]))
