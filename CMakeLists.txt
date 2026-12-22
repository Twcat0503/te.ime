# Linux build: Rust core (via Corrosion) + IBus / Fcitx5 frontends, packaged as .deb by CPack.
# macOS uses frontends/macos/build.sh (SwiftPM) instead.
cmake_minimum_required(VERSION 3.22)

# Cargo.toml's workspace version is the only version number (docs/adr/0016-beta-release-packaging.md).
file(STRINGS Cargo.toml TEIME_VERSION_LINE REGEX "^version = \"[^\"]+\"$" LIMIT_COUNT 1)
string(REGEX REPLACE "^version = \"([^\"]+)\"$" "\\1" TEIME_VERSION "${TEIME_VERSION_LINE}")
string(REGEX MATCH "^[0-9]+\\.[0-9]+\\.[0-9]+" TEIME_VERSION_NUMBER "${TEIME_VERSION}")
if(NOT TEIME_VERSION_NUMBER)
    message(FATAL_ERROR "no workspace version in Cargo.toml")
endif()

project(teime VERSION ${TEIME_VERSION_NUMBER} LANGUAGES C CXX)

option(TEIME_BUILD_IBUS "Build the IBus frontend" ON)
option(TEIME_BUILD_FCITX5 "Build the Fcitx5 frontend" ON)
set(TEIME_LICENSE "Apache-2.0" CACHE STRING "License string reported to input method frameworks")

set(CMAKE_C_STANDARD 11)
set(CMAKE_C_STANDARD_REQUIRED ON)
set(CMAKE_CXX_STANDARD 17)
set(CMAKE_CXX_STANDARD_REQUIRED ON)
include(GNUInstallDirs)
enable_testing()

# The settings program, installed by each package under its own name
# (docs/adr/0030-linux-settings-window.md); the frontends start it from their menus.
set(TEIME_IBUS_SETUP ${CMAKE_INSTALL_FULL_LIBEXECDIR}/ibus-setup-teime)
set(TEIME_FCITX5_SETTINGS ${CMAKE_INSTALL_FULL_LIBEXECDIR}/te-ime-fcitx5-settings)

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
corrosion_import_crate(MANIFEST_PATH Cargo.toml CRATES te-plugin CRATE_TYPES bin)

add_library(teime_core INTERFACE)
target_link_libraries(teime_core INTERFACE te_ime)
target_include_directories(teime_core INTERFACE ${CMAKE_CURRENT_SOURCE_DIR}/core/te-capi/include)

# Both frontends embed a dictionary derived from McBopomofo data (MIT) and a word list from
# SCOWLv2, so their notices and licenses go with each package (ADR-0013, ADR-0019), at the
# paths NOTICE refers to. Each package has
# its own directory, so the two can be installed side by side.
function(teime_install_licenses component)
    set(docdir ${CMAKE_INSTALL_DATADIR}/doc/te-ime-${component})
    install(FILES ${PROJECT_SOURCE_DIR}/LICENSE ${PROJECT_SOURCE_DIR}/NOTICE
        DESTINATION ${docdir} COMPONENT ${component})
    install(FILES ${PROJECT_SOURCE_DIR}/data/mcbopomofo/LICENSE.txt
        DESTINATION ${docdir}/data/mcbopomofo COMPONENT ${component})
    install(FILES ${PROJECT_SOURCE_DIR}/data/scowl/Copyright
        DESTINATION ${docdir}/data/scowl COMPONENT ${component})
    install(FILES ${PROJECT_SOURCE_DIR}/data/bigram/LICENSE.txt
        DESTINATION ${docdir}/data/bigram COMPONENT ${component})
endfunction()

# Turns X keysyms into core key events for every Linux program that reads keys.
add_subdirectory(frontends/linux/keys)

set(TEIME_COMPONENTS)
if(TEIME_BUILD_IBUS)
    add_subdirectory(frontends/ibus)
    teime_install_licenses(ibus)
    list(APPEND TEIME_COMPONENTS ibus)
endif()
if(TEIME_BUILD_FCITX5)
    add_subdirectory(frontends/fcitx5)
    teime_install_licenses(fcitx5)
    list(APPEND TEIME_COMPONENTS fcitx5)
endif()
if(TEIME_COMPONENTS)
    add_subdirectory(frontends/linux/settings)
endif()

# One .deb per frontend (scripts/linux-package.sh). A pre-release such as 0.1.0-beta.1 becomes
# 0.1.0~beta.1 so that it sorts before 0.1.0; file names keep the '-', which release hosts
# do not rewrite.
string(REPLACE "-" "~" TEIME_DEB_VERSION "${TEIME_VERSION}")
find_program(TEIME_DPKG dpkg)
if(TEIME_DPKG)
    execute_process(COMMAND ${TEIME_DPKG} --print-architecture
        OUTPUT_VARIABLE TEIME_DEB_ARCH OUTPUT_STRIP_TRAILING_WHITESPACE)
else()
    set(TEIME_DEB_ARCH unknown)
endif()

set(CPACK_PACKAGE_NAME te-ime)
set(CPACK_PACKAGE_VENDOR "te.ime contributors")
set(CPACK_PACKAGE_VERSION ${TEIME_DEB_VERSION})
set(CPACK_PACKAGE_DESCRIPTION_SUMMARY "Zhuyin and English input method")
set(CPACK_PACKAGE_HOMEPAGE_URL https://github.com/Twcat0503/te.ime)
set(CPACK_COMPONENTS_ALL ${TEIME_COMPONENTS})
set(CPACK_DEB_COMPONENT_INSTALL ON)
set(CPACK_DEBIAN_PACKAGE_MAINTAINER "te.ime contributors <https://github.com/Twcat0503/te.ime/issues>")
set(CPACK_DEBIAN_PACKAGE_SECTION utils)
set(CPACK_DEBIAN_PACKAGE_PRIORITY optional)
set(CPACK_DEBIAN_PACKAGE_ARCHITECTURE ${TEIME_DEB_ARCH})
set(CPACK_DEBIAN_PACKAGE_SHLIBDEPS ON)
# The plugin catalog downloads with curl; typing works without it.
set(CPACK_DEBIAN_PACKAGE_RECOMMENDS curl)

set(CPACK_COMPONENT_IBUS_DESCRIPTION "te.ime Zhuyin and English input method for IBus\n The IBus engine of te.ime, with its built-in dictionary.")
set(CPACK_DEBIAN_IBUS_PACKAGE_NAME te-ime-ibus)
set(CPACK_DEBIAN_IBUS_PACKAGE_DEPENDS "ibus (>= 1.5.29)")
set(CPACK_DEBIAN_IBUS_FILE_NAME te-ime-ibus_${TEIME_VERSION}_${TEIME_DEB_ARCH}.deb)

set(CPACK_COMPONENT_FCITX5_DESCRIPTION "te.ime Zhuyin and English input method for Fcitx5\n The Fcitx5 addon of te.ime, with its built-in dictionary.")
set(CPACK_DEBIAN_FCITX5_PACKAGE_NAME te-ime-fcitx5)
set(CPACK_DEBIAN_FCITX5_PACKAGE_DEPENDS "fcitx5 (>= 5.1.7)")
set(CPACK_DEBIAN_FCITX5_FILE_NAME te-ime-fcitx5_${TEIME_VERSION}_${TEIME_DEB_ARCH}.deb)

include(CPack)
