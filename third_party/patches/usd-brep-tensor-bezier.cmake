# Keep the exact split/extraction repairs while repairing tensor decomposition.
set(bezier_source "${CMAKE_CURRENT_BINARY_DIR}/usd-brep-patched/NL_SrfToolSplits.cpp")
set(bezier_patch "${CMAKE_CURRENT_LIST_DIR}/usd-brep-tensor-bezier.patch")
set(bezier_output "${CMAKE_CURRENT_BINARY_DIR}/usd-brep-patched/NL_SrfToolBezier.cpp")
usd_brep_patch_file("${bezier_source}" "${bezier_patch}" "${bezier_output}")
list(REMOVE_ITEM KERNEL_SOURCES "${bezier_source}")
list(APPEND KERNEL_SOURCES "${bezier_output}")
