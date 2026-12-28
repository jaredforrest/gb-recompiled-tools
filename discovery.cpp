#include "discovery.hpp"
#include <algorithm>
#include <optional>
#include <string_view>
#include <tuple>

namespace scan {
using namespace gbrecomp;

// The pinned decoder leaves memory flags unset. Classify explicit data
// accesses here, excluding implicit stack effects of calls and returns.
const char* access_kind(const Instruction& op) {
    auto x=op.opcode;
    if (x==0xcb && (op.cb_opcode&7)==6)
        return (op.cb_opcode>>6)==1 ? "load" : "store";
    if (x==0x76) return "other";
    if ((x&0xf8)==0x70 || (x&0xcf)==0xc5) return "store";
    if ((x>=0x40 && x<0xc0 && (x&7)==6) || (x&0xcf)==0xc1) return "load";
    constexpr uint8_t stores[] = {
        0x02, 0x08, 0x12, 0x22, 0x32, 0x34, 0x35, 0x36, 0xe0, 0xe2, 0xea
    };
    constexpr uint8_t loads[] = {0x0a, 0x1a, 0x2a, 0x3a, 0xf0, 0xf2, 0xfa};
    if (std::ranges::find(stores,x) != std::end(stores)) return "store";
    if (std::ranges::find(loads,x) != std::end(loads)) return "load";
    return "other";
}

static std::optional<size_t> missing_successor(size_t i, const Instruction& ins,
                                               const Bytes& trace) {
    int target;
    switch (ins.opcode) {
    case 0x20: case 0x28: case 0x30: case 0x38:
        target=int(pc(i))+2+ins.offset; break;
    case 0xc2: case 0xca: case 0xd2: case 0xda:
        target=ins.imm16; break;
    default: return std::nullopt;
    }
    int lo=pc(i)<page ? 0 : int(page);
    if (target<lo || target>=lo+int(page)) return std::nullopt;
    size_t dest=i-i%page+size_t(target-lo), next=i+ins.length;
    if (next/page!=i/page || bool(trace[next])==bool(trace[dest])) return std::nullopt;
    return trace[next] ? dest : next;
}

static bool straight_line(size_t j, const Instruction& op) {
    return fits(j,op) && !op.is_terminator && !op.is_call && !op.is_return &&
           !op.is_jump && op.opcode!=0x76 && op.opcode!=0x10 &&
           op.opcode!=0xfb && op.opcode!=0xf3;
}

// Follow only a straight path to an observed instruction in the same
// mapping window. A store ends discovery since it may change the mapping.
static Arm follow(const Decoder& decode, const Bytes& busy, size_t i, size_t j) {
    Arm arm{j,0,i,{}};
    while (j/page==i/page && !busy[j] && arm.ops.size()<8) {
        auto op=decode.decode(pc(j),BankId(j/page));
        if (!straight_line(j,op)) break;
        if (std::any_of(busy.begin()+j,busy.begin()+j+op.length,[](auto x){return x;})) break;
        arm.ops.push_back(j);
        j+=op.length;
        if (std::string_view(access_kind(op))=="store") break;
    }
    arm.end=j;
    return arm;
}

std::vector<Arm> discover(const ROM& rom, const Bytes& trace, Bytes& busy) {
    Decoder decode(rom);
    auto at = [&](size_t i){return decode.decode(pc(i),BankId(i/page));};
    for (size_t i=0;i<trace.size();++i) {
        if (!trace[i]) continue;
        auto ins=at(i);
        std::fill_n(busy.begin()+i, std::min<size_t>(std::max<int>(1,ins.length),
                    page-i%page), 1);
    }
    std::vector<Arm> arms;
    for (size_t i=0;i<trace.size();++i) {
        if (!trace[i]) continue;
        auto ins=at(i);
        if (!fits(i,ins)) continue;
        auto start=missing_successor(i,ins,trace);
        if (!start) continue;
        Arm arm=follow(decode,busy,i,*start);
        if (arm.end/page==i/page && trace[arm.end] && !arm.ops.empty())
            arms.push_back(std::move(arm));
    }
    std::sort(arms.begin(),arms.end(),[](const Arm& a,const Arm& b){
        return std::tuple(a.ops.size(),a.start,a.source)<std::tuple(b.ops.size(),b.start,b.source);
    });
    return arms;
}

}
