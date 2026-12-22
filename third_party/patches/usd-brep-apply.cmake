# The kernel and standalone probes must see byte-identical generated
# sources. Preserve mtimes when a change only reruns CMake configuration.
include_guard(GLOBAL)
find_program(PATCH_EXECUTABLE patch REQUIRED)
file(MAKE_DIRECTORY "${CMAKE_CURRENT_BINARY_DIR}/usd-brep-patched")

function(usd_brep_patch_file source patch output)
    set_property(DIRECTORY APPEND PROPERTY CMAKE_CONFIGURE_DEPENDS "${source}" "${patch}")
    execute_process(
        COMMAND "${PATCH_EXECUTABLE}" --batch --fuzz=0 -o "${output}.tmp" "${source}" "${patch}"
        RESULT_VARIABLE status OUTPUT_VARIABLE detail ERROR_VARIABLE error
    )
    if(NOT status STREQUAL "0")
        message(FATAL_ERROR "Failed to apply ${patch} to ${source}:\n${detail}${error}")
    endif()
    execute_process(
        COMMAND "${CMAKE_COMMAND}" -E copy_if_different "${output}.tmp" "${output}"
        COMMAND_ERROR_IS_FATAL ANY
    )
    file(REMOVE "${output}.tmp")
endfunction()
