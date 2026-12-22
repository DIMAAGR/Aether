# Aplicativos, modos de uso e integração com o host

**Decisão de 21/12.** O [ADR 093](../decisions/decisoes.md#adr-093--instalação-local-em-pasta-e-launcher-no-macos) atualiza as propostas abaixo. O build 99 publica o diretório em `~/Library/Application Support/Aether/Applications/<pacote>.aet` e o launcher em `~/Applications`. O volume Android, a revogação e a autorização continuam separados.

**Proposta**, com as decisões aprovadas registradas nos ADRs [009](../decisions/decisoes.md#adr-009--container-de-aplicativo-aet-e-integração-com-o-host) e [010](../decisions/decisoes.md#adr-010--modos-de-uso-sobre-um-único-runtime). Este documento planeja como apps Android são instalados, guardados, executados e integrados ao host, para usuários finais, desenvolvedores e automação. Nada aqui está implementado. A prioridade de implementação continua sendo o marco atual ([MARCOS](../../MARCOS.md)).

Os rótulos seguem as [decisões arquiteturais](../decisions/decisoes.md): **fato com fonte**, **decisão aprovada**, **proposta**, **hipótese** e **questão aberta**.

## 1. Princípio: interfaces sobre um único runtime

**Decisão aprovada.** O runtime do Aether não depende do instalador gráfico, do Finder, do Launch Services, de launchers `.app`, de confirmações gráficas nem de um container `.aet`. Esses mecanismos são interfaces de uso e de armazenamento. Uma sessão precisa apenas de:

- os pacotes Android a executar;
- um ambiente com raiz de dados explícita;
- uma decisão de autorização.

```text
Consumer          Developer              Automation
Finder, instalador,  ADB, flutter run,     CLI, headless,
.aet, .app           IDE, hot reload       resultados estruturados
        \                |                    /
         Gerenciamento de aplicativos (core/app)
         instalação, atualização, ambientes, sessões, política
                         |
         Runtime: subsistemas (execution, linux, android, graphics, environment)
                         |
         Platform: macOS hoje, Windows depois
```

As dependências apontam só para baixo. Nenhum subsistema importa código de interface, e o mesmo fluxo de instalação ou execução atende às três modalidades. As modalidades não são três runtimes: diferem na interface de entrada, no tipo de ambiente e na política aplicada.

| Modo | Público | Interfaces | Ambiente típico | Política típica |
| --- | --- | --- | --- | --- |
| Consumer | Quem usa apps | Instalador, Finder, `.aet`, `.app`, gerenciamento gráfico | Persistente (container AET) | Assinatura verificada e admissão do perfil |
| Developer | Quem desenvolve, em especial com Flutter | ADB, Flutter Tools, VS Code, Android Studio, CLI | Reutilizável ou descartável | Deployment autorizado por chave e builds de debug restritos ao ambiente de desenvolvimento |
| Automation | Testes e CI/CD | CLI, saída estruturada, execução headless | Descartável | Autorização explícita na configuração, sem interação |

## 2. Elementos

| Elemento | O que é | Obrigatório para executar? |
| --- | --- | --- |
| Pacote Android (`.apk`, splits) | Artefato original do desenvolvedor, preservado sem alterações | Sim |
| Ambiente | Raiz de dados e configuração de um app: descartável, reutilizável ou persistente | Sim, em uma das três formas |
| Container AET (`.aet`) | Forma persistente e portátil de um ambiente com o pacote instalado | Não |
| Sessão do ambiente | Composição supervisionada das capacidades comuns aos consumidores autorizados ([ADR 031](../decisions/decisoes.md#adr-031--ciclo-de-vida-por-ambiente-e-por-consumidor)) | Uma ativação do ambiente |
| Execução do app | Processo e recursos privados ligados à sessão | Até a saída ou falha dessa execução |
| Launcher nativo (`.app`) | Atalho do host que localiza um container e pede ao Aether para executá-lo | Não |
| Runtime compartilhado | Executável do Aether e componentes Android selecionados, uma única cópia por instalação do Aether | Sim |

O app Android nunca é recompilado como app do host. O `.app` só integra e inicia, e o `.aet` não contém o runtime.

### Ambientes

| Tipo | Vida | Uso |
| --- | --- | --- |
| Descartável | Criado para uma sessão e apagado ao fim, inclusive após falha, por limpeza do supervisor ou na próxima inicialização | `probe`, testes, CI, `aether run app.apk` sem instalar |
| Reutilizável | Nomeado e mantido entre sessões, sem forma de container | Iterações de desenvolvimento, deploy por ADB |
| Persistente | Container AET instalado | Uso final, exportação e importação |

**Proposta.** O primeiro app executado no M05 roda em ambiente descartável. Instalar é acrescentar persistência ao mesmo ambiente, não um caminho de execução separado. O `aether probe` continua como diagnóstico independente, sem instalação nem ambiente persistente.

## 3. Responsabilidades

| Camada | Responsabilidade | Onde |
| --- | --- | --- |
| Pacote Android | Identidade (pacote, versão, signatário), verificação de assinatura, inventário, splits, resolução de componentes | `subsystems/android/package` (já existe o inventário) |
| Ambiente | Ambientes descartáveis, reutilizáveis e persistentes, layout e schema do container, índice de apps instalados, transações, migrações | `subsystems/environment`, criado com a primeira tarefa que precisar dele |
| Composição | Fluxos de instalar, atualizar, executar, parar, remover, exportar e importar. Política por modo e decisão de autorização | `core/app` |
| Plataforma | Tipos de arquivo, eventos de abertura, launchers, bookmarks, troca atômica de diretórios, travas, janela do instalador | `platforms/macos`, e depois `platforms/windows` |
| Ferramentas genéricas | Codecs (ZIP, JSON), somas e hashes | `shared` |
| Pontos de entrada | CLI, Aether.app (GUI e receptor de eventos) e endpoint de ferramentas Android | `src/interfaces/cli` e novos pontos de entrada conforme as tarefas |

Nenhum subsistema novo é criado antes de uma tarefa precisar dele ([RULES](../../RULES.md#subsistemas-e-plataforma)). Os cinco grupos do core são preservados.

### Aplicação do QGK

Segue o [QGK no Aether](qgk.md) e o [ADR 008](../decisions/decisoes.md#adr-008--aplicar-o-qgk-ao-comportamento-por-posse-tipos-e-composição):

- **Resolver uma vez.** A validação e o inventário feitos na instalação ficam registrados no container e são reaproveitados na execução. Só são refeitos quando o artefato muda ([AET-071](../../tasks/071-reuso-analise-apk.md)).
- **Índice de domínio.** A lista de apps instalados é um índice específico do ambiente, não um QMAP genérico.
- **Escopos.** A execução detém a trava do seu container. A sessão do ambiente detém a autoridade sobre o estado comum até a saída do último consumidor e a conclusão da limpeza. Câmera, GPU e áudio são adquiridos sob demanda.
- **Posse explícita.** Transações de instalação e atualização são tipos donos da área de preparação. O descarte desfaz a transação, mas a recuperação na próxima abertura é obrigatória, porque um `Drop` não roda após um crash.
- **Disponibilidade não é autorização.** Um app instalado não está automaticamente autorizado a executar (seção 8).
- **Upstream First.** A visão do pacote para o código Android (PackageManager, caminhos de dados) vem do comportamento upstream. O manifest do container é estado do host e não substitui o PackageManagerService (questão aberta QA3).

## 4. Container AET

**Proposta.** O container é um diretório com extensão `.aet`, independente de plataforma, com o layout abaixo. A versão implementada é a [especificação v1](container-aet.md). Esta seção guarda a proposta de origem.

```text
Application.aet/
├── manifest.json        identidade, schema, hashes, geração ativa, origem
├── package/             APK base e splits originais, imutáveis por geração
│   ├── base.apk
│   └── splits/
├── native/              bibliotecas extraídas, só quando o APK exigir (extractNativeLibs)
├── data/                dados persistentes do app (files, databases, shared_prefs)
├── metadata/            rótulo, ícone em formato do host, inventário e transações
├── resources/           recursos derivados para o host; os do app continuam no APK
└── runtime/             caches descartáveis vinculados à revisão do runtime
```

| Área | Mutável | Exportada | Verificação |
| --- | --- | --- | --- |
| `manifest.json` | Só por transação | Sim | Schema e coerência com o APK |
| `package/` | Não. Uma atualização cria outra geração. | Sim | SHA-256 e assinatura APK |
| `native/` | Não, derivada de `package/` | Não (regenerável) | Hash relativo ao APK de origem |
| `data/` | Sim, pelo app | Só com opção explícita | Nenhuma de conteúdo. Caminhos e permissões. |
| `metadata/`, `resources/` | Por transação | Sim | Derivados do APK |
| `runtime/` | Sim | Não | Descartável. Invalidado pela revisão do runtime e dos artefatos. |

**Campos propostos do manifest:**

- `schema` (maior.menor);
- `instance_id` (UUID estável entre atualizações);
- `package`, `version_code`, `version_name`;
- signatários (SHA-256 dos certificados) e linhagem v3;
- ABIs;
- geração ativa e hashes dos APKs;
- data e origem da instalação;
- perfil de runtime exigido.

**O que fica fora do container:** o runtime, os componentes Android compartilhados, as chaves de autorização de desenvolvimento e o índice de instalados. Nada do runtime é duplicado por app.

**Fatos que orientam o layout:**

- Com `android:extractNativeLibs="false"`, as bibliotecas ficam sem compressão no APK e são carregadas diretamente dele ([application element](https://developer.android.com/guide/topics/manifest/application-element)). Nesse caso, `native/` fica vazio.
- O AOSP separa o APK instalado dos dados do app.

**Proposta:** manter essa separação dentro do container, com `package/` imutável e `data/` mutável.

### Atualização e recuperação

**Proposta.** Cada atualização grava uma nova geração em uma área de preparação do container, verifica, e troca o `manifest.json` por renomeação atômica de arquivo. Gerações antigas são removidas depois da troca. O mecanismo é portável. No APFS existe ainda `renamex_np` com `RENAME_SWAP` para troca atômica de diretórios (fato com fonte: `sys/stdio.h` do SDK).

Na abertura, uma área de preparação sem manifest confirmado é descartada. Um container nunca mistura gerações.

Instalação e execução concorrentes são coordenadas por uma trava por container:

- a sessão segura a trava compartilhada;
- a atualização e a remoção exigem a trava exclusiva.

**Hipótese a validar:** a trava é liberada pelo kernel quando o processo termina, inclusive por crash.

## 5. Integração com o macOS

No [ADR 093](../decisions/decisoes.md#adr-093--instalação-local-em-pasta-e-launcher-no-macos), a CLI publica o APK autenticado e o manifesto em `~/Library/Application Support/Aether/Applications/<pacote>.aet/` e o launcher em `~/Applications/`. O perfil comum continua sob propriedade do núcleo. A preparação local de um pacote admitido cria o volume e os registros de identidade em uma pasta temporária privada, publicando `runtime/` dentro de `.aet` somente ao final. A abertura pode repetir uma preparação ausente. Reutiliza volumes anteriores e preserva conflitos para diagnóstico. A instalação não inicia ART, não antecipa serviços nem concede autorização de execução.

O ícone é extraído do APK na instalação e faz parte da assinatura do launcher. Somente o launcher ou o apresentador da CLI assume o Dock. O recibo de apresentação de conteúdo pelo Metal encerra o indicador de carregamento. A associação de APKs a um instalador gráfico permanece futura.

**Decisão aprovada.** O macOS não precisa tratar o `.aet` como `.app`. Ele precisa saber que o Aether é o app que abre `.apk` e `.aet`.

| Ação do usuário | Comportamento |
| --- | --- |
| Duplo clique em `.apk` | Abre a confirmação de instalação do Aether, quando ele é o handler padrão. Nada é instalado nem executado sem confirmação. |
| Duplo clique em `.aet` | O Aether valida o container e inicia o app, sem depender de launcher. |
| Duplo clique em `.app` gerado | O launcher localiza o container e pede ao Aether para executá-lo. |
| `open app.apk`, `open App.aet`, `aether ...` | Mesmos fluxos pelo terminal |

**Fatos com fonte:**

- `UTExportedTypeDeclarations` declara tipos que o app define, e `UTImportedTypeDeclarations` declara tipos de terceiros que o app usa ([declaração de UTIs](https://developer.apple.com/library/archive/documentation/FileManagement/Conceptual/understanding_utis/understand_utis_declare/understand_utis_declare.html)).
- `com.apple.package` é "um diretório apresentado como arquivo", enquanto um bundle tem hierarquia lida por `CFBundle` (`UTCoreTypes.h` do SDK).
- `CFBundleDocumentTypes` associa tipos ao app. Os papéis possíveis são `Editor`, `Viewer`, `Shell` e `None`, e as prioridades são `Owner`, `Default`, `Alternate` e `None`. `LSTypeIsPackage` é ignorado quando há `LSItemContentTypes` ([chaves Core Foundation](https://developer.apple.com/library/archive/documentation/General/Reference/InfoPlistKeyReference/Articles/CoreFoundationKeys.html)).
- Arquivos abertos chegam ao app pelo Apple Event `kAEOpenDocuments` (`'odoc'`). Em AppKit, são entregues por `application:openURLs:` (macOS 10.13+), que substitui `application:openFiles:` (`NSApplication.h`, `AppleEvents.h`).
- `NSWorkspace setDefaultApplicationAtURL:toOpenContentType:` (macOS 12+) define o handler padrão, e "alguns tipos exigem consentimento do usuário". `URLForApplicationWithBundleIdentifier:` localiza um app pelo identificador (`NSWorkspace.h`).
- Bookmarks de URL (`bookmarkDataWithOptions:`) e a chave `NSURLIsExcludedFromBackupKey` existem no Foundation (`NSURL.h`).

**Proposta para o Info.plist do Aether.app:**

- **`.aet`:** tipo exportado, por exemplo `<prefixo>.aet-container`, conforme a `com.apple.package` e `public.composite-content`, extensão `aet`. Papel `Viewer`, prioridade `Owner`. O Finder o mostra como um item, com "Mostrar Conteúdo do Pacote".
- **`.apk`:** tipo importado, pois o formato não é da Apple nem do Aether. Extensão `apk`, MIME `application/vnd.android.package-archive` e conformidade com `com.pkware.zip-archive`. Papel `Viewer`, prioridade `Alternate` ou `Default`. O identificador e o MIME ainda precisam de fonte (QA6).
- **Handler padrão:** só por ação do usuário, com o consentimento que o sistema exigir.

O Aether.app recebe os eventos de abertura e encaminha cada URL para `core/app`. O instalador mostra:

- identidade (pacote, rótulo, ícone);
- versão;
- assinatura (signatário, esquema e situação da verificação);
- ABIs;
- compatibilidade conhecida, em três estados (verificado, incompatível, indeterminado), na linha da [AET-021](../../tasks/021-diagnostico-doctor.md);
- se a execução está autorizada pela política.

**Launcher `.app` (proposta e hipóteses):**

- **Identificador de bundle:** derivado do pacote Android, trocando `_` por `-`. A troca é injetiva, porque nomes de pacote Android não admitem `-`. O identificador do container (`instance_id`) fica no Info.plist do launcher, e não um caminho absoluto.
- **Executável:** um stub pequeno que localiza o Aether pelo identificador de bundle e o container pelo índice (bookmark no macOS), com o caminho apenas como dica.
- **Ícone:** convertido dos recursos Android. Ícones adaptativos e vetoriais exigem renderização (QA8).
- **Identidade no Dock (hipótese):** o Dock mostra o processo dono da janela. Para o app aparecer com nome e ícone próprios, a janela precisa pertencer a um processo do bundle do launcher. Sem launcher, a execução direta de `.aet` aparece como Aether.
- **Assinatura (hipótese a confirmar):** código nativo arm64 precisa de assinatura, ao menos ad-hoc, para executar no Apple Silicon. Alterar o Info.plist depois de assinar invalida o selo do bundle. O launcher gerado precisa ser assinado localmente na geração.
- **Ciclo de vida:** opcional, regenerado em atualizações e removido na desinstalação. Apagá-lo não afeta o container.

Spotlight e Dock indexam e exibem launchers em `~/Applications` (a verificar com `mdfind`). Para `.aet`, um importador Spotlight é opcional.

### Windows

**Hipótese.** As associações equivalentes usam ProgIDs no registro. O Windows não apresenta diretórios como arquivos, então o container no Windows exige outra representação: arquivo único, atalho para o diretório ou extensão do shell (QA2). O formato lógico do container, isto é, o layout, o manifest e as regras de validação, permanece o mesmo. A decisão fica para o perfil Windows ([AET-057](../../tasks/057-windows-arquitetura.md)).

## 6. Desenvolvimento e automação

O objetivo é que `adb devices`, `adb install`, `adb shell`, `adb logcat`, `flutter devices`, `flutter run` e `flutter attach` funcionem com o Aether como dispositivo Android. Para isso, nem o Flutter SDK nem o projeto do desenvolvedor devem precisar de alterações, e o Aether não deve fingir capacidades que não demonstrou. Os detalhes de ADB, as hipóteses de reaproveitamento do upstream e as etapas estão em [Ferramentas Android](../research/ferramentas-android.md).

**Proposta:**

- O endpoint de ferramentas Android é outro ponto de entrada sobre os mesmos fluxos:
  - `adb install` cai na instalação ([AET-074](../../tasks/074-instalacao-aet.md)) ou em um ambiente reutilizável;
  - `am start` cai na execução da sessão;
  - `logcat` e `forward` caem nos canais da sessão.
- O deploy incremental reaproveita a validação e a extração em cache, vinculadas ao hash do artefato. A atualização frequente usa o mesmo caminho atômico da atualização persistente.
- A execução headless é a base da automação. O resultado estruturado da CLI é versionado quando um consumidor provar a necessidade ([AET-055](../../tasks/055-integracao-externa.md)).

## 7. Desempenho

**Questão aberta, sem afirmação de superioridade.** O Aether pode ser mais rápido que o emulador Android no ciclo de desenvolvimento. Isso só será afirmado com medições reproduzíveis contra o Android Emulator oficial e um dispositivo físico, com o mesmo APK, a mesma versão de SDK e o mesmo hardware.

| Métrica | Tarefa |
| --- | --- |
| Inicialização fria e quente da sessão | [AET-043](../../tasks/043-bench-sessao.md), [AET-088](../../tasks/088-bench-ciclo-dev.md) |
| Latência de instalação, de inicialização do app e de hot reload | [AET-088](../../tasks/088-bench-ciclo-dev.md) |
| Memória ociosa e por app | [AET-043](../../tasks/043-bench-sessao.md), [AET-088](../../tasks/088-bench-ciclo-dev.md) |
| Reaproveitamento de sessão, cache e ativação sob demanda | [AET-044](../../tasks/044-ativacao-e-cache.md) |
| Execução ARM64 e renderização | [AET-042](../../tasks/042-bench-arm64.md), [AET-034](../../tasks/034-graficos-gles.md), [AET-035](../../tasks/035-graficos-vulkan.md) |
| Comparação entre runtimes | [AET-064](../../tasks/064-bench-comparativo.md) |

## 8. Segurança e autorização

**Decisão aprovada:**

- O formato AET não é uma sandbox.
- Os modos Developer e Automation não desligam verificações.
- APKs não confiáveis não executam antes de existir uma fronteira de isolamento validada pelo host ([AET-062](../../tasks/062-admissao-apks-terceiros.md)).

| Conceito | O que garante | O que não garante |
| --- | --- | --- |
| Assinatura do APK ([AET-073](../../tasks/073-assinatura-apk.md)) | Integridade e identidade do signatário; continuidade em atualizações | Que o código seja seguro |
| Autorização de deployment ([AET-083](../../tasks/083-politica-de-modos.md)) | Que a ferramenta que instala ou depura foi autorizada para aquele ambiente | Isolamento |
| Permissões Android | O contrato que o app espera | Restrição real no host |
| Isolamento do host ([AET-037](../../tasks/037-perfil-runner-macos.md) a [AET-040](../../tasks/040-perfis-e-limites.md)) | Negação efetiva de arquivos, rede e IPC | Nada sem os testes de acesso permitido e negado |

**Riscos e controles planejados:**

- **Caminhos:** apenas relativos, sem `..`, sem links simbólicos para fora do container e sem nomes reservados. Valem para container, importação e extração.
- **Descompressão:** limites por entrada e totais, como no inventário ([AET-020](../../tasks/020-inventario-apk.md)).
- **Container manipulado por fora:** hashes conferidos na instalação, na importação e quando os metadados do arquivo mudam. A assinatura APK é verificada de novo.
  - Uma pessoa com escrita no diretório também pode reescrever o manifest. Proteger o manifest com uma chave do usuário no Keychain é a questão aberta QA4.
- **Cópia de container:** um `instance_id` duplicado é detectado na abertura e tratado como importação.
- **Dados sensíveis:**
  - `data/` com permissões restritas ao usuário;
  - `runtime/` excluído de backup;
  - exportação de dados apenas sob pedido explícito;
  - logs sem conteúdo de `data/`.
- **Instalação silenciosa:** inexistente. No modo Consumer há confirmação. Nos modos Developer e Automation, só ferramentas autorizadas instalam (chave ou configuração explícita).
- **Builds de debug:** restritos a ambientes de desenvolvimento e nunca promovidos a containers de uso final sem reinstalação.
- **Instalação sem execução de código do app:** nenhuma otimização de DEX ou código do app roda durante a instalação.

## 9. Questões abertas

| ID | Questão |
| --- | --- |
| QA1 | Onde ficam os containers por padrão: diretório gerenciado, como `~/Library/Application Support/Aether`, ou visível ao usuário, como `~/Applications/Aether`? Containers podem ser movidos livremente? |
| QA2 | Representação do container no Windows (diretório, arquivo único ou extensão do shell) e formato de exportação (diretório ou arquivo único). |
| QA3 | Como o código Android vê os pacotes instalados: PackageManagerService upstream na sessão, serviço mínimo compatível ou dados gerados a partir do APK? |
| QA4 | Autenticidade do manifest contra modificação local (MAC com chave no Keychain) versus apenas detecção de corrupção. |
| QA5 | Verificação de assinatura em Rust, comparada ao `apksigner` como referência, ou reaproveitamento de código upstream (`apksig`, em Java). Política para APKs só v1 e para a v3.1. |
| QA6 | Identificador UTI e MIME do APK. Nenhuma fonte oficial confirmada. |
| QA7 | Processo dono da janela: launcher, sessão filha ou Aether.app. Efeito no Dock, no foco e no encerramento. |
| QA8 | Pipeline de ícones a partir de recursos Android (PNG por densidade, ícone adaptativo, vetor). |
| QA9 | Instalações por ADB criam container AET ou ambiente reutilizável, e como promovê-las. |
| QA10 | Lado do dispositivo do ADB: `adbd` upstream dentro da sessão ou endpoint próprio, e como servir `pm`, `am` e `cmd`, que no Android dependem de serviços do framework. |

## 10. Caminhos críticos

**Primeiro app instalado e executado (headless).** O caminho crítico é o runtime, não a instalação:

```text
M01 → M02 → M03 → (M04 se o app usar JNI) → AET-027 → AET-028 → AET-029 → AET-030 → AET-031
                                                                    AET-030 → AET-082 ─┐
AET-073 → AET-083 ─────────────────────────────────────────────────────────────────────┤
AET-072 + AET-073 → AET-074 ───────────────────────────────────────────────────────────┴→ AET-076
```

As tarefas AET-072, AET-073, AET-074 e AET-083 não dependem do runtime. Elas podem avançar em paralelo sem interromper os marcos nativos.

**Primeiro launcher macOS funcional:** o caminho acima, seguido de AET-069, AET-032 e AET-033 (janela, M06), mais AET-077 → AET-078 → AET-079.

**Primeiro `flutter run` com o Aether como dispositivo:**

```text
Runtime:  M01 … M05 → AET-032 → AET-033 (janela) → AET-025 (JNI) → AET-050 (Flutter release)
JIT:      AET-023 → AET-026 (Dart em modo JIT no debug)
Host:     AET-037 → AET-038 → AET-039 (com AET-029) → AET-046
Ferram.:  AET-084 (inventário, cedo) → AET-047 → AET-085 → AET-048 → AET-049 → AET-051
Política: AET-073 → AET-083 → AET-047
```

A AET-084, que inventaria o protocolo e os comandos usados pelo `flutter run`, depende apenas do Android de referência ([AET-004](../../tasks/004-referencia-android-16k.md)). Ela pode ser feita cedo e define o subconjunto mínimo das demais.

## 11. Comandos previstos

`inspect` para `.aet`, `install`, `list apps`, `run` e `uninstall` existem. Os demais são previstos:

- `inspect`, já existente para APK, também para `.aet`;
- `install`, `list`, `run` (pacote, `.aet` ou `.apk` em ambiente descartável) e `stop`;
- `update`, `uninstall`, `export` e `import`.

O `probe` permanece como diagnóstico experimental, sem instalação.

[Tarefas](../../tasks/README.md) · [Roadmap](../roadmap/roadmap.md) · [Arquitetura](arquitetura.md)
