// Static discovery and bounded recovery of untaken SM83 branch arms.
#include "recompiler/analyzer.h"
#include <algorithm>
#include <charconv>
#include <filesystem>
#include <fstream>
#include <iostream>
#include <map>
#include <set>
#include <tuple>

namespace fs = std::filesystem;
using namespace gbrecomp;
using Bytes = std::vector<uint8_t>;
constexpr size_t page = 0x4000;

static uint16_t pc(size_t i) { return i < page ? i : page + i % page; }
static bool fits(size_t i, const Instruction& ins) {
    return ins.type != InstructionType::INVALID && ins.length > 0 &&
           i % page + ins.length <= page;
}
static std::ofstream output(const fs::path& file) {
    std::ofstream f;
    f.exceptions(std::ios::badbit | std::ios::failbit);
    f.open(file, std::ios::binary);
    return f;
}
static Bytes load_map(const fs::path& file, size_t n) {
    Bytes b(n);
    std::ifstream f(file, std::ios::binary);
    if (!f.read(reinterpret_cast<char*>(b.data()), n) || f.peek()!=EOF ||
        std::any_of(b.begin(),b.end(),[](auto x){return x!=0 && x!=1 && x!=3;}))
        throw std::runtime_error("Expected one 0, 1 or 3 per physical ROM byte");
    return b;
}

struct Arm {
    size_t start, end, source;
    std::vector<size_t> ops;
};

// The pinned decoder leaves memory flags unset. Classify explicit data
// accesses here, excluding implicit stack effects of calls and returns.
static const char* access_kind(const Instruction& op) {
    auto x=op.opcode;
    if (x==0xcb && (op.cb_opcode&7)==6)
        return (op.cb_opcode>>6)==1 ? "load" : "store";
    if (x==0x76) return "other";
    if ((x&0xf8)==0x70 || (x&0xcf)==0xc5) return "store";
    if ((x>=0x40 && x<0xc0 && (x&7)==6) || (x&0xcf)==0xc1) return "load";
    switch (x) {
    case 0x02: case 0x08: case 0x12: case 0x22: case 0x32:
    case 0x34: case 0x35: case 0x36: case 0xe0: case 0xe2: case 0xea:
        return "store";
    case 0x0a: case 0x1a: case 0x2a: case 0x3a: case 0xf0: case 0xf2: case 0xfa:
        return "load";
    default: return "other";
    }
}

// Follow only a straight path to an observed instruction in the same
// mapping window. A store ends discovery since it may change the mapping.
static std::vector<Arm> discover(const ROM& rom, const Bytes& trace, Bytes& busy) {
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
        int target;
        switch (ins.opcode) {
        case 0x20: case 0x28: case 0x30: case 0x38:
            target=int(pc(i))+2+ins.offset; break;
        case 0xc2: case 0xca: case 0xd2: case 0xda:
            target=ins.imm16; break;
        default: continue;
        }
        int lo=pc(i)<page ? 0 : int(page);
        if (target<lo || target>=lo+int(page)) continue;
        size_t dest=i-i%page+size_t(target-lo), next=i+ins.length;
        if (next/page!=i/page || bool(trace[next])==bool(trace[dest])) continue;
        size_t j=trace[next]?dest:next;
        Arm arm{j,0,i,{}};
        while (j/page==i/page && !busy[j] && arm.ops.size()<8) {
            auto op=at(j);
            if (!fits(j,op) || op.is_terminator || op.is_call || op.is_return ||
                op.is_jump || op.opcode==0x76 || op.opcode==0x10 ||
                op.opcode==0xfb || op.opcode==0xf3) break;
            if (std::any_of(busy.begin()+j,busy.begin()+j+op.length,[](auto x){return x;})) break;
            arm.ops.push_back(j);
            j+=op.length;
            if (std::string_view(access_kind(op))=="store") break;
        }
        if (j/page==i/page && trace[j] && !arm.ops.empty()) {
            arm.end=j;
            arms.push_back(arm);
        }
    }
    std::sort(arms.begin(),arms.end(),[](const Arm& a,const Arm& b){
        return std::tuple(a.ops.size(),a.start,a.source)<std::tuple(b.ops.size(),b.start,b.source);
    });
    return arms;
}

