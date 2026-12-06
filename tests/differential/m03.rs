//! Entradas distintas que exercitam o mesmo runner Bionic do M02.
use super::{bionic_resources, root, sha256};
use aether::execution::process;
use std::{fs, process::ExitCode};

const ART_ENTRY: &str = "/apex/com.android.art/bin/dalvikvm64";
const NAMESPACE_ENTRY: &str = "/data/local/tmp/aether-diff/m03-namespace/linker-namespace";
const ART_REFERENCE_ENTRY: &str = "/data/local/tmp/aether-diff/art-reference-probe";
const ART_BITMAP_ENTRY: &str = "/data/local/tmp/aether-diff/art-bitmap-probe";
const PROCFS_ENTRY: &str = "/data/local/tmp/aether-diff/procfs-probe";
const PROCFS_MEMORY_ENTRY: &str = "/data/local/tmp/aether-diff/procfs-memory-probe";
const ART_CLOCK_ENTRY: &str = "/data/local/tmp/aether-diff/clock-contract";
const BCP: &str = concat!(
    "-Xbootclasspath:",
    "/apex/com.android.art/javalib/core-oj.jar:",
    "/apex/com.android.art/javalib/core-libart.jar:",
    "/apex/com.android.art/javalib/okhttp.jar:",
    "/apex/com.android.art/javalib/bouncycastle.jar:",
    "/apex/com.android.art/javalib/apache-xml.jar:",
    "/apex/com.android.i18n/javalib/core-icu4j.jar",
);
const ART_ENV: &[&str] = &[
    "ANDROID_ROOT=/data/local/tmp/aether-diff/art-root",
    "ANDROID_ART_ROOT=/apex/com.android.art",
    "ANDROID_I18N_ROOT=/apex/com.android.i18n",
    "ANDROID_TZDATA_ROOT=/apex/com.android.tzdata",
    "ANDROID_DATA=/data",
];

