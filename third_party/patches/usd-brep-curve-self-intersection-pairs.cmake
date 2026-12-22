# Apply after the curve intersection convergence repairs.
set(SELF_INTERSECTION_SOURCE "${CMAKE_CURRENT_BINARY_DIR}/usd-brep-patched/SmCurve.cpp")
set(SELF_INTERSECTION_PATCH "${CMAKE_CURRENT_LIST_DIR}/usd-brep-curve-self-intersection-pairs.patch")
set(SELF_INTERSECTION_OUTPUT "${CMAKE_CURRENT_BINARY_DIR}/usd-brep-patched/SmCurveSelfPairs.cpp")
usd_brep_patch_file("${SELF_INTERSECTION_SOURCE}" "${SELF_INTERSECTION_PATCH}" "${SELF_INTERSECTION_OUTPUT}")
list(REMOVE_ITEM KERNEL_SOURCES "${SELF_INTERSECTION_SOURCE}")
list(APPEND KERNEL_SOURCES "${SELF_INTERSECTION_OUTPUT}")
