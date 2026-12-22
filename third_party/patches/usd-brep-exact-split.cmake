# Compose with the preceding extraction repairs; keep upstream immutable.
set(split_header "${CMAKE_CURRENT_LIST_DIR}/usd-brep-exact-split-span.h")
configure_file("${split_header}" "${CMAKE_CURRENT_BINARY_DIR}/usd-brep-patched/usd-brep-exact-split-span.h" COPYONLY)
foreach(split_kind IN ITEMS Curve Surface)
    if(split_kind STREQUAL "Curve")
        set(split_source "${CMAKE_CURRENT_BINARY_DIR}/usd-brep-patched/NL_CrvToolSegments.cpp")
        set(split_patch "${CMAKE_CURRENT_LIST_DIR}/usd-brep-curve-exact-split.patch")
        set(split_output "${CMAKE_CURRENT_BINARY_DIR}/usd-brep-patched/NL_CrvToolSplits.cpp")
    else()
        set(split_source "${CMAKE_CURRENT_BINARY_DIR}/usd-brep-patched/NL_SrfToolPatch.cpp")
        set(split_patch "${CMAKE_CURRENT_LIST_DIR}/usd-brep-surface-exact-split.patch")
        set(split_output "${CMAKE_CURRENT_BINARY_DIR}/usd-brep-patched/NL_SrfToolSplits.cpp")
    endif()
    usd_brep_patch_file("${split_source}" "${split_patch}" "${split_output}")
    list(REMOVE_ITEM KERNEL_SOURCES "${split_source}")
    list(APPEND KERNEL_SOURCES "${split_output}")
endforeach()
add_executable(viboceros_smlib_exact_split_baseline EXCLUDE_FROM_ALL
    "${CMAKE_CURRENT_SOURCE_DIR}/../../../tools/usd_brep/exact_split_probe.cpp"
    "${CMAKE_CURRENT_BINARY_DIR}/usd-brep-patched/NL_CrvToolSegments.cpp"
    "${CMAKE_CURRENT_BINARY_DIR}/usd-brep-patched/NL_SrfToolPatch.cpp")
target_link_libraries(viboceros_smlib_exact_split_baseline PRIVATE SMLib)
