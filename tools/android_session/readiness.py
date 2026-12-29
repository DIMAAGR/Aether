"""Classify previously checked requests. This does not admit an APK."""


def visual_install(request, mode, reopen, lab, catalog, size=None):
    if lab or mode != "hosted" or reopen:
        return False
    if size is None:
        size = len(request) if request else 0
    return size == 2 and request[1] in catalog


def classify_activity(request, mode, reopen, lab, setup, component, catalog):
    """Distinguish install pairs from certified launch triples before starting services.

    Only a direct setup with an existing user and component can provision.
    Keep lookups conditional so unselected profiles do not need a catalog hit.
    """
    size = 0 if request is None else len(request)
    launching = size == 3
    visual_launch = bool(launching and not setup and request[1] in catalog)
    provision = bool(not lab and setup and launching and mode == "direct"
                     and reopen and request[1] in catalog and component)
    install = visual_install(request, mode, reopen, lab, catalog, size)
    return launching, visual_launch, provision, install
