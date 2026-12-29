# Compatibility entry point for existing CMake build directories.
cmake_minimum_required(VERSION 3.20)
project(gb_recompiled_tools LANGUAGES NONE)
find_program(CARGO cargo REQUIRED)
set(OUT "${CMAKE_CURRENT_BINARY_DIR}")
add_custom_target(rust_tools ALL
    COMMAND "${CARGO}" build --locked --target-dir "${OUT}/cargo"
    WORKING_DIRECTORY "${CMAKE_CURRENT_SOURCE_DIR}" VERBATIM)
foreach(tool IN ITEMS gbscan gbselect gbtools)
    add_custom_target(${tool} ALL
        COMMAND "${CMAKE_COMMAND}" -E copy_if_different
            "${OUT}/cargo/debug/${tool}" "${OUT}/${tool}"
        DEPENDS rust_tools VERBATIM)
endforeach()
enable_testing()
add_test(NAME differential COMMAND "${CARGO}" test --locked --test reference --target-dir "${OUT}/cargo"
         WORKING_DIRECTORY "${CMAKE_CURRENT_SOURCE_DIR}")
add_test(NAME passes COMMAND "${CARGO}" test --lib --bins --locked --target-dir "${OUT}/cargo"
         WORKING_DIRECTORY "${CMAKE_CURRENT_SOURCE_DIR}")
