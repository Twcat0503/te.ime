find_package(PkgConfig REQUIRED)
pkg_check_modules(IBUS REQUIRED IMPORTED_TARGET ibus-1.0>=1.5.29)

add_executable(ibus-engine-teime src/main.c src/engine.c)
target_link_libraries(ibus-engine-teime PRIVATE PkgConfig::IBUS teime_core teime_key_event)
target_compile_definitions(ibus-engine-teime PRIVATE
    G_LOG_DOMAIN="teime"
    TEIME_VERSION="${TEIME_VERSION}"
    TEIME_LICENSE="${TEIME_LICENSE}"
    TEIME_IBUS_SETUP="${TEIME_IBUS_SETUP}")
target_compile_options(ibus-engine-teime PRIVATE -Wall -Wextra)
install(TARGETS ibus-engine-teime DESTINATION ${CMAKE_INSTALL_LIBEXECDIR} COMPONENT ibus)

set(TEIME_IBUS_EXEC ${CMAKE_INSTALL_FULL_LIBEXECDIR}/ibus-engine-teime)
# Each package installs the icon under its own name, so te-ime-ibus and te-ime-fcitx5 never own
# the same path.
set(TEIME_ICON_DIR ${CMAKE_INSTALL_DATADIR}/icons/hicolor/scalable/apps)
set(TEIME_IBUS_ICON ${CMAKE_INSTALL_FULL_DATADIR}/icons/hicolor/scalable/apps/ibus-teime.svg)
install(FILES ${PROJECT_SOURCE_DIR}/frontends/linux/te-ime.svg DESTINATION ${TEIME_ICON_DIR}
    RENAME ibus-teime.svg COMPONENT ibus)
configure_file(data/teime.xml.in teime.xml @ONLY)
install(FILES ${CMAKE_CURRENT_BINARY_DIR}/teime.xml DESTINATION ${CMAKE_INSTALL_DATADIR}/ibus/component
    COMPONENT ibus)
