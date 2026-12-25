find_package(PkgConfig REQUIRED)
pkg_check_modules(GTK4 REQUIRED IMPORTED_TARGET gtk4>=4.10)

add_library(teime_settings_choices STATIC choices.c sync_model.c catalog_model.c)
target_link_libraries(teime_settings_choices PUBLIC teime_core)
target_compile_options(teime_settings_choices PRIVATE -Wall -Wextra)

add_executable(te-ime-settings main.c window.c key_rows.c sync_dialog.c catalog_dialog.c
    transfer.c update_rows.c background.c schedule.c)
target_link_libraries(te-ime-settings PRIVATE teime_settings_choices teime_key_event
    PkgConfig::GTK4)
target_compile_definitions(te-ime-settings PRIVATE G_LOG_DOMAIN="teime-settings"
    TEIME_LIBEXECDIR="${CMAKE_INSTALL_FULL_LIBEXECDIR}")
target_compile_options(te-ime-settings PRIVATE -Wall -Wextra)
# The program only edits settings, so the linker may drop the core's dictionary it never reads.
target_link_options(te-ime-settings PRIVATE "LINKER:--gc-sections")

add_executable(te-ime-settings-test choices_test.c)
target_link_libraries(te-ime-settings-test PRIVATE teime_settings_choices)
target_compile_options(te-ime-settings-test PRIVATE -Wall -Wextra)
add_test(NAME settings-choices COMMAND te-ime-settings-test)

# The user units that look for updates; nothing enables them but the settings window
# (docs/adr/0051-automatic-updates.md).
function(teime_install_update_units name program component)
    set(TEIME_UPDATE_PROGRAM ${CMAKE_INSTALL_FULL_LIBEXECDIR}/${program})
    foreach(kind service timer)
        configure_file(update.${kind}.in ${name}.${kind} @ONLY)
        install(FILES ${CMAKE_CURRENT_BINARY_DIR}/${name}.${kind}
            DESTINATION lib/systemd/user COMPONENT ${component})
    endforeach()
endfunction()

# One copy per package under its own name, so both packages install side by side
# (docs/adr/0030-linux-settings-window.md).
if(TEIME_BUILD_IBUS)
    install(PROGRAMS $<TARGET_FILE:te-ime-settings> DESTINATION ${CMAKE_INSTALL_LIBEXECDIR}
        RENAME ibus-setup-teime COMPONENT ibus)
    install(PROGRAMS $<TARGET_FILE:te-plugin> DESTINATION ${CMAKE_INSTALL_LIBEXECDIR}
        RENAME ibus-teime-plugin COMPONENT ibus)
    # GNOME Settings opens an IBus input source's settings through this desktop file's name.
    configure_file(ibus-setup-teime.desktop.in ibus-setup-teime.desktop @ONLY)
    install(FILES ${CMAKE_CURRENT_BINARY_DIR}/ibus-setup-teime.desktop
        DESTINATION ${CMAKE_INSTALL_DATADIR}/applications COMPONENT ibus)
    teime_install_update_units(ibus-teime-update ibus-setup-teime ibus)
endif()
if(TEIME_BUILD_FCITX5)
    install(PROGRAMS $<TARGET_FILE:te-ime-settings> DESTINATION ${CMAKE_INSTALL_LIBEXECDIR}
        RENAME te-ime-fcitx5-settings COMPONENT fcitx5)
    install(PROGRAMS $<TARGET_FILE:te-plugin> DESTINATION ${CMAKE_INSTALL_LIBEXECDIR}
        RENAME te-ime-fcitx5-plugin COMPONENT fcitx5)
    teime_install_update_units(te-ime-fcitx5-update te-ime-fcitx5-settings fcitx5)
endif()
