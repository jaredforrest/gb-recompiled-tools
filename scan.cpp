// Static discovery and bounded recovery of untaken SM83 branch arms.
#include "discovery.hpp"
#include <algorithm>
#include <charconv>
#include <filesystem>
#include <fstream>
#include <iostream>
#include <string_view>

namespace fs = std::filesystem;
using namespace gbrecomp;
using namespace scan;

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

static Bytes scan_sites(const ROM& rom, const Bytes& observed, const fs::path& dir,
                        const Bytes& direct, AnalyzerOptions options) {
    size_t n=rom.size();
    options.analyze_all_banks=true;
    options.aggressive_scan=true;
    auto result=analyze(rom,options);
    Bytes candidates(n);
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
    return candidates;
}

static size_t select_arms(const ROM& rom, const Bytes& observed, const fs::path& dir,
                          size_t budget, Bytes& selected) {
    Bytes busy(rom.size());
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
    return added;
}

static void report_banks(const Bytes& observed, const Bytes& direct, const Bytes& candidates,
                         const Bytes& selected, size_t added, const fs::path& dir, bool expand) {
    size_t n=observed.size();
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
    if (expand) {
        auto entries=output(dir/"entries.txt");
        for (size_t i=0;i<n;i++) if (selected[i]==3)
            entries<<std::dec<<i/page<<':'<<std::hex<<pc(i)<<'\n';
        output(dir/"pcs").write(reinterpret_cast<const char*>(selected.data()),n);
    }
    std::cout<<std::dec<<"banks="<<n/page<<" static="<<statics<<" observed="<<seen
             <<" overlap="<<overlap<<" added="<<added<<'\n';
}

static Bytes entry_driven(const ROM& rom, AnalyzerOptions options) {
    size_t n=rom.size();
    Bytes direct(n);
    options.analyze_all_banks=false;
    options.aggressive_scan=false;
    for (auto reachable=analyze(rom,options); const auto& op:reachable.instructions)
        if (op.address<0x8000 && size_t(op.bank)<n/page && fits(op.bank*page+op.address%page,op))
            direct[op.bank*page+op.address%page]=1;
    return direct;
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
    auto direct=entry_driven(rom,options);
    auto candidates=scan_sites(rom,observed,dir,direct,options);
    Bytes selected=observed;
    auto added=select_arms(rom,observed,dir,budget,selected);
    report_banks(observed,direct,candidates,selected,added,dir,argc==5);
} catch (const std::exception& e) {
    std::cerr<<e.what()<<'\n';
    return 1;
}
