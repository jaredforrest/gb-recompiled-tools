idf_component_register(WHOLE_ARCHIVE
    SRCS entry.S
    REQUIRES esp_partition epd_fast game_audio esp_timer esp_psram
        ssd1681_fast ws154_pins esp_driver_gpio)
# Resolve app_main before IDF scans its hardware component archives.
target_link_options(${COMPONENT_LIB} INTERFACE "-Wl,-u,app_main,${CMAKE_CURRENT_LIST_DIR}/../libinkboy.a")
