"""Session grammar and ordered constraints, independent of host admission."""
import argparse
from pathlib import Path


def arguments(description):
    """Parse argv with the entry point's help text and original option groups."""
    parser = argparse.ArgumentParser(description=description)
    parser.add_argument("--visual-window",type=int)
    parser.add_argument("--core-admission", action="store_true")
    parser.add_argument("--prepare-user", action="store_true")
    parser.add_argument("--logs", required=True, type=Path)
    modes = parser.add_mutually_exclusive_group()
    modes.add_argument("--scheduler", action="store_true")
    modes.add_argument("--surface-compositor", type=Path, metavar="ANDROID_PROPERTY_AREAS")
    modes.add_argument("--surface-layers", type=Path, metavar="ANDROID_PROPERTY_AREAS")
    modes.add_argument("--parcels", action="store_true")
    modes.add_argument("--manager-threads", action="store_true")
    modes.add_argument("--manager-ping", action="store_true")
    modes.add_argument("--manager-lookup", action="store_true")
    modes.add_argument("--transfer", action="store_true")
    modes.add_argument("--oneway", action="store_true")
    modes.add_argument("--callback", action="store_true")
    modes.add_argument("--wide-parcel", action="store_true")
    modes.add_argument("--registered-service", action="store_true")
    modes.add_argument("--apex-service", type=Path, metavar="ANDROID_PROPERTY_AREAS")
    modes.add_argument("--files", action="store_true")
    modes.add_argument("--reference-properties", action="store_true")
    modes.add_argument("--property-power-denial", type=Path, metavar="ANDROID_PROPERTY_AREAS")
    modes.add_argument("--readiness", type=Path, metavar="ANDROID_PROPERTY_AREAS")
    modes.add_argument("--managed", type=Path, metavar="ANDROID_PROPERTY_AREAS")
    modes.add_argument("--managed-with-provider", type=Path, metavar="ANDROID_PROPERTY_AREAS")
    modes.add_argument("--session-lifecycle", type=Path, metavar="ANDROID_PROPERTY_AREAS")
    modes.add_argument("--activity-thread-no-service", type=Path, metavar="ANDROID_PROPERTY_AREAS")
    modes.add_argument("--system-server-bootstrap", type=Path, metavar="ANDROID_PROPERTY_AREAS")
    parser.add_argument("--apex-archive", type=Path, metavar="ART_0004_APEX")
    parser.add_argument("--aosp-profile", type=Path, metavar="PROFILE",
                        help="profile published by aosp-profile/build.py, with the r1 platform package")
    parser.add_argument("--installd-death", action="store_true",
                        help="kill installd while PackageManager scans the packages")
    parser.add_argument("--tethering-apex", type=Path, help="verified M05 connectivity projection")
    parser.add_argument("--role-apex", type=Path, nargs=3, default=(),
                        metavar=("PERMISSION", "EXTSERVICES", "ADSERVICES"),
                        help="verified projections from apex-tools/projection.py, in this order")
    parser.add_argument("--framework-assets", type=Path)
    parser.add_argument("--user-store", type=Path, metavar="HOST_ENVIRONMENT")
    parser.add_argument("--permission-service", action="store_true")
    parser.add_argument("--reopen-users", action="store_true")
    parser.add_argument("--display-storage", action="store_true")
    parser.add_argument("--package-storage", action="store_true",
                        help="let PackageManager rewrite its settings under the integrity store")
    parser.add_argument("--lmkd-death", action="store_true",
                        help="kill lmkd after the ActivityManager connects, and start another")
    parser.add_argument("--revoke-display", action="store_true")
    parser.add_argument("--compiler-properties", action="store_true")
    parser.add_argument("--system-providers", action="store_true")
    parser.add_argument("--device-config-service", action="store_true")
    parser.add_argument("--hint-manager-service", action="store_true")
    parser.add_argument("--vibrator-manager-service", action="store_true")
    parser.add_argument("--alarm-service", action="store_true")
    parser.add_argument("--system-clock-service", action="store_true")
    parser.add_argument("--artd-verify", action="store_true")
    parser.add_argument("--artd", action="store_true")
    parser.add_argument("--netd", action="store_true")
    parser.add_argument("--dnsresolver", action="store_true")
    parser.add_argument("--network-stats", action="store_true")
    parser.add_argument("--connectivity-service", action="store_true")
    parser.add_argument("--vold", action="store_true")
    parser.add_argument("--persistent-data", action="store_true")
    parser.add_argument("--fused-location", action="store_true")
    parser.add_argument("--module-metadata", action="store_true")
    parser.add_argument("--companions", action="store_true")
    activity = parser.add_mutually_exclusive_group()
    parser.add_argument("--launch-mode", choices=("hosted", "event", "direct", "no-home", "install-home", "transient", "window"), default="hosted")
    activity.add_argument("--launch-activity", nargs=2, metavar=("DIRECTORY", "SHA256"))
    activity.add_argument("--install-activity", nargs=2, metavar=("DIRECTORY", "SHA256"))
    parser.add_argument("--keystore", choices=("create", "reopen"))
    parser.add_argument("--gatekeeper", action="store_true")
    parser.add_argument("--audio-parameters", action="store_true")
    parser.add_argument("--audio-policy", action="store_true")
    parser.add_argument("--audio-client", action="store_true", help="use the verified routing and volume JNI")
    parser.add_argument("--window-manager-profile", type=Path, metavar="VERIFIED_PROFILE")
    parser.add_argument("--window-manager-boundary", metavar="BOOT_LOG_MARKER")
    parser.add_argument("--process-cpuset", action="store_true")
    parser.add_argument("--exercise-rule-updates", action="store_true")
    parser.add_argument("--property-service", action="store_true")
    parser.add_argument("--property-store", type=Path, metavar="PRIVATE_USERDATA")
    parser.add_argument("--system-server-native",
                        choices=("stock", "selective", "hwui-policy", "power-stats", "istats", "memtrack", "meminfo", "memory-pressure", "incremental", "suspend-blocker", "power-init", "power-bootstrap", "private-display", "display-color", "display-events", "display-device", "display-xml", "user-verity", "package-signature", "package-abi"))
    timeouts = parser.add_mutually_exclusive_group()
    timeouts.add_argument("--expect-ui-thread-timeout", dest="expected_timeout",
                          action="store_const", const="ui-thread")
    timeouts.add_argument("--expect-apex-service-timeout", dest="expected_timeout",
                          action="store_const", const="apex-service")
    timeouts.add_argument("--expect-istats-jni-timeout", dest="expected_timeout",
                          action="store_const", const="istats-jni")
    timeouts.add_argument("--expect-memtrack-jni-timeout", dest="expected_timeout",
                          action="store_const", const="memtrack-jni")
    parser.add_argument("--system-server-no-trace", action="store_true")
    timeouts.add_argument("--expect-permission-class-timeout", dest="expected_timeout", action="store_const", const="permission-class")
    timeouts.add_argument("--expect-compiler-settings-timeout", dest="expected_timeout",
                          action="store_const", const="compiler-settings")
    timeouts.add_argument("--expect-display-charset-jni-timeout", dest="expected_timeout",
                          action="store_const", const="display-charset-jni")
    timeouts.add_argument("--expect-display-enumeration-jni-timeout", dest="expected_timeout",
                          action="store_const", const="display-enumeration-jni")
    timeouts.add_argument("--expect-display-events-jni-timeout", dest="expected_timeout",
                          action="store_const", const="display-events-jni")
    timeouts.add_argument("--expect-color-space-jni-timeout", dest="expected_timeout",
                          action="store_const", const="color-space-jni")
    timeouts.add_argument("--expect-surface-control-jni-timeout", dest="expected_timeout",
                          action="store_const", const="surface-control-jni")
    timeouts.add_argument("--expect-auto-suspend-jni-timeout", dest="expected_timeout",
                          action="store_const", const="auto-suspend-jni")
    timeouts.add_argument("--expect-power-init-jni-timeout", dest="expected_timeout",
                          action="store_const", const="power-init-jni")
    timeouts.add_argument("--expect-suspend-blocker-jni-timeout", dest="expected_timeout",
                          action="store_const", const="suspend-blocker-jni")
    timeouts.add_argument("--expect-incremental-jni-timeout", dest="expected_timeout",
                          action="store_const", const="incremental-jni")
    timeouts.add_argument("--expect-ams-cpuset-jni-timeout", dest="expected_timeout",
                          action="store_const", const="ams-cpuset-jni")
    timeouts.add_argument("--expect-file-observer-stop", action="store_true")
    args = parser.parse_args()
    return parser, args


