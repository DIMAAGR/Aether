// Query the Android APEX endpoint through generated AIDL and libbinder_ndk.
#include <aidl/android/apex/IApexService.h>
#include <cstdio>
#include <cstring>
#include <sys/stat.h>
#include <unistd.h>

using aidl::android::apex::ApexInfo;
using aidl::android::apex::IApexService;

// Platform entry point exported by the pinned Android 15 libbinder_ndk.
extern "C" AIBinder* AServiceManager_checkService(const char*) __attribute__((weak));

int main(int argc, char** argv) {
    if (argc != 2) {
        std::fputs("usage: apex-query active|hidden|revoked\n", stderr);
        return 2;
    }
    const bool hidden = std::strcmp(argv[1], "hidden") == 0;
    const bool revoked = std::strcmp(argv[1], "revoked") == 0;
    if (!hidden && !revoked && std::strcmp(argv[1], "active") != 0) return 2;
    if (!AServiceManager_checkService) {
        std::fputs("apex-query: libbinder_ndk service discovery is unavailable\n", stderr);
        return 9;
    }
    ndk::SpAIBinder endpoint(AServiceManager_checkService("apexservice"));
    for (int attempt = 0; revoked && endpoint.get() && attempt < 30; ++attempt) {
        usleep(100'000);
        endpoint.set(AServiceManager_checkService("apexservice"));
    }
    if (!endpoint.get()) {
        std::puts("apex-query: service not visible");
        return hidden || revoked ? 0 : 3;
    }
    if (hidden || revoked) {
        std::fputs("apex-query: unexpectedly discovered a restricted service\n", stderr);
        return 4;
    }
    const auto service = IApexService::fromBinder(endpoint);
    if (!service) return 5;
    std::vector<ApexInfo> packages;
    const auto status = service->getActivePackages(&packages);
    if (!status.isOk()) {
        std::fprintf(stderr, "apex-query: getActivePackages: %s\n", status.getDescription().c_str());
        return 6;
    }
    if (packages.empty()) return 7;
    for (const auto& package : packages) {
        if (!package.isActive || package.moduleName.empty() || package.modulePath.empty()) return 8;
        struct stat archive = {};
        struct stat directory = {};
        const auto active_path = "/apex/" + package.moduleName;
        if (stat(package.modulePath.c_str(), &archive) != 0 || !S_ISREG(archive.st_mode) ||
            stat(active_path.c_str(), &directory) != 0 || !S_ISDIR(directory.st_mode)) {
            std::fprintf(stderr, "apex-query: inaccessible active module %s\n",
                         package.moduleName.c_str());
            return 10;
        }
        std::printf("%s\t%lld\t%s\t%s\n", package.moduleName.c_str(),
                    static_cast<long long>(package.versionCode), package.modulePath.c_str(),
                    package.preinstalledModulePath.c_str());
    }
}
