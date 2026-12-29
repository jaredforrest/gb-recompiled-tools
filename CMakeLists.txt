cmake_minimum_required(VERSION 3.20)
project(gb_recompiled_tools LANGUAGES C CXX)
set(CMAKE_CXX_STANDARD 20)
set(CMAKE_CXX_STANDARD_REQUIRED ON)
set(CMAKE_C_STANDARD 11)
set(GB_SOURCE "" CACHE PATH "Local checkout of arcanite24/gb-recompiled")
if(NOT EXISTS "${GB_SOURCE}/recompiler/CMakeLists.txt")
    message(FATAL_ERROR "Pass -DGB_SOURCE=/path/to/gb-recompiled")
endif()
add_subdirectory("${GB_SOURCE}/recompiler" compiler EXCLUDE_FROM_ALL)
add_executable(gbscan scan.cpp discovery.cpp)
target_link_libraries(gbscan PRIVATE gbrecomp_core)
target_compile_options(gbscan PRIVATE -Wall -Wextra -Wpedantic)
enable_testing()
find_program(PATCH patch REQUIRED)
add_custom_command(OUTPUT filtered.cpp
    COMMAND "${PATCH}" --batch -o "${CMAKE_CURRENT_BINARY_DIR}/filtered.cpp"
        "${GB_SOURCE}/recompiler/src/analyzer.cpp" "${CMAKE_CURRENT_SOURCE_DIR}/filter.patch"
    DEPENDS filter.patch "${GB_SOURCE}/recompiler/src/analyzer.cpp" VERBATIM)
add_executable(gbselect "${GB_SOURCE}/recompiler/src/main.cpp" filtered.cpp)
target_link_libraries(gbselect PRIVATE gbrecomp_core)
target_compile_definitions(gbselect PRIVATE
    GBRECOMP_DEFAULT_RUNTIME_DIR="${GB_SOURCE}/runtime" GBRECOMP_VERSION="generic")
find_package(Python3 REQUIRED COMPONENTS Interpreter)
find_program(CARGO cargo REQUIRED)
set(TOOLS "${CMAKE_CURRENT_BINARY_DIR}/cargo/debug/gbtools")
add_custom_target(rust_tools ALL
    COMMAND "${CARGO}" build --locked --target-dir "${CMAKE_CURRENT_BINARY_DIR}/cargo"
    BYPRODUCTS "${TOOLS}" WORKING_DIRECTORY "${CMAKE_CURRENT_SOURCE_DIR}" VERBATIM)
add_test(NAME differential COMMAND "${Python3_EXECUTABLE}" "${CMAKE_CURRENT_SOURCE_DIR}/test.py"
         "$<TARGET_FILE:gbscan>" "$<TARGET_FILE:gbselect>" "${CMAKE_C_COMPILER}" "${TOOLS}")
add_test(NAME passes COMMAND "${CARGO}" test --locked --target-dir "${CMAKE_CURRENT_BINARY_DIR}/cargo"
         WORKING_DIRECTORY "${CMAKE_CURRENT_SOURCE_DIR}")
set_tests_properties(passes PROPERTIES ENVIRONMENT "CC=${CMAKE_C_COMPILER}")
