# Preserve exact extraction endpoints on the pinned upstream source.
set(segment_source "${USD_BREP_ROOT}/source/SMLib/src/NL_CrvTool.cpp")
set(segment_patch "${CMAKE_CURRENT_LIST_DIR}/usd-brep-curve-segment-limits.patch")
set(segment_output "${CMAKE_CURRENT_BINARY_DIR}/usd-brep-patched/NL_CrvToolSegments.cpp")
usd_brep_patch_file("${segment_source}" "${segment_patch}" "${segment_output}")
list(REMOVE_ITEM KERNEL_SOURCES "${segment_source}")
list(APPEND KERNEL_SOURCES "${segment_output}")
