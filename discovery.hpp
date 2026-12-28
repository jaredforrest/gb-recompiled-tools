#pragma once
#include "recompiler/analyzer.h"
#include <cstddef>
#include <cstdint>
#include <vector>

namespace scan {
using gbrecomp::ROM;
using gbrecomp::Instruction;
using gbrecomp::InstructionType;
using std::size_t;
using Bytes = std::vector<uint8_t>;
constexpr size_t page = 0x4000;

inline uint16_t pc(size_t i) { return i < page ? i : page + i % page; }
inline bool fits(size_t i, const Instruction& ins) {
    return ins.type != InstructionType::INVALID && ins.length > 0 &&
           i % page + ins.length <= page;
}
struct Arm {
    size_t start, end, source;
    std::vector<size_t> ops;
};

const char* access_kind(const Instruction& op);
std::vector<Arm> discover(const ROM& rom, const Bytes& trace, Bytes& busy);
}