def validate_dependencies(parser, args):
    """Reject inconsistent service dependencies before opening the app catalog."""
    if args.installd_death and not args.aosp_profile:
        parser.error("--installd-death requires --aosp-profile")
    if args.system_providers and not args.package_storage:
        parser.error("--system-providers requires --package-storage")
    if args.system_clock_service and not args.alarm_service:
        parser.error("--system-clock-service requires --alarm-service")
    if args.network_stats and not args.connectivity_service:
        parser.error("--network-stats requires --connectivity-service")
    if args.connectivity_service and not (args.netd and args.device_config_service):
        parser.error("--connectivity-service requires --netd and --device-config-service")
    if args.dnsresolver and not args.netd:
        parser.error("--dnsresolver requires --netd")
    if args.netd and not args.vold:
        parser.error("--netd follows the IVold bootstrap boundary")
    if args.vold and not (args.persistent_data and args.artd):
        parser.error("--vold requires the persistent directory and verified mount inventory")
    if args.persistent_data and not (args.package_storage and args.user_store and args.aosp_profile):
        parser.error("--persistent-data requires --package-storage, --user-store and --aosp-profile")
    if args.artd_verify and not (args.artd and args.persistent_data):
        parser.error("--artd-verify requires --artd and --persistent-data")
    if args.artd and not (args.window_manager_profile and args.property_service and args.apex_archive):
        parser.error("--artd requires the WindowManager session, property service and ART archive")
    if args.fused_location and not args.module_metadata:
        parser.error("--fused-location requires the module metadata profile")
    if args.module_metadata and not (args.companions and args.aosp_profile and args.persistent_data):
        parser.error("--module-metadata requires the persistent companion profile")
    if args.companions and not (args.connectivity_service and args.role_apex):
        parser.error("--companions requires connectivity and verified role APEXes")


