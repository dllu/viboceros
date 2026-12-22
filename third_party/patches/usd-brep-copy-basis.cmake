# Copies must preserve valid source bases. Keep all constructors from raw data
# and their existing sanitization unchanged, and compile only generated copies.
foreach(copy_kind IN ITEMS Curve Surface)
    string(TOLOWER "${copy_kind}" copy_name)
    set(copy_source "${USD_BREP_ROOT}/source/SMLib/src/SmBSpline${copy_kind}.cpp")
    set(copy_patch "${CMAKE_CURRENT_LIST_DIR}/usd-brep-copy-${copy_name}-basis.patch")
    set(copy_patched "${CMAKE_CURRENT_BINARY_DIR}/usd-brep-patched/SmBSpline${copy_kind}.cpp")
    usd_brep_patch_file("${copy_source}" "${copy_patch}" "${copy_patched}")
    list(REMOVE_ITEM KERNEL_SOURCES "${copy_source}")
    list(APPEND KERNEL_SOURCES "${copy_patched}")
endforeach()
