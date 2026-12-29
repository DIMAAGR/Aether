//! Admission binds the executable identity to its interpreter and load modes.
//! No guest entry or publication before both images and the stack are prepared.
use super::*;

const SYSTEM_SERVER_LAUNCHER: &str =
    "e709300bd0af3d93074689ae9fea698c6551c25ba259fc9f1a73a6ba7e48ffd2";
const CANONICAL_SYSTEM_SERVER_LAUNCHER: &str =
    "ca1fec2860c1bfbd84d19ebfc5d7a4c573b2824fbf7efe76162c86a3573a06eb";
const FRAMEWORK_LAUNCHER: &str = "2a0d11e2a546f457c66d673c0236bf2c09b93c6a0286506d8ea9b3c3f38f07ec";
const SESSION_POWER_DENIAL: &str =
    "d1890ac537fa00a55d23983635db00d84b9db7973e530dfd0f54bf5f2f6a8ffc";

#[derive(PartialEq)]
pub(super) enum Profile {
    Original,
    Tls,
    LinuxWorker { tls: Strategy, trace: bool },
}

/// # Safety
/// The caller owns the verified fixture or a disposable, single-threaded worker
/// with the launcher's admitted images and resources.
pub(super) unsafe fn probe_impl(
    bytes: &[u8],
    profile: Profile,
    resolve: impl FnOnce(&str) -> io::Result<Option<Vec<u8>>>,
    invocation: Invocation<'_>,
    out: &mut impl Write,
) -> Result<i64, Box<dyn std::error::Error>> {
    let adapt_tls = profile != Profile::Original;
    let identity = matches!(profile, Profile::LinuxWorker { .. })
        .then(|| crate::shared::algorithms::digest::sha256_hex(bytes));
    if identity.as_deref().is_some_and(|hash| {
        if cfg!(feature = "runner-diagnostics")
            && matches!(
                hash,
                "a2f58c77b331264ffcba74c33f01182f0f6a689252708ac5c5009f14c8f34de9"
                    | SESSION_POWER_DENIAL
            )
        {
            return false;
        }
        !matches!(
            hash,
            "22d67ff7c67a72af068551afb5f4e3cc0dc80488766b674019406beebb98ff4e" // Native bootstrap
            | "36ebae527c3236a03c1347257fa52e4cad001a78b4b5cf5df90e48d61df7111a" // Namespace Probe
            | "25d6cfdb0c6fd92d3076df03ec969bebeade7e6e59519501e937c8590a543d47" // dalvikvm64
            | "fb513b7b6c994c9a6567c0646ae118bf018a2e5e7114a1969641a06d71f942de" // ART reference component probe
            | "2be5176ffc95354e39ea94f64a4ecbd562a0e257d21a2ee2c293e98ec7e04351" // ART LOS bitmap probe
            | "194f34c8182b9c023f0fa2a58db3bcee77c4191345f3d9e0c2ca6c19d5eac4eb" // ART CPU clock contract probe
            | "3221fabfe6cf5a4ff90fe62ad5da846ae63f139905787bc4f87a10145db948b0" // AET-096 clock benchmark
            | "557cad2243a3d2718446e38932cc35092b7ff8f7bf4d6b233e75ff2668998445" // ProcFS Probe
            | "64fe5ae28fbc432298a33b23518c1ed489c86a741de7247842f9f2ace9de5914" // ProcFS Memory Probe
            | "30ec7f07bd46f5bcae3c1e9af9a0748a8f274d55f35902cfb74b17bcb8dc9b11" // Unix Stream Probe
            | "a4f773d70b8356c70f8371df94854d770883f6cd4a611f2dae533658f37835f7" // Unix Stream Probe with shutdown
            | "f2cd267bea5d48c7a91895e9c251e6ddd00aa72110e61db768e77d51f33f1576" // Session properties probe
            | "137850fd732f5f6603f646791cb9b4ddb82e8a1edb6fcff67b218824e5be7038" // Nanosleep Probe
            | "cf64ed565c24580d0cedb460c5f69a92f9cd12ee01209a51bab2995ac6371051" // FileObserver Probe
            | "6b01a057c8bf971a4d5bccb33bafb916953ecea406bdc12dd94c56e6c3bc2a97" // Private directory observer
            | "f54081dbeded73002044c13f365863bf7e7d07191fea78f91b59c63a9a9c9720" // Private device root observer
            | "cb4c5f48b68beda273db644527b1e55b6531e47f5f1c40a2c5b5c50ecf7903a4" // Original EventHub probe
            | "934a7805358a4b683ab33558b9692460abf7962e5b62d1121a439779ef9c3241" // HWUI MemoryPolicy probe
            | "0cb874ac9ebd923c278773c944ea5fddf2b6e2e16094f162d1f0c146766015dc" // Stable-C graphics mapper probe
            | "9995a28a3c935ad1bf8082d2cc9f3c05b0e1bf39f7289c74467c73ef73213a60" // SettingsProvider ashmem probe
            | "93644d6b4cade89d4e2b65306a8a73edf1f4fa5a6b7f9f402d40c9e9a7f8e1a5" // Wake alarm permission probe
            | "ddceb215140714d370190b922bed0d326ece842a6e8331acaa582f994c98f7cd" // Session clock and wake alarm probe
            | "1937eadd39ec8f34686ca597e83c5f9f0675fd65aa3f89bf4619919cc218d442" // Thread scheduling probe
            | ARTD
            | SERVICE_MANAGER // Binder Service Manager bootstrap control
            | "4e2d13c4c709b5a72202330ede4258a7a78eb95735377f2a7994e62e518c0b4f" // Binder ProcessState
            | "565b817edacb46fc3e7e86e033f8b8ad9805420ce535204ecbd8db9cfda178f3" // Visual readiness observer
            | "0a26a72f1106b11c5fa0e78b34b7b57a7c481f162f4dfc9bd22eebfc78b22a4d" // Package bootstrap readiness observer
            | "c9357880de91ce3da570aac829e4e91962e73d8a6d2818ce058f0b081a01c9b5" // Binder UAPI bootstrap
            | "1d6f483121bac61801802fcdba70718d154e6a0a481e1ce4a4308f563a50ccb2" // SurfaceFlinger scene probe
            | "c2be3425687e3fd26bec08e01399c867c73c70017e12290ce207419075e5d0ec" // SurfaceFlinger Binder contract
            | "73dd9f53533c1e716910d5724280d0770d2f5deb6da4389798a054b130d95ba6" // SurfaceFlinger and logical VSync
            | "a288e9f6536f98a7017c6c6a45bcb3337eed4adb2e30c4df5ff8d2a222e32e13" // Packet pair probe
            | "29980078f12fc74dfd800b4cb2b858f8e43ccfe2924016c15c9275cced9c09a2" // Stream and packet pair probe
            | "bc04f701e7ab89a246851da09d13ac70724a3887daf40bdfdc5d75b434147bf2" // lmkd Probe
            | "45bd0b3ae3932cf6c8427cb07cb4afc33606278c39bfb3c9497d47e56a0a3fe1" // Binder provider
            | "9151e94fa0c5f4f38b9e72b867909102c8d94778de966e8738f360ad1f619d0d" // APEX inventory provider
            | "9e2362c7abc935d8a8c4690e8ad7d1a6eebcd6c8557441b7cdbabcac07e89348" // Original power publication observer
            | "c0bdcfb6b2f5197693ed9844249c31ffa5fc358201ff0a06f976fd8ee9195d44" // Power and display observer
            | "9729138ce4e3bdcbcf6a8954d285179dd1b34378ddd9da8edd4795a36dd9ad9a" // APEX inventory query
            | "345823c54d6817cccdfe88b446c0c7572d26458438ea878c2c5a0c172e4ac2e3" // Framework bootstrap
            | SYSTEM_SERVER_LAUNCHER
            | CANONICAL_SYSTEM_SERVER_LAUNCHER
            | FRAMEWORK_LAUNCHER // Selective launcher without TLS or SVC instructions
            | "d865fbfefd7130ed300bf4f9262e94080deb431038138c8e4c176fb2e1822b4d" // Binder RPC control
        )
    }) {
        return Err("PIE fora da prova de bootstrap".into());
    }
    let main = ProcessImage::parse(bytes)?;
    let name = main.interpreter.ok_or("PT_INTERP ausente")?;
    let interpreter = resolve(name)?.ok_or_else(|| format!("intérprete ausente: {name}"))?;
    let interp = ProcessImage::parse(&interpreter)?;
    let bootstrap_manager = name == BIONIC_BOOTSTRAP_INTERP
        && identity.as_deref() == Some(SERVICE_MANAGER)
        && crate::shared::algorithms::digest::sha256_hex(&interpreter)
            == crate::platforms::thread_pointer::BOOTSTRAP_LINKER;
    if interp.interpreter.is_some()
        || !(bootstrap_manager || matches!(name, PROBE_INTERP | BIONIC_INTERP))
    {
        return Err("intérprete fora da prova".into());
    }
    let is_art = identity.as_deref() == Some(crate::platforms::thread_pointer::DALVIKVM);
    let is_framework_launcher = matches!(
        identity.as_deref(),
        Some(FRAMEWORK_LAUNCHER | SYSTEM_SERVER_LAUNCHER | CANONICAL_SYSTEM_SERVER_LAUNCHER)
    );
    let cooperative = name == PROBE_INTERP;
    let mode = match profile {
        _ if cooperative => InterpreterLoad::Original,
        Profile::Original => InterpreterLoad::Original,
        Profile::Tls => InterpreterLoad::Tls,
        Profile::LinuxWorker { tls, .. } => InterpreterLoad::Linux(tls),
    };
    let main_load = if is_art {
        MainLoad::Dalvik
    } else if bootstrap_manager {
        MainLoad::Service("servicemanager")
    } else if identity.as_deref() == Some(ARTD) && name == BIONIC_INTERP {
        MainLoad::Service("artd")
    } else {
        MainLoad::Original
    };
    let prepared = PreparedProcess::load(
        &main,
        &interp,
        &invocation,
        cooperative,
        main_load,
        mode,
        out,
    )?;

    let launch = entry::Launch {
        prepared,
        main,
        interp,
        invocation,
        name,
        profile,
        cooperative,
        adapt_tls,
        check_address_space: is_art || is_framework_launcher,
    };
    // SAFETY: admission above succeeded and this call keeps the interpreter bytes alive.
    unsafe { entry::enter(launch, out) }
}
