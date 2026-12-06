# Linux build: Rust core (via Corrosion) + IBus / Fcitx5 frontends.
# macOS uses frontends/macos/build.sh (SwiftPM) instead.
cmake_minimum_required(VERSION 3.22)
project(teime VERSION 0.1.0 LANGUAGES C CXX)

option(TEIME_BUILD_IBUS "Build the IBus frontend" ON)
option(TEIME_BUILD_FCITX5 "Build the Fcitx5 frontend" ON)
set(TEIME_LICENSE "Apache-2.0" CACHE STRING "License string reported to input method frameworks")

set(CMAKE_C_STANDARD 11)
set(CMAKE_C_STANDARD_REQUIRED ON)
set(CMAKE_CXX_STANDARD 17)
set(CMAKE_CXX_STANDARD_REQUIRED ON)
include(GNUInstallDirs)

find_package(Corrosion 0.6 QUIET)
if(NOT Corrosion_FOUND)
    include(FetchContent)
    FetchContent_Declare(Corrosion
        GIT_REPOSITORY https://github.com/corrosion-rs/corrosion.git
        GIT_TAG v0.6.1
        GIT_SHALLOW TRUE)
    FetchContent_MakeAvailable(Corrosion)
endif()

corrosion_import_crate(MANIFEST_PATH Cargo.toml CRATES te-capi CRATE_TYPES staticlib)

add_library(teime_core INTERFACE)
target_link_libraries(teime_core INTERFACE te_ime)
target_include_directories(teime_core INTERFACE ${CMAKE_CURRENT_SOURCE_DIR}/core/te-capi/include)

# Both frontends embed a dictionary derived from McBopomofo data (MIT), so its notice and
# license are installed with them (ADR-0013), at the paths NOTICE refers to.
install(FILES LICENSE NOTICE DESTINATION ${CMAKE_INSTALL_DOCDIR})
install(FILES data/mcbopomofo/LICENSE.txt DESTINATION ${CMAKE_INSTALL_DOCDIR}/data/mcbopomofo)

if(TEIME_BUILD_IBUS)
    add_subdirectory(frontends/ibus)
endif()
if(TEIME_BUILD_FCITX5)
    add_subdirectory(frontends/fcitx5)
endif()
