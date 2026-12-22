# Keep the upstream checkout immutable; repair derived UV drop accuracy.
set(drop_accuracy_source "${USD_BREP_ROOT}/source/SMLib/src/SmSurfaceDropLib.cpp")
set(drop_accuracy_patch "${CMAKE_CURRENT_LIST_DIR}/usd-brep-drop-curve-accuracy.patch")
set(drop_accuracy_output "${CMAKE_CURRENT_BINARY_DIR}/usd-brep-patched/SmSurfaceDropLib.cpp")
usd_brep_patch_file("${drop_accuracy_source}" "${drop_accuracy_patch}" "${drop_accuracy_output}")
list(REMOVE_ITEM KERNEL_SOURCES "${drop_accuracy_source}")
list(APPEND KERNEL_SOURCES "${drop_accuracy_output}")