fn launch(profile: &str, args: &[String]) -> Result<i64, Box<dyn std::error::Error>> {
    let root = root();
    let artifacts = root.join("target/differential");
    let high_heap = profile == "dex-high-heap";
    // `verify` ao final confere todas as referências do heap antes e depois
    // de cada coleta. Fica fora das medições, porque prolonga as pausas.
    let (args, verify) = match args {
        [rest @ .., last] if high_heap && last == "verify" => (rest, true),
        _ => (args, false),
    };
    let (dex, class) = match (profile, args) {
        ("dex-high-heap", [argument]) if argument == "references" => (
            "/data/local/tmp/aether-diff/m03-references.dex",
            "HighHeapDexProbe",
        ),
        ("dex-high-heap", [argument]) if argument == "barriers" => (
            "/data/local/tmp/aether-diff/m03-barriers.dex",
            "HighHeapBarrierProbe",
        ),
        ("dex-high-heap", [argument]) if argument == "memory" => (
            "/data/local/tmp/aether-diff/m03-memory.dex",
            "ArtMemoryProbe",
        ),
        _ => ("/data/local/tmp/aether-diff/m03-probe.dex", "DexProbe"),
    };
    let mut art_argv = vec![
        ART_ENTRY,
        "-Xint",
        "-Xusejit:false",
        "-Xnoimage-dex2oat",
        "-Ximage:/data/local/tmp/aether-diff/no-boot.art",
        BCP,
        "-Xuse-stderr-logger",
        "-verbose:gc,image,heap",
        "-cp",
        dex,
        class,
    ];
    if matches!(profile, "dex" | "dex-high-heap") {
        match args {
            [] => {}
            [argument] if argument == "throw" => art_argv.push("throw"),
            [argument]
                if high_heap
                    && matches!(argument.as_str(), "references" | "barriers" | "memory") => {}
            _ => return Err("argumento fora da prova".into()),
        }
        if high_heap {
            // O resumo de GC no encerramento inclui coletas curtas que o log omite.
            art_argv.splice(
                1..1,
                [
                    if verify {
                        "-Xgc:SS,preverify,postverify"
                    } else {
                        "-Xgc:SS"
                    },
                    "-Xms16m",
                    "-Xmx256m",
                    "-XX:DumpGCPerformanceOnShutdown",
                ],
            );
        }
    }
    let (entry, path, argv, env) = match profile {
        "namespace" if args.is_empty() => {
            bionic_resources::publish_snapshot(&artifacts.join("bionic/files"))?;
            bionic_resources::publish_snapshot(&artifacts.join("namespace/files"))?;
            (
                NAMESPACE_ENTRY,
                root.join("tests/fixtures/linker-namespace/build/linker-namespace"),
                &[NAMESPACE_ENTRY][..],
                &[][..],
            )
        }
        "dex" | "dex-high-heap" => {
            let snapshot = if high_heap {
                "art/high-heap-apex/files"
            } else {
                "art/files"
            };
            bionic_resources::publish_snapshot(&artifacts.join(snapshot))?;
            (
                ART_ENTRY,
                artifacts.join("art/upstream/dalvikvm64"),
                art_argv.as_slice(),
                ART_ENV,
            )
        }
        "art-reference" if args.is_empty() => {
            bionic_resources::publish_snapshot(&artifacts.join("bionic/files"))?;
            (
                ART_REFERENCE_ENTRY,
                artifacts.join("art/high-heap/variant/art-reference-probe"),
                &[ART_REFERENCE_ENTRY][..],
                &[][..],
            )
        }
        "art-bitmap" if args.is_empty() => {
            // O ELF usa o liblog da referência, presente no snapshot da APEX.
            bionic_resources::publish_snapshot(&artifacts.join("art/high-heap-apex/files"))?;
            (
                ART_BITMAP_ENTRY,
                artifacts.join("art/high-heap/variant/art-bitmap-probe"),
                &[ART_BITMAP_ENTRY][..],
                &[][..],
            )
        }
        "procfs" | "procfs-memory" if args.is_empty() => {
            bionic_resources::publish_snapshot(&artifacts.join("bionic/files"))?;
            let (argv, file) = if profile == "procfs-memory" {
                (&[PROCFS_MEMORY_ENTRY][..], "procfs-memory-probe")
            } else {
                (&[PROCFS_ENTRY][..], "procfs-probe")
            };
            (
                argv[0],
                root.join("tests/fixtures/procfs/build").join(file),
                argv,
                &[][..],
            )
        }
        "art-clock" if args.is_empty() => {
            bionic_resources::publish_snapshot(&artifacts.join("bionic/files"))?;
            (
                ART_CLOCK_ENTRY,
                artifacts.join("aet-019/clock-contract"),
                &[ART_CLOCK_ENTRY][..],
                &[][..],
            )
        }
        _ => return Err("perfil de prova desconhecido".into()),
    };
    let bytes = fs::read(&path)?;
    println!("sha256: {}", sha256(&bytes));
    bionic_resources::publish_executable(&path, entry)?;
    let resolve = |name: &str| {
        if name == process::BIONIC_INTERP {
            let file = if matches!(profile, "dex" | "dex-high-heap" | "art-bitmap") {
                "art/upstream/linker64"
            } else {
                "bionic/linker64"
            };
            return fs::read(artifacts.join(file)).map(Some);
        }
        Ok(None)
    };
    // SAFETY: a sessão usa o filho exclusivo da suíte e os hashes do PIE e
    // do linker são verificados no Gate In do runner.
    unsafe {
        process::launch_worker(
            &bytes,
            resolve,
            argv,
            env,
            super::DEVICE_DIR,
            &mut std::io::stdout().lock(),
        )
    }
}

pub(super) fn child(args: &[String]) -> ExitCode {
    let Some((profile, rest)) = args.split_first() else {
        return ExitCode::from(2);
    };
    match launch(profile, rest) {
        Ok(result) => {
            println!("retorno: {result}");
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("erro: entrada M03: {error}");
            ExitCode::from(4)
        }
    }
}