int main(int argc,char** argv) try {
    if (argc!=3 && argc!=5)
        throw std::runtime_error("Usage: gbscan ROM NEW_DIRECTORY [PC_MAP MAX_ADDED_INSTRUCTIONS]");
    size_t budget=0;
    if (argc==5) {
        std::string_view n=argv[4];
        auto [p,e]=std::from_chars(n.begin(),n.end(),budget);
        if (e!=std::errc{} || p!=n.end()) throw std::runtime_error("Bad budget");
    }
    auto input=ROM::load(argv[1]);
    if (!input || input->size()<2*page || input->size()%page || input->size()>512*page)
        throw std::runtime_error("Expected 2..512 complete banks");
    const auto& rom=*input;
    size_t n=rom.size();
    Bytes observed=argc==5?load_map(argv[3],n):Bytes(n);
    fs::path dir=argv[2];
    if (!fs::create_directory(dir)) throw std::runtime_error("Use a fresh output directory");
    AnalyzerOptions options;
    options.add_builtin_rom_annotations=false;
    Bytes direct(n);
    options.analyze_all_banks=false;
    options.aggressive_scan=false;
    for (auto reachable=analyze(rom,options); const auto& op:reachable.instructions)
        if (op.address<0x8000 && size_t(op.bank)<n/page && fits(op.bank*page+op.address%page,op))
            direct[op.bank*page+op.address%page]=1;
    options.analyze_all_banks=true;
    options.aggressive_scan=true;
    auto result=analyze(rom,options);
    Bytes candidates(n),busy(n),selected=observed;
    auto sites=output(dir/"sites.csv");
    sites<<"bank,pc,length,cycles,branch_cycles,kind,observed,entry_driven\n";
    for (const auto& op:result.instructions) {
        if (op.address>=0x8000 || size_t(op.bank)>=n/page) continue;
        size_t i=op.bank*page+op.address%page;
        if (!fits(i,op)) continue;
        candidates[i]=1;
        auto kind=op.opcode==0xe9?"indirect":op.is_call?"call":op.is_return?"return":
                  op.is_jump?"branch":access_kind(op);
        sites<<op.bank<<','<<op.address<<','<<+op.length<<','<<+op.cycles<<','
             <<+op.cycles_branch<<','<<kind<<','<<bool(observed[i])<<","<<+direct[i]<<'\n';
    }
    auto issues=output(dir/"diagnostics.csv");
    issues<<"bank,pc,kind,status\n";
    for (auto& [id,d]:result.analysis_diagnostics)
        issues<<d.bank<<','<<d.address<<','<<d.kind<<','<<d.status<<'\n';
    auto arms=output(dir/"arms.csv");
    arms<<"bank,source,first,rejoin,instructions,selected\n";
    size_t added=0;
    for (auto& arm:discover(rom,observed,busy)) {
        bool take=arm.ops.size()<=budget-added &&
            std::none_of(busy.begin()+arm.start,busy.begin()+arm.end,[](auto x){return x;});
        arms<<arm.start/page<<','<<pc(arm.source)<<','<<pc(arm.start)<<','
            <<pc(arm.end)<<','<<arm.ops.size()<<','<<take<<'\n';
        if (!take) continue;
        for (size_t i:arm.ops) selected[i]=1;
        selected[arm.start]=3;
        std::fill(busy.begin()+arm.start,busy.begin()+arm.end,1);
        added+=arm.ops.size();
    }
    auto banks=output(dir/"banks.csv");
    banks<<"bank,candidates,observed,intersection,added,entry_driven\n";
    size_t statics=0,seen=0,overlap=0;
    for (size_t bank=0;bank<n/page;++bank) {
        unsigned s=0,t=0,both=0,extra=0,entry=0;
        for (size_t i=bank*page;i<(bank+1)*page;++i) {
            entry+=direct[i]; s+=candidates[i]; t+=bool(observed[i]);
            both+=observed[i] && candidates[i]; extra+=selected[i] && !observed[i];
        }
        banks<<bank<<','<<s<<','<<t<<','<<both<<','<<extra<<","<<entry<<'\n';
        statics+=s; seen+=t; overlap+=both;
    }
    output(dir/"candidates.map").write(reinterpret_cast<const char*>(candidates.data()),n);
    if (argc==5) {
        auto entries=output(dir/"entries.txt");
        for (size_t i=0;i<n;i++) if (selected[i]==3)
            entries<<std::dec<<i/page<<':'<<std::hex<<pc(i)<<'\n';
        output(dir/"pcs").write(reinterpret_cast<const char*>(selected.data()),n);
    }
    std::cout<<std::dec<<"banks="<<n/page<<" static="<<statics<<" observed="<<seen
             <<" overlap="<<overlap<<" added="<<added<<'\n';
} catch (const std::exception& e) {
    std::cerr<<e.what()<<'\n';
    return 1;
}
