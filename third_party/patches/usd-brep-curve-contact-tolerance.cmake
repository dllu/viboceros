# Preserve strict intersection solves, then test stalled bounded contact witnesses.
set(contact_source "${CMAKE_CURRENT_BINARY_DIR}/usd-brep-patched/SmCurveSelfPairs.cpp")
set(contact_patch "${CMAKE_CURRENT_LIST_DIR}/usd-brep-curve-contact-tolerance.patch")
set(contact_output "${CMAKE_CURRENT_BINARY_DIR}/usd-brep-patched/SmCurveContacts.cpp")
usd_brep_patch_file("${contact_source}" "${contact_patch}" "${contact_output}")
list(REMOVE_ITEM KERNEL_SOURCES "${contact_source}")
list(APPEND KERNEL_SOURCES "${contact_output}")
