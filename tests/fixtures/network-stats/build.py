"""Build the three upstream Android 15 r1 JNI registrations of the M05 profile."""
from pathlib import Path
import json
import subprocess
import sys
import tarfile
import tempfile

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
sys.path.insert(0, str(ROOT / "tests/support"))
from artifacts import Store, sha256_file

STORE = Store()
LIBRARY = "libservice-connectivity.so"
SOURCES = {
    "service/jni/com_android_server_ServiceManagerWrapper.cpp": "b3ba56ddda2f3dd585663b85ccaa0b84fd1b9b028f2aeca5db0afd5b94876d0a",
    "service-t/jni/com_android_server_net_NetworkStatsService.cpp": "0aaa88c5ba2a4af9b1dd306eed76c3255a46a97eecf3a8073d7cf55669b81bf3",
    "service-t/jni/com_android_server_net_NetworkStatsFactory.cpp": "1cfe2d1aedd615de12df79885733084f089c994aca50c5d8b2882f4ec781dc27",
    "service-t/native/libs/libnetworkstats/include/netdbpf/BpfNetworkStats.h": "c846e0c45ea06205f1d13d0535a4ba9bce1d0205b62d5d83e05d5199fd05d1b4",
    "bpf_progs/netd.h": "b47dff4482f7c599312f8a7d98532472f7603d0037e01cadbb3d3aa7cad6bbe2",
}


def source(path, digest, stage):
    obj = STORE.object_path(digest)
    if not obj.exists():
        import base64
        url = "https://android.googlesource.com/platform/packages/modules/Connectivity/+/android-15.0.0_r1/"
        tmp = stage / "source"
        tmp.write_bytes(base64.b64decode(subprocess.check_output(
            ["curl", "--max-time", "45", "-fsSL", url + path + "?format=TEXT"])))
        STORE.put(tmp, digest)
    if sha256_file(obj) != digest:
        raise ValueError(path)
    return obj.read_text()


def build(stage, assets):
    recipe = json.loads((ROOT / "tests/differential/window-manager-link.json").read_text())
    archive = STORE.object_path(recipe["input_sha256"])
    if sha256_file(archive) != recipe["input_sha256"]:
        raise ValueError("unverified nativehelper headers")
    include = Path("target/differential/framework-probe/upstream/include")
    with tarfile.open(archive) as bundle:
        for item in bundle:
            if item.name.startswith(("target/differential/aet-030/native-server/platform-libcxx/", str(include / "nativehelper") + "/",
                                     str(include.parent / "header_only_include/nativehelper") + "/")):
                bundle.extract(item, stage, filter="data")
    sources = {Path(p).name: source(p, h, stage) for p, h in SOURCES.items()}
    # Only import the value layouts and exported libnetworkstats ABI. The JNI
    # translation units never instantiate the kernel-facing BpfMap templates.
    netd = sources["netd.h"]
    header = sources["BpfNetworkStats.h"]
    layout = netd[netd.rindex("typedef struct {", 0, netd.index("} StatsValue;")):
                  netd.index("} StatsValue;") + len("} StatsValue;")]
    line = header[header.index("struct stats_line {"):header.index("};", header.index("struct stats_line {"))+2]
    abi = header[header.index("int bpfGetUidStats(uid_t"):header.index("void groupNetworkStats(")]
    (stage / "api.h").write_text("""
#include <vector>
#include <sys/types.h>
#include <nativehelper/JNIHelp.h>
""" + layout + """
static_assert(sizeof(StatsValue) == 32);
namespace android::bpf {
""" + line + abi + """
static_assert(sizeof(stats_line) == 80);
void bpfRegisterIface(const char*);
class NetworkTraceHandler { public: static void InitPerfettoTracing(); };
}
""")
    units = []
    for name, data in sources.items():
        if not name.endswith(".cpp"):
            continue
        # Use public NDK + nativehelper headers instead of Soong-only include paths.
        data = data.replace("#include <android/binder_manager.h>",
                            'extern "C" AIBinder* AServiceManager_waitForService(const char*);')
        code = [s for s in data.splitlines() if not s.startswith(
            ("#include <utils/", "#include <private/", "#include <cutils/", '#include "bpf/',
             '#include "netdbpf/', '#include "android-base/'))]
        (stage / name).write_text('#include "api.h"\n' + "\n".join(code) + "\n")
        units.append(name)
    ndk = Path(subprocess.check_output(
        ["/bin/sh", "-ec", '. tests/fixtures/ndk.sh; printf "%s" "$ndk_bin"'], cwd=ROOT, text=True))
    lib = assets / "libnetworkstats.so"
    if sha256_file(lib) != "8ce7fb83ffb775efc6a989d8d97a7332a493865a7274c470d98736dc67e4b6a5":
        raise ValueError("libnetworkstats.so")
    art = ROOT / "target/differential/art/high-heap-apex/files"
    subprocess.run([ndk / "clang++", "--target=aarch64-linux-android35", "-std=c++20", "-O2",
                    "-fPIC", "-shared", "-ffixed-x18", "-fno-exceptions", "-fno-rtti", "-nostdlib++",
                    "-Itarget/differential/aet-030/native-server/platform-libcxx", "-I" + str(include), "-I" + str(include.parent / "header_only_include"), "-Wl,-z,defs,-z,now,-z,max-page-size=16384,--build-id=sha1,-soname," + LIBRARY,
                    HERE / "register.cpp", *units, lib, art / "apex/com.android.art/lib64/libnativehelper.so",
                    art / "system/lib64/libbinder_ndk.so", art / "system/lib64/libc++.so",
                    "-llog", "-o", LIBRARY], cwd=stage, check=True)
    subprocess.run([ndk / "llvm-readelf", "-lWd", LIBRARY], cwd=stage, check=True)
    subprocess.run([ndk / "llvm-objdump", "-d", LIBRARY], cwd=stage, check=True)
    out = stage.parent / LIBRARY
    (stage / LIBRARY).replace(out)
    print(sha256_file(out), out)


if __name__ == "__main__":
    output = ROOT / "target/differential/network-stats"
    output.mkdir(exist_ok=True, parents=True)
    with tempfile.TemporaryDirectory(dir=output) as temp:
        build(Path(temp), Path(sys.argv[1]).resolve())
