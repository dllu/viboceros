# Compile scoped intersection convergence repairs without mutating upstream.
set(INTERSECTION_REPAIRS
  "src/SmCurve.cpp|usd-brep-curve-intersection-distance.patch"
  "src/SmLocalSolveNd.cpp|usd-brep-curve-intersection-distance-solver.patch"
  "inc/SmLocalSolveNd.h|usd-brep-curve-intersection-distance-header.patch")
foreach(REPAIR IN LISTS INTERSECTION_REPAIRS)
  string(REPLACE "|" ";" PARTS "${REPAIR}")
  list(GET PARTS 0 RELATIVE_SOURCE)
  list(GET PARTS 1 PATCH_NAME)
  get_filename_component(BASENAME "${RELATIVE_SOURCE}" NAME)
  set(SOURCE "${USD_BREP_ROOT}/source/SMLib/${RELATIVE_SOURCE}")
  set(PATCH "${CMAKE_CURRENT_LIST_DIR}/${PATCH_NAME}")
  set(OUTPUT "${CMAKE_CURRENT_BINARY_DIR}/usd-brep-patched/${BASENAME}")
  usd_brep_patch_file("${SOURCE}" "${PATCH}" "${OUTPUT}")
  if(RELATIVE_SOURCE MATCHES "^src/")
    list(REMOVE_ITEM KERNEL_SOURCES "${SOURCE}")
    list(APPEND KERNEL_SOURCES "${OUTPUT}")
  endif()
endforeach()
