# Keep generated replacements out of the upstream checkout. Some probes use
# intermediate copies, so each patch in a chain has its own output.
set(usd_brep_patches "${CMAKE_CURRENT_LIST_DIR}/../../../third_party/patches")
set(usd_brep_patched "${CMAKE_CURRENT_BINARY_DIR}/usd-brep-patched")
include("${usd_brep_patches}/usd-brep-apply.cmake")

function(usd_brep_apply_patch source patch output)
    set(patch "${usd_brep_patches}/usd-brep-${patch}.patch")
    usd_brep_patch_file("${source}" "${patch}" "${output}")
endfunction()

function(usd_brep_patch_source source patch output)
    usd_brep_apply_patch("${source}" "${patch}" "${output}")
    list(REMOVE_ITEM KERNEL_SOURCES "${source}")
    list(APPEND KERNEL_SOURCES "${output}")
    set(KERNEL_SOURCES "${KERNEL_SOURCES}" PARENT_SCOPE)
endfunction()
