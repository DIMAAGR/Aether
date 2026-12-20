# G12.3 · Metadados do SettingsProvider da imagem

Etapa C, 19/12/2026, sobre `d893002d`, macOS 27 ARM64. Imagem Android 15 r1 de `package_cache::SYSTEM` em target/m05-aosp-profile. APK em system/priv-app/SettingsProvider, SHA-256 `d9fabadd9797bb4f1620375aec7933c2f895fc9dda9bcecf43ffb59e8338473b`. Mesmo arquivo por conteúdo na sessão launch-00 da baseline b55. AAPT2 36.1.0 em `222230.uBF86QAa`. Inspeção local da resposta 30 da captura G9 e das declarações em `222255.Nw1ddgkK`, com dois diagnósticos temporários, sem contá-los como testes de conformidade.

## Origem dos campos

- [Core](../../../src/core/app/activity/system_profile.rs) localiza a entrada única do arquivo no lock existente do produto, abre sob o diretório da imagem com app_snapshot::source e limita a leitura. A [derivação](../../../src/subsystems/android/package/settings_provider.rs) confere o hash dos mesmos bytes antes de abrir o AXML. Só usa o manifesto. Nenhum DEX é carregado e nenhum serviço é iniciado.
- G6 continua recusando sharedUserId para apps de usuário. A imagem exige o pacote do provedor, android.uid.system, processo system, autoridade settings, classe e atributos do perfil. Um segundo provedor ou elementos filhos impedem a resposta. Nome, ícone, label, backup, SDK, ordem inicial e estado de boot direto vêm do manifesto com os padrões de G6.
- O produto verificado fornece o estado de instalação de usuário 0, UID 1000, partição system, privilégio e assinatura de plataforma. A declaração de UID por si só não confere identidade. Política do perfil fixado, sem validação genérica de assinatura. Reavaliar essas premissas antes de trocar a imagem. PackageInfoUtils.java 671–711, 961 e 1003–1008, PackageAbiHelperImpl.java 208–215 e SELinuxMMAC.java 433–464 no r1. A resposta inclui os dois vetores vazios e as flags singleUser e visibleToInstantApps.
- O instante de criação é entrada da composição. No teste é o da própria captura. Todo o ProviderInfo é comparado por igualdade estrutural. O handle do nó e a autorização de quem chama continuam na autoridade de atividades. Falta conectar o modelo à sessão. Em D comparar a resposta Binder, recusas por chamador e ausência de efeito colateral em SystemServer.

## Reprodução local

```sh
export CARGO_INCREMENTAL=0
cargo test --release --features keystore --lib settings_provider_matches_the_captured_holder -- --ignored
cargo test --release --features keystore --lib
cargo clippy --release --all-targets --features keystore -- -D warnings
cargo clippy --release --all-targets -- -D warnings
```

Comparação com a imagem 1/1 (`222630.EKhlK8ZI`). Suíte 571 aprovados e seis ignorados (`222703.Jc1TaHua`), incluindo o teste da imagem executado separadamente. Recusas de digest diferente, APK do Counter, declaração de UID de sistema e atributos ausentes. Clippy `222616.uhMskNLt`, `222624.Zodh1GXG` e rustfmt dos arquivos tocados `222705.WeNrAO8d` com saída zero.

## Aquisição da região por operação (G12.1a)

A autoridade de settings só cria a região de geração no primeiro GET_global autorizado com rastreamento. GenerationRegistry.java r1 150–183 e 208–235, SHA-256 3d37526d27d84fe2. A preparação de coreSettings, a leitura simples e a recusa não criam a região. Falha de criação preserva o valor e permite nova tentativa sem consumir índice. O teste verifica reuso do mesmo descritor somente leitura e liberação da referência local com o dono. Clippy preliminar 000133.pPYJ3Zef passou.

20/12/2026 · Etapa C, evidence-run (hora local). Na ordem rustfmt do recorte, cargo test --release --features keystore --lib (609 passaram e oito ignorados), Clippy release all-targets com e sem keystore (-D warnings). Identificadores 000154.2wtwtnNA, 000154.elDIHNak, 000230.AA3nRv2Q e 000238.fglk9MOV. Saídas zero. Sem boot ou aceite.
