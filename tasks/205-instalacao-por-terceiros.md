# AET-205 — Instalação estrutural de aplicativos por terceiros

**Marco:** M07.5 (fundação) / M11 ([AET-176](176-catalogos-rede.md)) · **Estado:** Em andamento · **Versão:** 0.22.3+142 · **Depende de:** AET-149, AET-182, AET-188, AET-200, AET-204

## Objetivo

Permitir que lojas e gerenciadores de arquivos Android compatíveis (como Uptodown, F-Droid e similares) solicitem a instalação e a atualização de APKs no Aether **exclusivamente** pelos contratos oficiais do Android, sem lógica específica por nome de pacote, reutilizando o pipeline oficial de instalação do Aether e a interface nativa do **Aether Installer**.

Decisão arquitetural: [ADR 107](../docs/decisions/decisoes.md#adr-107--instalação-de-aplicativos-por-terceiros-com-consentimento-no-aether-installer).

## Escopo e contratos

### Fase 1 — Acesso especial e integração com Aether Settings (0.17.0+132)

- [x] `android.permission.REQUEST_INSTALL_PACKAGES` modelado como **acesso especial** (nunca concedido em `checkPermission` nem em `requestedPermissionsFlags`, sempre `Some(false)` por padrão).
- [x] `AppOpsManager` op `66` (`OP_REQUEST_INSTALL_PACKAGES`): retorna `MODE_ALLOWED` (`0`) somente com consentimento explícito do usuário; caso contrário `MODE_DEFAULT` (`3`).
- [x] `PackageManager.canRequestPackageInstalls()` (`IPackageManager` código `160`): mantém verificação de mesmo UID e declaração no manifesto, refletindo a escolha atual do usuário.
- [x] `android.settings.MANAGE_UNKNOWN_APP_SOURCES`: direciona para a página do aplicativo no **Aether Settings** via `Destination::Settings`, usando a folha de consentimento quando o pedido vem sem clique recente.
- [x] **Aether Settings**: acesso especial **"Instalar apps desconhecidos"** com opção **"Permitir desta fonte"** por aplicativo (sincronizado com `aether permission allow/deny/reset <pacote> android.permission.REQUEST_INSTALL_PACKAGES`).
- [x] Correção colateral de compatibilidade descoberta na validação do Uptodown: `android:fitsSystemWindows` (`0x0101_00dd`) em `<activity>` aceito em `package/launcher.rs` (usado por `androidx.credentials.playservices.controllers.*`).

### Fase 2a — Intents `ACTION_INSTALL_PACKAGE` / `ACTION_VIEW` de APK → Aether Installer (0.18.0+133)

- [x] `ACTION_INSTALL_PACKAGE` e `ACTION_VIEW` para MIME `application/vnd.android.package-archive`, exigindo `content://` (via `FileProvider` e `FLAG_GRANT_READ_URI_PERMISSION`), recusando `file://`, destino explícito e categorias não-`DEFAULT`.
- [x] Barreira `REQUEST_INSTALL_PACKAGES` em `handoff.rs`: sem declaração recusa (`START_INTENT_NOT_RESOLVED`); declarado sem consentimento abre Aether Settings (`"install_packages"` com folha de consentimento); permitido faz estágio somente leitura (`package.apk`, magic `PK\x03\x04`) e abre `dev.aether.installer` via opcode `16` (`WindowActions::open_installer` / `android_window.swift`), nunca instalando silenciosamente.
- [x] Testes unitários positivos e negativos em `intent.rs`, `shared_files/tests.rs` e `window_actions.rs`.
- [ ] `EXTRA_RETURN_RESULT` real (aguarda callbacks da Fase 2b/3).

### Fase 2b — `PackageInstaller` e sessões (0.19.0+134)

- [x] `IPackageManager.getPackageInstaller()` (`137`), `IPackageInstaller` e `IPackageInstallerSession` com códigos e layouts `SessionParams`/`SessionInfo` exatos do `android-15.0.0_r1` em `src/subsystems/android/activity/authority/package_installer.rs`.
- [x] `createSession`, `openSession`, `openWrite`, `openRead`, `getNames`, `removeSplit`, `seal`, `close`, `commit`, `abandon`, `getSessionInfo`, `getAllSessions`, `getMySessions`, `getStagedSessions`, `registerCallback` / `unregisterCallback` e progresso via `IPackageInstallerCallback`.
- [x] Validação de traversal em nomes de split, dono/usuário 0, `REQUEST_INSTALL_PACKAGES` + **"Permitir desta fonte"**, magic `PK\x03\x04`, recusa explícita de `multi-split` até Fase 3 (`STATUS_FAILURE_INCOMPATIBLE`), estágio `0400` e encaminhamento ao **Aether Installer** (nunca silencioso na primeira instalação).
- [x] `IPackageInstallerSession.write(fd)` com descritor de entrada (`0.23.21+179`: `Service::answer_with_file`, admissão restrita `allows_shared_request` para `WRITE` síncrono na autoridade hospedada e cópia em streaming de `64 KiB` com validação de limite, diretório, sessão selada e `offset`/`length`).
- [x] Entrega real via `IntentSender` de `commit(statusReceiver)` com `EXTRA_SESSION_ID`, `EXTRA_STATUS`, `EXTRA_STATUS_MESSAGE` e `EXTRA_PACKAGE_NAME` (via `send_pending`, `0.20.0+135`).
- [x] Apps entregues em vários APKs ([ADR 119](../docs/decisions/decisoes.md#adr-119--app-entregue-em-vários-apks), `0.23.64+222`). [Evidência](evidencias/205/README.md).
- [x] App atualizado abre com os dados da versão anterior ([ADR 120](../docs/decisions/decisoes.md#adr-120--atualização-troca-o-código-e-mantém-os-dados), `0.23.64+222`).
- [ ] `MY_PACKAGE_REPLACED` na primeira abertura depois da atualização.
- [ ] Confirmar um conjunto com clique real no Aether Installer, inclusive arrastando a pasta.
- [ ] Conjunto e atualização comparados com o Android de referência na suíte diferencial.

### Fase 3 — Procedência, atualizações elegíveis e integração macOS (em andamento · 0.20.0+135)

- [x] Modelo `InstallSource` em `package::authority::Installed` e serialização fiel em `PackageManager.getInstallerPackageName()` (`53`) e `PackageManager.getInstallSourceInfo()` (`54`) (`0.20.0+135`).
- [x] Política pura `silent_update_eligible()` impondo todas as 8 condições do Android 15 r1 / ADR 107 para `UPDATE_PACKAGES_WITHOUT_USER_ACTION` (primeira instalação nunca silenciosa; testes cobrindo os 8 controles negativos).
- [x] Persistência de `InstallSource` no manifesto `.aet` (`schema 1.2`, opcional e retrocompatível com `1.0`/`1.1`) lida em `regime.rs` e `neighbors.rs` (`0.22.3+142`).
- [x] Atualizações de apps existentes in-place (`update_in_place` + `aether install --update --installer <pkg> --package-source <N>`): preserva `instance_id`, `data/`, `permissions-v1`, avança `generation` para `package/<n>/base.apk`, verifica continuidade de assinatura/lineage (recusa troca de assinante) e recusa downgrade (`0.22.3+142`).
- [x] Ingestão automática de atualizações elegíveis via `PackageInstaller.commit` -> `update_in_place` (e atualização do bundle `Aether Installer.app` para oferecer `--update` com consentimento explícito; entregue em `0.22.5+144`).
- [x] `android.permission.UPDATE_PACKAGES_WITHOUT_USER_ACTION`: elegível **somente** quando (validado em `silent_update_eligible()` + `Others::silent_update` em `0.22.5+144`):
  - o chamador declara `REQUEST_INSTALL_PACKAGES` e `UPDATE_PACKAGES_WITHOUT_USER_ACTION`;
  - o usuário habilitou **"Permitir desta fonte"** para o chamador;
  - o app alvo já está instalado e tem o mesmo instalador / `updateOwnerPackageName` (e assinatura idêntica);
  - `SessionParams.requireUserAction == USER_ACTION_NOT_REQUIRED` e `targetSdk` atende às regras do Android 15 (AOSP).
  - **Primeira instalação nunca é silenciosa**, mesmo com essas permissões.
- [ ] Geração completa pelo pipeline oficial (`core/app/activity` + `Aether Installer`): bundle `.app`, ícone, registro Finder/Spotlight/Dock e visibilidade no Aether Settings.
- [x] Consulta de pacotes instalados respeitando `<queries>` e `QUERY_ALL_PACKAGES` ([AET-200](200-servicos-entre-apps.md)): `IPackageManager.getInstalledPackages` (`36`) e `getInstalledApplications` (`39`) entregues em `0.22.2+141` via `Others::visible_packages` / `Neighbors::visible_packages` (`package::sees`), junto de `android:visibleToInstantApps` em `<service>`/`<receiver>`/`<provider>` e correção de colisão do nó `PACKAGE_INSTALLER_NODE` (`1 << 36`).

## Controles negativos

1. App sem `REQUEST_INSTALL_PACKAGES` chamando `canRequestPackageInstalls()` recebe `SecurityException`.
2. App consultando `canRequestPackageInstalls()` de outro UID recebe `SecurityException`.
3. App com `REQUEST_INSTALL_PACKAGES` não permitido recebe `false` em `canRequestPackageInstalls()` e `MODE_DEFAULT` (`3`) no op `66`.
4. `REQUEST_INSTALL_PACKAGES` nunca aparece como concedido em `checkPermission` (é acesso especial).
5. Na Fase 2/3: primeira instalação sem consentimento do usuário é recusada/encaminhada ao Aether Installer (`STATUS_PENDING_USER_ACTION`).
6. Na Fase 2/3: atualização com assinatura diferente ou originada de outro instalador com `USER_ACTION_NOT_REQUIRED` é recusada ou exige confirmação explícita.
7. Na Fase 2/3: APK inválido, path traversal, split inconsistente ou `content://` sem grant falha com status real do `PackageInstaller`.
8. Em `launcher.rs`: atributo realmente desconhecido ou duplicado em `<activity>` continua recusado.

## Critérios de aceite

- [x] Fase 1 implementada com testes unitários positivos e negativos (`permissions`, `app_ops`, `package::authority`, `launcher`, `settings`).
- [x] Acesso especial **"Instalar apps desconhecidos"** / **"Permitir desta fonte"** visível no Aether Settings e equivalente na CLI.
- [x] Fase 2 e Fase 3 estrutural implementadas (`0.18.0+133` a `0.22.5+144`): `ACTION_INSTALL_PACKAGE`/`ACTION_VIEW` (`content://`), `IPackageInstaller`/`Session` + `IntentSender` callbacks, `.aet` schema `1.2` `install_source`, `update_in_place` verificado, atualização silenciosa elegível (`UPDATE_PACKAGES_WITHOUT_USER_ACTION` via `Others::silent_update`), validação multi-split, procedência `.aether-source.json` e UI de atualização com consentimento no **Aether Installer** (`Aether Installer.app` compilado e assinado).
- [ ] Validação real com **Uptodown** (instalar um app de teste e atualizar, gerando `.app` completo).
- [x] **Defeito corrigido na `0.23.53+211`.** A janela apagava a contagem de arquivos ao receber o pedido 16 e logo depois a exigia. Pela leitura do código, ela recusava sempre. Atingia abrir um APK a partir de um app e a sessão de instalação das lojas. A regra agora tem vetores no Swift e no Rust.
- [ ] Prova real dessa correção, com clique em um app e o Aether Installer resolvido. Precisa do Mac desbloqueado e da janela em primeiro plano.
  - A sonda está em `tests/fixtures/install-probe`. Já observado em 27/12/2026: sem a permissão, o pedido espera o consentimento e nada é instalado. Com ela, `canRequestPackageInstalls` responde verdadeiro. A tentativa com clique parou porque o Mac bloqueou, e não conta.
  - Limite observado: a CLI só aceita o nome completo da permissão especial. Com `REQUEST_INSTALL_PACKAGES` curto, responde que o app não a pede.
- [ ] Validação real com **F-Droid** e outra loja compatível (em `0.23.14+172`, `activity-a0b4f851c7f59ef7a67c9ba741d1d670`, F-Droid 2.0.3 baixou `79,5 MB` de `https://f-droid.org/repo/index-v2.json` em `2,6 s`, gravou `5169/5169` apps com `RepoUpdateWorker` `SUCCESS` e iniciou ícones HTTPS; em `0.23.15+173`, `activity-75737ce45fb1baf3c5ae6691981de3b7`, apresentou `1304` quadros Metal com zero `unknown`/`unanswered`/`FATAL`/`BadParcelable` e `2112/5169` em `--hold 25`; resta provar instalação e atualização de um app real pela interface).
- [ ] Baseline da M00 preservada no encerramento.

## Dependências externas

- Login Google dentro do Uptodown depende do **microG** ([AET-187](187-ecossistema-google.md), [ADR 104](../docs/decisions/decisoes.md#adr-104--provedor-dos-serviços-google)), fora do escopo da AET-205.
