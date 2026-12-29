idf_component_register(WHOLE_ARCHIVE SRCS entry.S REQUIRES esp_hw_support)
target_add_binary_data(${COMPONENT_LIB} "${CMAKE_CURRENT_LIST_DIR}/input.gb" BINARY)
target_link_libraries(${COMPONENT_LIB} PUBLIC "${CMAKE_CURRENT_LIST_DIR}/../libinkboy.a")
