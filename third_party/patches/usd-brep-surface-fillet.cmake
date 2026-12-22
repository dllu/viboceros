set(fillet_source "${USD_BREP_ROOT}/source/SMLib/src/SmFilletExecutive.cpp")
set(fillet_patch "${CMAKE_CURRENT_LIST_DIR}/usd-brep-surface-fillet-domain.patch")
set(fillet_output "${CMAKE_CURRENT_BINARY_DIR}/usd-brep-patched/SmFilletExecutiveDomains.cpp")
usd_brep_patch_file("${fillet_source}" "${fillet_patch}" "${fillet_output}")
list(REMOVE_ITEM KERNEL_SOURCES "${fillet_source}")
list(APPEND KERNEL_SOURCES "${fillet_output}")
set(fillet_header "${USD_BREP_ROOT}/source/SMLib/inc/SmFilletExecutive.h")
set(fillet_header_patch "${CMAKE_CURRENT_LIST_DIR}/usd-brep-surface-fillet-header.patch")
usd_brep_patch_file("${fillet_header}" "${fillet_header_patch}" "${CMAKE_CURRENT_BINARY_DIR}/usd-brep-patched/SmFilletExecutive.h")

# Compatibility shim for a controlled comparison of the original 0.5 policy.
# Keep the new defaulted parameter for linkage and remove only its use.
file(READ "${fillet_output}" fillet_baseline_source)
string(FIND "${fillet_baseline_source}"
    "      pFS->SetExtensionFactor(eFilTrimType == SM_BT_MINIMAL ? 0.0 : dExtensionFactor);" fillet_policy_position)
if(fillet_policy_position EQUAL -1)
    message(FATAL_ERROR "Surface fillet baseline policy no longer matches the repaired source")
endif()
string(REPLACE "      pFS->SetExtensionFactor(eFilTrimType == SM_BT_MINIMAL ? 0.0 : dExtensionFactor);"
               "" fillet_baseline_source "${fillet_baseline_source}")
file(CONFIGURE OUTPUT "${CMAKE_CURRENT_BINARY_DIR}/usd-brep-patched/SmFilletExecutiveBaseline.cpp"
    CONTENT "${fillet_baseline_source}" @ONLY)
