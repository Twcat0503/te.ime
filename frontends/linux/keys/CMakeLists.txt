find_package(PkgConfig REQUIRED)
# Only the keysym names are used, so the library is not linked.
pkg_check_modules(XKBCOMMON REQUIRED xkbcommon)

add_library(teime_key_event STATIC key_event.c)
target_link_libraries(teime_key_event PUBLIC teime_core)
target_include_directories(teime_key_event PUBLIC ${CMAKE_CURRENT_SOURCE_DIR}
    PRIVATE ${XKBCOMMON_INCLUDE_DIRS})
target_compile_options(teime_key_event PRIVATE -Wall -Wextra)
# Also linked into the Fcitx5 addon, a shared module.
set_target_properties(teime_key_event PROPERTIES POSITION_INDEPENDENT_CODE ON)

add_executable(teime-key-event-test key_event_test.c)
target_link_libraries(teime-key-event-test PRIVATE teime_key_event)
target_include_directories(teime-key-event-test PRIVATE ${XKBCOMMON_INCLUDE_DIRS})
target_compile_options(teime-key-event-test PRIVATE -Wall -Wextra)
add_test(NAME key-event COMMAND teime-key-event-test)
