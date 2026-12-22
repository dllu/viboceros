# Evaluation uses exact nonzero spans without changing the editing helpers.
foreach(repair IN ITEMS
    "NL_BasisBasic.cpp|usd-brep-basis-evaluation.patch"
    "NL_CrvNurb.cpp|usd-brep-curve-evaluation-basis.patch")
    string(REPLACE "|" ";" repair_parts "${repair}")
    list(GET repair_parts 0 source_name)
    list(GET repair_parts 1 patch_name)
    set(eval_source "${USD_BREP_ROOT}/source/SMLib/src/${source_name}")
    set(eval_patch "${CMAKE_CURRENT_LIST_DIR}/${patch_name}")
    set(eval_output "${CMAKE_CURRENT_BINARY_DIR}/usd-brep-patched/${source_name}")
    usd_brep_patch_file("${eval_source}" "${eval_patch}" "${eval_output}")
    list(REMOVE_ITEM KERNEL_SOURCES "${eval_source}")
    list(APPEND KERNEL_SOURCES "${eval_output}")
endforeach()

# An opt-in control executable replaces only these two archive objects with
# the pinned parent implementations, retaining all other local repairs.
add_executable(viboceros_smlib_basis_evaluation_baseline EXCLUDE_FROM_ALL
    "${CMAKE_CURRENT_SOURCE_DIR}/../../../tools/usd_brep/basis_evaluation_probe.cpp"
    "${USD_BREP_ROOT}/source/SMLib/src/NL_BasisBasic.cpp"
    "${USD_BREP_ROOT}/source/SMLib/src/NL_CrvNurb.cpp")
target_link_libraries(viboceros_smlib_basis_evaluation_baseline PRIVATE SMLib)
