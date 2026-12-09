"""Module javalibs and platform jars compared by the audit."""
MODULES = {
    "permission": (["capex/permission/payload/javalib/framework-permission.jar",
                    "capex/permission/payload/javalib/framework-permission-s.jar",
                    "capex/permission/payload/javalib/service-permission.jar"], "Permission-"),
    "adservices": (["capex/adservices/payload/javalib/framework-adservices.jar",
                    "capex/adservices/payload/javalib/framework-sdksandbox.jar",
                    "capex/adservices/payload/javalib/service-adservices.jar",
                    "capex/adservices/payload/javalib/service-sdksandbox.jar"], "AdServices-"),
}
PLATFORM = [f"ref/system/framework/{n}.jar" for n in
            ("framework", "framework-graphics", "framework-location", "ext", "telephony-common",
             "voip-common", "ims-common", "services")]
