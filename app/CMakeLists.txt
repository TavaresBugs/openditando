cmake_minimum_required(VERSION 3.21)
project(openditando LANGUAGES C CXX)

set(CMAKE_CXX_STANDARD 17)
set(CMAKE_CXX_STANDARD_REQUIRED ON)
set(CMAKE_AUTOMOC ON)
set(CMAKE_AUTORCC ON)
if(NOT CMAKE_BUILD_TYPE)
  set(CMAKE_BUILD_TYPE Release)
endif()

find_package(Qt6 REQUIRED COMPONENTS Core Gui Network Qml Quick Svg Test)
qt_policy(SET QTP0001 NEW)
qt_policy(SET QTP0004 NEW)

set(OPENDITANDO_CORE_SOURCES
  src/desktopplatform.h
  src/microphones.h
  src/microphones.cpp
  src/processrunner.h
  src/processrunner.cpp
  src/shortcutinhibitor.h
  src/singleinstance.h
  src/singleinstance.cpp
  src/translator.h
  src/translator.cpp
  src/watchedfile.h
  src/watchedfile.cpp
)

if(UNIX AND NOT APPLE)
  list(APPEND OPENDITANDO_CORE_SOURCES src/platform_linux.cpp)
else()
  list(APPEND OPENDITANDO_CORE_SOURCES src/platform_other.cpp)
endif()

set(USE_WAYLAND_SHORTCUT_INHIBIT OFF)
if(UNIX AND NOT APPLE)
  find_package(PkgConfig QUIET)
  find_program(WAYLAND_SCANNER wayland-scanner)
  find_file(WAYLAND_SHORTCUT_INHIBIT_XML
    NAMES keyboard-shortcuts-inhibit-unstable-v1.xml
    PATHS
      /usr/share/wayland-protocols/unstable/keyboard-shortcuts-inhibit
      /usr/local/share/wayland-protocols/unstable/keyboard-shortcuts-inhibit
  )
  if(PkgConfig_FOUND)
    pkg_check_modules(WAYLAND_CLIENT QUIET IMPORTED_TARGET wayland-client)
  endif()
  set(QT_NO_PRIVATE_MODULE_WARNING ON)
  find_package(Qt6 QUIET COMPONENTS GuiPrivate)
  if(WAYLAND_SCANNER AND WAYLAND_SHORTCUT_INHIBIT_XML AND TARGET PkgConfig::WAYLAND_CLIENT AND TARGET Qt6::GuiPrivate)
    set(USE_WAYLAND_SHORTCUT_INHIBIT ON)
    set(INHIBIT_HDR "${CMAKE_CURRENT_BINARY_DIR}/keyboard-shortcuts-inhibit-unstable-v1-client-protocol.h")
    set(INHIBIT_SRC "${CMAKE_CURRENT_BINARY_DIR}/keyboard-shortcuts-inhibit-unstable-v1-protocol.c")
    add_custom_command(
      OUTPUT "${INHIBIT_HDR}"
      COMMAND "${WAYLAND_SCANNER}" client-header "${WAYLAND_SHORTCUT_INHIBIT_XML}" "${INHIBIT_HDR}"
      DEPENDS "${WAYLAND_SHORTCUT_INHIBIT_XML}"
      COMMENT "Generating Wayland keyboard-shortcuts-inhibit client header"
    )
    add_custom_command(
      OUTPUT "${INHIBIT_SRC}"
      COMMAND "${WAYLAND_SCANNER}" private-code "${WAYLAND_SHORTCUT_INHIBIT_XML}" "${INHIBIT_SRC}"
      DEPENDS "${WAYLAND_SHORTCUT_INHIBIT_XML}"
      COMMENT "Generating Wayland keyboard-shortcuts-inhibit protocol code"
    )
    list(APPEND OPENDITANDO_CORE_SOURCES
      src/shortcutinhibitor_wayland.cpp
      "${INHIBIT_HDR}"
      "${INHIBIT_SRC}"
    )
  endif()
endif()

if(NOT USE_WAYLAND_SHORTCUT_INHIBIT)
  list(APPEND OPENDITANDO_CORE_SOURCES src/shortcutinhibitor_stub.cpp)
endif()

file(GLOB UI_QML_FILES RELATIVE "${CMAKE_CURRENT_SOURCE_DIR}" CONFIGURE_DEPENDS
  ui/*.qml
  ui/*.js
)
file(GLOB UI_RESOURCE_FILES RELATIVE "${CMAKE_CURRENT_SOURCE_DIR}" CONFIGURE_DEPENDS
  ui/fonts/*.ttf
  ui/shaders/*.qsb
  i18n/*.json
)

add_library(openditando_core STATIC ${OPENDITANDO_CORE_SOURCES})
target_include_directories(openditando_core PUBLIC
  "${CMAKE_CURRENT_SOURCE_DIR}/src"
  "${CMAKE_CURRENT_BINARY_DIR}"
)
target_link_libraries(openditando_core PUBLIC
  Qt6::Core
  Qt6::Gui
  Qt6::Network
  Qt6::Qml
  Qt6::Quick
  Qt6::Svg
)
if(USE_WAYLAND_SHORTCUT_INHIBIT)
  target_link_libraries(openditando_core PRIVATE
    Qt6::GuiPrivate
    PkgConfig::WAYLAND_CLIENT
  )
endif()
target_compile_options(openditando_core PRIVATE
  $<$<COMPILE_LANGUAGE:CXX>:-Wall -Wextra>
)

qt_add_qml_module(openditando_core
  URI OpenDitando
  VERSION 1.0
  RESOURCE_PREFIX /qt/qml
  OUTPUT_DIRECTORY "${CMAKE_CURRENT_BINARY_DIR}/OpenDitando"
  NO_PLUGIN
  QML_FILES
    src/Main.qml
    src/AppService.qml
    ${UI_QML_FILES}
  RESOURCES
    ${UI_RESOURCE_FILES}
    share/openditando.svg
)

add_executable(openditando src/main.cpp)
target_link_libraries(openditando PRIVATE openditando_core)

include(GNUInstallDirs)
install(TARGETS openditando RUNTIME DESTINATION "${CMAKE_INSTALL_BINDIR}")
install(FILES share/openditando.desktop DESTINATION "${CMAKE_INSTALL_DATADIR}/applications")
install(FILES share/openditando.svg DESTINATION "${CMAKE_INSTALL_DATADIR}/icons/hicolor/scalable/apps")

enable_testing()
add_executable(concurrency_helper tests/cpp/concurrency_helper.cpp)
target_link_libraries(concurrency_helper PRIVATE openditando_core)

add_executable(openditando_tests tests/cpp/openditando_tests.cpp)
target_link_libraries(openditando_tests PRIVATE openditando_core Qt6::Test)
target_compile_definitions(openditando_tests PRIVATE
  CONCURRENCY_HELPER_PATH="$<TARGET_FILE:concurrency_helper>"
  OPENDITANDO_APP_PATH="$<TARGET_FILE:openditando>"
  OPENDITANDO_SOURCE_DIR="${CMAKE_CURRENT_SOURCE_DIR}"
)
add_test(NAME openditando_tests COMMAND openditando_tests)
set_tests_properties(openditando_tests PROPERTIES
  ENVIRONMENT "QT_QPA_PLATFORM=offscreen;WAYLAND_DISPLAY="
)
