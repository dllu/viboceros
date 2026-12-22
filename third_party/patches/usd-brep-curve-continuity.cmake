# Use geometric curvature, independent of parameter speed and acceleration.
set(continuity_source "${USD_BREP_ROOT}/source/SMLib/src/SmGeomUtility.cpp")
set(continuity_patch "${CMAKE_CURRENT_LIST_DIR}/usd-brep-curve-continuity.patch")
set(continuity_output "${CMAKE_CURRENT_BINARY_DIR}/usd-brep-patched/SmGeomUtilityContinuity.cpp")
usd_brep_patch_file("${continuity_source}" "${continuity_patch}" "${continuity_output}")
list(REMOVE_ITEM KERNEL_SOURCES "${continuity_source}")
list(APPEND KERNEL_SOURCES "${continuity_output}")

add_executable(viboceros_smlib_curve_continuity_baseline EXCLUDE_FROM_ALL
    "${CMAKE_CURRENT_SOURCE_DIR}/../../../tools/usd_brep/curve_continuity_probe.cpp"
    "${continuity_source}")
target_link_libraries(viboceros_smlib_curve_continuity_baseline PRIVATE SMLib)
