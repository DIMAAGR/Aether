// Read the compositor's immutable APEX inventory through the upstream AIDL.
#include <aidl/android/apex/BnApexService.h>
#include <charconv>
#include <cstdio>
#include <fstream>
#include <set>

using aidl::android::apex::ApexInfo;
using aidl::android::apex::IApexServiceDefault;
using aidl::android::apex::IApexServiceDelegator;

// Platform entry points exported by the pinned Android 15 libbinder_ndk.
extern "C" binder_exception_t AServiceManager_addService(AIBinder*, const char*) __attribute__((weak));
extern "C" void ABinderProcess_joinThreadPool() __attribute__((weak));

static ndk::ScopedAStatus authorize(const char* method) {
    const auto uid = AIBinder_getCallingUid();
    if (uid == 0 || uid == 1000) return ndk::ScopedAStatus::ok();
    const std::string message = std::string("Only root and system_server are allowed to call ") + method;
    return ndk::ScopedAStatus::fromExceptionCodeWithMessage(EX_SECURITY, message.c_str());
}

class ProjectedApex final : public IApexServiceDefault {
  public:
    explicit ProjectedApex(std::vector<ApexInfo> packages) : packages_(std::move(packages)) {}

    ndk::ScopedAStatus getActivePackages(std::vector<ApexInfo>* result) override {
        auto status = authorize("getActivePackages");
        if (status.isOk()) *result = packages_;
        return status;
    }

    ndk::ScopedAStatus getAllPackages(std::vector<ApexInfo>* result) override {
        auto status = authorize("getAllPackages");
        if (status.isOk()) *result = packages_;
        return status;
    }

    ndk::ScopedAStatus getActivePackage(const std::string& name, ApexInfo* result) override {
        auto status = authorize("getActivePackage");
        if (!status.isOk()) return status;
        for (const auto& package : packages_) {
            if (package.moduleName == name) {
                *result = package;
                break;
            }
        }
        return status;
    }

  private:
    const std::vector<ApexInfo> packages_;
};

static bool read_inventory(std::vector<ApexInfo>& packages) {
    // The proof admits only preinstalled, active modules. Inactive and staged
    // operations retain the AIDL default STATUS_UNKNOWN_TRANSACTION.
    std::ifstream inventory("/metadata/aether/apex-active.tsv");
    std::set<std::string> names;
    std::string line;
    while (std::getline(inventory, line)) {
        ApexInfo package;
        const auto first = line.find('\t');
        if (first == std::string::npos || first == 0) return false;
        const auto second = line.find('\t', first + 1);
        if (second == std::string::npos) return false;
        package.moduleName = line.substr(0, first);
        const char* end = line.data() + second;
        const auto parsed = std::from_chars(line.data() + first + 1, end, package.versionCode);
        if (parsed.ec != std::errc{} || parsed.ptr != end || package.versionCode <= 0) return false;
        package.modulePath = line.substr(second + 1);
        if (package.modulePath != "/system/apex/" + package.moduleName + ".apex" ||
            !names.insert(package.moduleName).second) return false;
        package.preinstalledModulePath = package.modulePath;
        package.isFactory = true;
        package.isActive = true;
        packages.push_back(std::move(package));
    }
    return inventory.eof() && !inventory.bad() && !packages.empty();
}

int main() {
    std::vector<ApexInfo> packages;
    if (!read_inventory(packages)) {
        std::fputs("apex-service: invalid session inventory\n", stderr);
        return 2;
    }
    if (!AServiceManager_addService || !ABinderProcess_joinThreadPool) return 3;
    const auto impl = ndk::SharedRefBase::make<ProjectedApex>(std::move(packages));
    const auto service = ndk::SharedRefBase::make<IApexServiceDelegator>(impl);
    const auto endpoint = service->asBinder();
    const auto status = AServiceManager_addService(endpoint.get(), "apexservice");
    if (status != EX_NONE) {
        std::fprintf(stderr, "apex-service: registration failed (%d)\n", status);
        return 4;
    }
    std::puts("apex-service: registered immutable inventory");
    std::fflush(stdout);
    ABinderProcess_joinThreadPool();
    return 5;
}
