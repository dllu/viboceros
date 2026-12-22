# Apply after the existing G2 repair to preserve both independent fixes.
set(circular_fillet_source "${CMAKE_CURRENT_BINARY_DIR}/usd-brep-patched/SmFilletStandardSolver.cpp")
set(circular_fillet_patch "${CMAKE_CURRENT_LIST_DIR}/usd-brep-circular-fillet-rail-parameters.patch")
set(circular_fillet_output "${CMAKE_CURRENT_BINARY_DIR}/usd-brep-patched/SmFilletStandardSolverRails.cpp")
usd_brep_patch_file("${circular_fillet_source}" "${circular_fillet_patch}" "${circular_fillet_output}")
list(REMOVE_ITEM KERNEL_SOURCES "${circular_fillet_source}")
list(APPEND KERNEL_SOURCES "${circular_fillet_output}")
