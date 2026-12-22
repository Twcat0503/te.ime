find_package(Fcitx5Core 5.1.7 REQUIRED)

add_library(teime MODULE src/teime.cpp)
target_link_libraries(teime PRIVATE Fcitx5::Core teime_core teime_key_event)
target_compile_options(teime PRIVATE -Wall -Wextra)
target_compile_definitions(teime PRIVATE TEIME_FCITX5_SETTINGS="${TEIME_FCITX5_SETTINGS}")
set_target_properties(teime PROPERTIES CXX_VISIBILITY_PRESET hidden)
# Keep the core's C ABI (static archive) out of the Fcitx5 process-wide symbol table.
target_link_options(teime PRIVATE "LINKER:--exclude-libs,ALL")
install(TARGETS teime DESTINATION "${FCITX_INSTALL_ADDONDIR}" COMPONENT fcitx5)

add_executable(teime-fcitx5-config-test src/config_test.cpp)
target_link_libraries(teime-fcitx5-config-test PRIVATE Fcitx5::Core)
target_compile_options(teime-fcitx5-config-test PRIVATE -Wall -Wextra)
target_compile_definitions(teime-fcitx5-config-test PRIVATE
    TEIME_FCITX5_SETTINGS="${TEIME_FCITX5_SETTINGS}")
add_test(NAME fcitx5-config COMMAND teime-fcitx5-config-test)

add_executable(teime-fcitx5-key-event-test src/key_event_test.cpp)
target_link_libraries(teime-fcitx5-key-event-test PRIVATE Fcitx5::Core teime_core teime_key_event)
target_compile_options(teime-fcitx5-key-event-test PRIVATE -Wall -Wextra)
add_test(NAME fcitx5-key-event COMMAND teime-fcitx5-key-event-test)

configure_file(teime-addon.conf.in teime-addon.conf @ONLY)
install(FILES "${CMAKE_CURRENT_BINARY_DIR}/teime-addon.conf"
    RENAME teime.conf
    DESTINATION "${FCITX_INSTALL_PKGDATADIR}/addon"
    COMPONENT fcitx5)
install(FILES teime.conf DESTINATION "${FCITX_INSTALL_PKGDATADIR}/inputmethod" COMPONENT fcitx5)
# Named after the package (see frontends/ibus/CMakeLists.txt); Fcitx5 finds it in the icon theme.
install(FILES ${PROJECT_SOURCE_DIR}/frontends/linux/te-ime.svg
    DESTINATION ${CMAKE_INSTALL_DATADIR}/icons/hicolor/scalable/apps
    RENAME fcitx-teime.svg COMPONENT fcitx5)