def validate_services(parser, args, core_visual, flinger_wait, policy_wait):
    """Report the first incompatible service after catalog and certificate checks."""
    if args.keystore and not (args.gatekeeper and (args.reopen_users or args.keystore == "create") and args.system_server_no_trace):
        parser.error("--keystore requires GateKeeper, a persistent user and disabled guest traces")
    if args.gatekeeper and not (args.audio_parameters and args.persistent_data):
        parser.error("--gatekeeper requires persistent data and audio parameters")
    if args.audio_parameters and (not args.audio_policy or args.window_manager_boundary == flinger_wait):
        parser.error("--audio-parameters requires --audio-policy and a later boundary")
    if args.audio_policy and (not args.audio_client or args.window_manager_boundary == policy_wait):
        parser.error("--audio-policy requires --audio-client and a boundary after policy lookup")
    if args.audio_client and not args.tethering_apex:
        parser.error("--audio-client requires --tethering-apex")
    if args.window_manager_profile and not (args.system_server_bootstrap and args.system_clock_service):
        parser.error("--window-manager-profile requires --system-server-bootstrap and --system-clock-service")
    if bool(args.window_manager_profile) != bool(args.window_manager_boundary or core_visual):
        parser.error("--window-manager-profile and --window-manager-boundary must be supplied together")
    if args.alarm_service and not args.vibrator_manager_service:
        parser.error("--alarm-service requires --vibrator-manager-service")
    if args.vibrator_manager_service and not args.hint_manager_service:
        parser.error("--vibrator-manager-service requires --hint-manager-service")
    if args.hint_manager_service and not args.device_config_service:
        parser.error("--hint-manager-service requires --device-config-service")
    if args.device_config_service and not args.system_providers:
        parser.error("--device-config-service requires --system-providers")
    if args.lmkd_death and not args.package_storage:
        parser.error("--lmkd-death requires --package-storage")
    if args.package_storage and not (args.aosp_profile and args.display_storage and args.user_store):
        parser.error("--package-storage requires --aosp-profile, --display-storage and --user-store")
    if args.aosp_profile and not (args.role_apex and args.permission_service
                                  and args.system_server_native == "package-abi"):
        parser.error("--aosp-profile requires --role-apex and the package-abi profile with --permission-service")
    if args.tethering_apex:
        if not (args.role_apex and args.network_stats and args.dnsresolver and args.window_manager_profile):
            parser.error("--tethering-apex requires the WindowManager profile with role APEX, NetworkStats and DNS")
        args.role_apex.append(args.tethering_apex)
    if args.role_apex and not args.apex_archive:
        parser.error("--role-apex requires --apex-archive")
    if args.apex_service and not args.apex_archive:
        parser.error("--apex-service requires --apex-archive")
    if args.apex_archive and not (
        args.apex_service or args.system_server_native in ("hwui-policy", "power-stats", "istats", "memtrack", "meminfo", "memory-pressure", "incremental", "suspend-blocker", "power-init", "power-bootstrap", "private-display", "display-color", "display-events", "display-device", "display-xml", "user-verity", "package-signature", "package-abi")
    ):
        parser.error("--apex-archive requires the isolated service or an advanced SystemServer profile")
    if args.apex_archive and args.expected_timeout in ("ui-thread", "apex-service"):
        parser.error("--apex-archive cannot be combined with a historical bootstrap timeout control")
    if args.property_service and not args.system_server_bootstrap:
        parser.error("--property-service requires --system-server-bootstrap")
    if (args.property_store or args.system_server_native) and not args.property_service:
        parser.error("--property-store and --system-server-native require --property-service")
    if args.expected_timeout in ("ui-thread", "apex-service") and args.system_server_native != "hwui-policy":
        parser.error("bootstrap timeout controls require --system-server-native hwui-policy")
    if args.expected_timeout == "istats-jni" and not (
        args.system_server_native == "power-stats" and args.apex_archive
    ):
        parser.error("--expect-istats-jni-timeout requires the power-stats profile and --apex-archive")
    if args.expected_timeout == "memtrack-jni" and not (
        args.system_server_native == "istats" and args.apex_archive
    ):
        parser.error("--expect-memtrack-jni-timeout requires the istats profile and --apex-archive")
    if args.expected_timeout == "permission-class" and not (args.user_store and args.system_server_native == "user-verity"):
        parser.error("--expect-permission-class-timeout requires --user-store and its JNI profile")
    if args.permission_service and (args.system_server_native not in ("user-verity", "package-signature", "package-abi") or not args.user_store or args.expected_timeout=="permission-class"):
        parser.error("--permission-service requires the user-verity profile and user store")
    if args.reopen_users and not args.user_store:
        parser.error("--reopen-users requires --user-store")
    if args.user_store and not (args.system_server_bootstrap and args.compiler_properties):
        parser.error("--user-store requires SystemServer and the compiler properties")
    if args.display_storage and (not args.system_server_bootstrap or args.system_server_native not in ("display-xml", "user-verity", "package-signature", "package-abi")):
        parser.error("--display-storage requires the display-xml SystemServer")
    if args.revoke_display and (not args.system_server_bootstrap or args.expected_timeout != "compiler-settings"):
        parser.error("--revoke-display requires the compiler-settings control after phase 100")
    if args.compiler_properties and (not args.system_server_bootstrap or args.system_server_native not in ("display-xml", "user-verity", "package-signature", "package-abi")):
        parser.error("--compiler-properties requires the display-xml SystemServer")
    if args.expected_timeout == "compiler-settings" and (args.system_server_native != "display-xml" or args.compiler_properties):
        parser.error("--expect-compiler-settings-timeout requires the display-xml profile")
    if args.expected_timeout == "display-charset-jni" and args.system_server_native != "display-device":
        parser.error("--expect-display-charset-jni-timeout requires the display-device profile")
    if args.expected_timeout == "display-enumeration-jni" and args.system_server_native != "display-events":
        parser.error("--expect-display-enumeration-jni-timeout requires the display-events profile")
    if args.expected_timeout == "display-events-jni" and args.system_server_native != "display-color":
        parser.error("--expect-display-events-jni-timeout requires the display-color profile")
    if args.expected_timeout == "color-space-jni" and args.system_server_native != "private-display":
        parser.error("--expect-color-space-jni-timeout requires the private-display profile")
    if args.expected_timeout == "surface-control-jni" and args.system_server_native != "power-bootstrap":
        parser.error("--expect-surface-control-jni-timeout requires the power-bootstrap profile")
    if args.expected_timeout == "auto-suspend-jni" and args.system_server_native != "power-init":
        parser.error("--expect-auto-suspend-jni-timeout requires the power-init profile")
    if args.expected_timeout == "power-init-jni" and args.system_server_native != "suspend-blocker":
        parser.error("--expect-power-init-jni-timeout requires the suspend-blocker profile")
    if args.expected_timeout == "suspend-blocker-jni" and args.system_server_native != "incremental":
        parser.error("--expect-suspend-blocker-jni-timeout requires the incremental profile")
    if args.system_server_native in ("incremental", "suspend-blocker", "power-init", "power-bootstrap", "private-display", "display-color", "display-events", "display-device", "display-xml", "user-verity", "package-signature", "package-abi") and (not args.process_cpuset or args.expected_timeout == "incremental-jni"):
        parser.error("incremental requires --process-cpuset and a compatible oracle")
    if args.expected_timeout == "incremental-jni" and not args.process_cpuset:
        parser.error("--expect-incremental-jni-timeout requires --process-cpuset")
    if args.process_cpuset and (args.system_server_native not in ("memory-pressure", "incremental", "suspend-blocker", "power-init", "power-bootstrap", "private-display", "display-color", "display-events", "display-device", "display-xml", "user-verity", "package-signature", "package-abi") or not args.apex_archive or args.expected_timeout == "ams-cpuset-jni"):
        parser.error("--process-cpuset requires the advanced bootstrap and a compatible oracle")
    if args.exercise_rule_updates and args.expected_timeout != "ams-cpuset-jni":
        parser.error("--exercise-rule-updates requires the AMS cpuset diagnostic")
    if args.system_server_no_trace and not args.system_server_bootstrap:
        parser.error("--system-server-no-trace requires --system-server-bootstrap")
    if (args.expect_file_observer_stop or args.expected_timeout == "ams-cpuset-jni") and not (
        args.system_server_native == "memory-pressure" and args.apex_archive
    ):
        parser.error("the IntentFirewall controls require the memory-pressure profile and --apex-archive")
