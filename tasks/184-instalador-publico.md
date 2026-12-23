# AET-184 — Instalador público do Aether para macOS

**Estado** · Em andamento na trilha independente das interfaces, sem condicionar o M07. O empacotador e o fluxo do GitHub existem. CLI relocável, PKG e DMG gerados. O pacote abre e reabre apps fora do checkout neste Mac. Falta a prova em outro Mac.

**Relacionadas** · [AET-167](167-distribuicao-studio.md) distribui o Studio com as mesmas identidades. [AET-182](182-configuracoes-android.md) é o app de configurações incluído no pacote. [AET-063](063-proveniencia-upstream.md) registra as licenças upstream.

## Necessidade

Quem baixa o Aether precisa de um instalador que o macOS aceite sem avisos. Isso exige um pacote assinado com Developer ID e notarizado pela Apple, com a CLI, o instalador de APKs e as configurações dentro dele.

## Fatos levantados em 22/12/2026

| Fato | Fonte |
| --- | --- |
| O runtime localiza artefatos por `env!("CARGO_MANIFEST_DIR")`, o caminho do checkout que o compilou, em 31 arquivos de `src` contando testes | busca no código |
| Os artefatos Android ficam em `target/` e não estão no repositório. Só `target/store` tem 1,9 GB e `target/m05-aosp-profile` 683 MB | medição local |
| O provedor gráfico usa o ANGLE do emulador do Android SDK | `src/core/app/activity/angle.rs` |
| A verificação de assinatura de APK usa o `apksigner.jar` do SDK Build-Tools 36.1.0 | `src/subsystems/android/package/signature.rs` |
| `Aether Installer.app`, `Aether Settings.app` e os launchers chamam a CLI pelo caminho em `AetherCLI` do `Info.plist` | `installer.swift`, `app_launcher.swift`, `interfaces/settings` |
| Este Mac não tem identidade de assinatura | `security find-identity` |

Conclusão: um pacote feito hoje instala, mas não abre apps em outro Mac.

## Partes

| Parte | Entrega | Estado |
| --- | --- | --- |
| 1. Empacotador | `tools/release/package.sh` gera um DMG com o PKG, CLI, Installer, Settings, Studio e dashboard | PKG expandido, DMG verificado |
| 2. Fluxo do GitHub | [release.yml](../.github/workflows/release.yml) identifica a versão completa no push. Com a variável `AETHER_RELEASE=on`, abre só um rascunho de release, que o mantenedor publica | Testes locais. A construção remota depende dos insumos |
| 3. Trava | `AETHER_RELEASE=1` recusa a CLI presa ao checkout e exige as identidades ou a escolha explícita `AETHER_UNSIGNED=1` | Escrita |
| 4. Runtime relocável | A CLI instalada localiza o runtime em Contents/Resources/Runtime e o Core mantém as sessões na pasta do usuário | Implementado e provado com 16 apps |
| 5. Artefatos | Conjunto mínimo por digest, com origem e licença conferidas, embutido ou baixado e verificado na primeira abertura | Base local montada. Falta concluir revisão de origem e avisos |
| 6. Gráficos e verificação de APK | ANGLE e verificador de assinatura sem depender do Android SDK do usuário | Incluídos. Revisão de distribuição pendente |
| 7. Prova | Instalação e abertura de um app em um Mac sem checkout e sem SDK | Feita neste Mac a partir do DMG, com HOME novo e sem SDK. Falta outro Mac |

## O que depende do mantenedor

Em 22/12/2026 o mantenedor informou que tem só a conta gratuita e que o instalador será gerado pelo GitHub Actions. A conta gratuita não emite Developer ID nem notariza, e compilar no GitHub não muda isso. Sem credenciais, o pacote é ad hoc, a release é identificada como sem Developer ID e o macOS pode exigir autorização do usuário. Para tirar o aviso:

- Conta paga no Apple Developer Program, com os certificados Developer ID Application e Developer ID Installer.
- Chave da App Store Connect para a notarização.
- Cadastro, no ambiente `release` do GitHub, de `MACOS_CERTIFICATES_P12`, `MACOS_CERTIFICATES_PASSWORD`, `NOTARY_KEY_P8`, `NOTARY_KEY_ID` e `NOTARY_ISSUER_ID`. Os valores nunca entram no repositório nem nos logs.

## Segurança

- Só a CLI recebe `com.apple.security.cs.allow-unsigned-executable-memory`. O código Android é copiado para memória anônima e depois passa a executável, sem nunca ser gravável e executável ao mesmo tempo. A necessidade é medida comparando a CLI com e sem a permissão.
- Validação de bibliotecas, proteção de páginas e variáveis `DYLD_*` continuam com o padrão do Hardened Runtime.
- O planejamento é somente leitura. O job de release usa o ambiente release e chaveiro temporário. O rascunho exige validar a imagem em um runner descartável. O workflow nunca publica sozinho.

## Controles negativos

- Release sem uma das identidades ou sem o perfil de notarização é recusado, salvo a escolha explícita de sair sem assinatura. Parte dos segredos cadastrada também é recusada.
- Release com a CLI que contém o caminho do checkout é recusado.
- Tag diferente da versão do `Cargo.toml` é recusada.
- O empacotador não instala nada e não altera os apps já instalados.

## Critérios de conclusão

- [ ] Pacote local instala a CLI, o instalador e as configurações com assinaturas válidas. O Aether Settings abre fora do checkout.
- [x] CLI com Hardened Runtime abre um app Android, e o resultado sem a permissão está registrado.
- [x] Runtime abre um app fora do checkout.
- [ ] Origem e licença de cada artefato distribuído registradas.
- [ ] Release gerado pelo GitHub instala em outro Mac, com o aviso e a liberação descritos nas notas.
- [ ] Com conta paga, release assinado e notarizado é aceito pelo Gatekeeper em um Mac limpo.
- [ ] Atualização e remoção preservam os apps e dados instalados.

## Resultados

**22/12/2026 · Hardened Runtime.** Mac ARM64, macOS 27, assinatura ad hoc, Unitto no QuickCore, CLI de auditoria com opção `runtime`.

| CLI | Resultado |
| --- | --- |
| Sem permissões | O `servicemanager` encerra antes da prontidão e o app não abre, saída 3 (activity-25ed72c3083ff940e2151788298c6920) |
| Só com `allow-unsigned-executable-memory` | O app abre, segue o roteiro e fecha, saída 0 e sem falha fatal (activity-8df9fffd0b9aa27930416c13cfbcb008) |

A permissão é necessária e bastou para o Unitto. Apps com o provedor gráfico ANGLE ainda não foram testados assim.

**22/12/2026 · Empacotador.** O primeiro pacote ad hoc teve as três assinaturas válidas ao ser expandido, sem instalação. O exame mostrou dois defeitos, já corrigidos no script: a CLI entrava com modo 0700, inacessível ao usuário depois de instalada pelo root, e uma CLI de outro build era aceita. As recusas por falta de identidade, por dependência do checkout e por versão divergente foram exercitadas. Falta repetir o pacote corrigido com a CLI do build 117.


## CI e imagem de disco · 23/12/2026

- Em `main`, comparar `package.version` do Cargo.toml da raiz antes e depois de cada push. Usar o último commit do push. A mudança de versão ou só de build produz uma identidade como `v0.15.0-beta+119`. As tags `v0.15.0-beta` e `v0.15.0-beta+119` convergem para a segunda. Recusar divergências e colisão com outro commit. Uma release já existente no mesmo commit é preservada.
- O acionamento manual valida sem upload. A imagem UDZO contém o PKG, também oferecido separadamente. `SHA256SUMS` cobre os dois. A assinatura Developer ID inclui o DMG e o pacote, com notarização e validação de ambos. Na ausência de credenciais Apple, informar a falta de assinatura nas notas. Configuração parcial falha.
- A CLI continua em `/Applications/Aether/Aether Installer.app/Contents/Helpers/aether`. Settings usa a mesma CLI. Studio (macOS 14+) e dashboard são ferramentas de desenvolvimento que usam um checkout. O painel de erros é compilado no launcher. Não há outro app de erros para instalar.
- A inspeção do caminho via `tools/release/portable.sh` detecta a dependência atual. A ausência da string sozinha não prova portabilidade. Manter as partes 4 a 7 como critérios da distribuição independente.

### Primeira rodada local

Mac ARM64, macOS 27.0, build 119, base 479a058f. Reproduzir com `python3 -B -m unittest discover -s tools/release`, `cargo build --release --locked --features keystore` e `tools/release/package.sh dist`. Nesta rodada a CLI local já estava compilada. Quatro testes passaram, incluindo push sem mudança, branch alheia, tags divergentes e versão inválida. YAML e sintaxe Bash conferidos. A CLI foi recusada em modo de release sem assinatura, como esperado.

O fallback de ícone sem Xcode passou a gravar o contêiner ICNS diretamente após falha do iconutil. O sips reconheceu 1024 px no ícone do Installer. Corrigida a ambiguidade de APPS ao compilar o dashboard. PKG expandido com pkgutil, assinaturas ad hoc verificadas e versões da CLI e do dashboard iguais a 0.15.0+119. Sem instalação. O ambiente local negou a criação de disco virtual até com uma pasta de teste. Falta validar hdiutil, o fluxo no GitHub e as identidades Apple. M00 e regressão integral pendentes da aprovação de encerramento.

### Plano de instalação independente · 23/12/2026

Escopo de distribuição do M07, QuickCore. Manter o build de desenvolvimento. O pacote deve resolver a base imutável a partir da CLI instalada e criar sessões por usuário com o mesmo controle de acesso dos containers. Sem configuração nova no Settings. Não aceitar overrides de ambiente para escolher código instalado. A migração afeta os workers hospedados, installd, política Binder, perfis, fontes, ativos, janela, Java com apksig e ANGLE sob demanda. Studio e dashboard têm sua própria dependência de workspace na AET-167.

1. Isolar os caminhos do build de distribuição. Preservar o modo headless e validar perfis e assinaturas. Nunca procurar o SDK pessoal como fallback.
2. Inventariar a base e admitir somente arquivos com origem, licença, avisos e digest fixados. Excluir instalações, volumes, caches de usuário, capturas de laboratório e chaves. A referência Google APIs não concede por si só autorização de redistribuição. Obter componentes de fontes redistribuíveis, inclusive JVM, apksig e ANGLE. Não baixar dependências no Mac do usuário.
3. Validar com HOME temporário, sem SDK no PATH, instalador expandido sem checkout, caso positivo de abertura, reabertura, corrupção, ausência de insumos e acesso entre apps negado. Conferir logs além do status. Exercitar DMG no runner antes da publicação. Se a matriz falhar, reter a release e preservar o artefato de diagnóstico. Reversão pelo perfil de desenvolvimento e pela versão anterior do pacote, preservando dados de usuário.

### Distribuição 0.15.0+119 · 23/12/2026

- macOS 27 arm64, Rust 1.100.1. O build de distribuição habilita `bundled-runtime`, inclui keystore e resolve o runtime ao lado da CLI. QuickCore por padrão. O desenvolvimento mantém os caminhos e regime anteriores. Studio e dashboard ainda usam checkout para funções de desenvolvimento. Dados e APKs do usuário ficam fora do bundle.
- A base local em `target/release-inputs/runtime.zip` contém 852 objetos armazenados por SHA-256 para 1.420 entradas, incluindo diretórios vazios. Digest em [runtime.sha256](../tools/release/runtime.sha256). O arquivo não entra no Git. A restauração cria inodes independentes, pois os controles de integridade recusam links físicos. A base exclui as pastas de testes, os quatro DEX M03, a biblioteca de prova Binder, sessões, volumes pessoais, caches de apps e 39.617.142 bytes repetidos de objetos sem digest literal na CLI. Essa seleção ainda precisa da bateria funcional. A geometria statfs utilizada pelo Binder vem de `data-filesystem.txt`, sem executar a prova. Os dados de identidades APEX e contextos seapp são verificados como antes.
- Insumos Android reaproveitados localmente, sem recompilação no Colab. A receita M05 e os registros de referência têm origens distintas. O export inclui os avisos das ferramentas, dos perfis AOSP e do OpenJDK. Concluir a conferência de licença por insumo antes da distribuição pública. Java privado via jlink do OpenJDK 25.0.5.1, apksig fixado e bibliotecas ANGLE conforme hashes do Core. Sem instalação de SDK no destino.
- Reprodução a partir do ZIP fixado com `cargo build --release --locked --features bundled-runtime --message-format=json-render-diagnostics`, selecionando `aether-window` no out_dir do build script. Definir `AETHER_WINDOW` e `AETHER_RUNTIME_ARCHIVE` com caminhos absolutos e executar `AETHER_RELEASE=1 AETHER_UNSIGNED=1 tools/release/package.sh dist`. A CLI alternativa de uma compilação isolada pode ser indicada em `AETHER_BUILD_CLI`. O próprio workflow mostra a variante Developer ID. A imagem usa makehybrid e convert para dispensar montagem durante a geração.
- Gerados em `target/distribution/119` o DMG (525.451.313 bytes), o PKG (527.619.658 bytes) e SHA256SUMS. Verificação hdiutil e ambos os hashes passaram. O empacotador registrou avisos de escrita negada no ambiente restrito, mas terminou com código 0. O PKG foi expandido sem instalar em /Applications. Assinaturas ad hoc verificadas pelo codesign. Seis testes de seleção/restauração passaram, além da análise sintática do YAML e Bash.
- Em HOME temporário, diretório de trabalho vazio e PATH de sistema, a CLI do PKG confirmou o Counter assinado v3 para API 35, instalou o container e criou o launcher. O APK não admitido de nome reservado foi recusado. A execução QuickCore preparou o vínculo e parou antes do primeiro quadro com saída 3. O arquivo servicemanager.stderr registra `sandbox initialization failed: Operation not permitted`. O confinamento foi preservado. Não contar abertura, reabertura, teste em outro Mac, validação dos 14 apps ou M00 como aprovados.
- O ambiente GitHub release precisa de URLs HTTPS somente para leitura em `AETHER_RUNTIME_URL` (ZIP fixado) e `AETHER_COUNTER_URL` (Counter previamente assinado, hash em signed.lock). A base e o APK não são publicados pelo workflow. Sem esses insumos, o CI para antes da publicação. O runner monta o DMG, confere o PKG, instala e exige primeiro quadro na abertura e na reabertura, além dos logs sem falha fatal. Apenas DMG, PKG e SHA256SUMS entram na release. Sem push ou publicação nesta rodada.

### Abertura provada a partir do DMG · 23/12/2026

Mac ARM64, macOS 27.0, build 119. A falha da rodada anterior reunia causas diferentes:

| Causa | Correção |
| --- | --- |
| `sandbox initialization failed` vinha do ambiente restrito em que a rodada foi executada | Nenhuma. Fora dele o confinamento liga normalmente |
| A base não tinha 12 arquivos que só são lidos quando um app abre | `runtime.py extend` acrescenta os arquivos à base fixada, e a restauração recusa uma base sem eles. São 863 objetos em 1.432 entradas, com o novo digest em [runtime.sha256](../tools/release/runtime.sha256) |
| Itens de `target/store` saíam graváveis, e o runtime os recusa | A restauração tira a escrita só deles, e o empacotador não a devolve |
| A CLI chamada por um link no PATH não achava a base | O caminho do executável é resolvido antes |
| A primeira abertura depois de instalar terminava com saída 3 | Defeito do runtime, descrito abaixo |

**Primeira abertura.** O macOS confere as bibliotecas gráficas recém-instaladas, e o app pode passar de 5 s sem responder. O despachante de entrada tratava esse limite como erro e encerrava o compositor. No r1, `onAnrLocked` só marca a janela e cancela o gesto, `canWindowReceiveMotionLocked` recusa gestos novos, e a resposta do app a devolve ao normal. O Aether passou a fazer o mesmo. O teste mostrou ainda que o canal enchia antes do limite de 64 eventos e quebrava a conexão. Agora o excedente espera numa fila, como no `startDispatchCycleLocked`.

| Processo gráfico congelado | Antes | Depois |
| --- | --- | --- |
| 3 s | abre | abre |
| 8 s | saída 3 | abre |
| 25 s | não medido | abre |

**Provas**, com o PKG extraído do DMG por `pkgutil`, HOME novo, pasta vazia, PATH do sistema e sem SDK:

- Duas instalações novas do Counter abriram e reabriram com saída 0. Na primeira, o log registrou a janela sem resposta e a recuperação, em 13 s. As demais aberturas levaram de 4 a 6 s.
- Antes da correção do despachante, com a mesma base, abriram e reabriram com quadro na tela e sem falha fatal CalcYou, Calculator++, Unitto, ConverterPRO, OpenCalculator, Currencies, McSweepy, Markor, Clock You e os Fossify Math, Notes, Clock, Calendar, File Manager e Gallery.
- Base com um arquivo alterado ou ausente: saída 3. Restaurado o arquivo: saída 0. CLI chamada por link: saída 0.
- 1249 testes aprovados, 0 falhas e 20 ignorados (`run-20261223-133518.HXZa6uMB`), com 6 testes do release. Clippy limpo no desenvolvimento e na distribuição.

**Observado, igual no desenvolvimento.** O Gallery termina com saída 3 quando o tempo de `--hold` acaba com a pergunta de permissão aberta. Com a escolha gravada, saída 0. Um HOME que passa por um atalho, como `/var`, falha com `permission denied`.

### Licenças, macOS mínimo e entrada do CI · 23/12/2026

- **Licenças.** 628 dos objetos da base são arquivos idênticos aos da imagem `google_apis_ps16k` revisão 5. 475 constam nos avisos de código aberto da própria imagem. Os 26 módulos de onde vêm outros trazem aviso próprio. Os demais são bibliotecas de interfaces do AOSP sem entrada na lista. Nenhum componente exclusivo do Google foi encontrado. Os termos do SDK (cláusula 3.5) deixam os componentes abertos sob a licença deles. É conferência técnica, não parecer jurídico. A base passou a levar esses avisos e `notices/SOURCES.txt`.
- **macOS mínimo.** O pacote aceitava o macOS 13, mas o apresentador, o instalador, `angle_display` e `check-policy` exigiam o 27, a versão do Mac que compilou. Agora são compilados para o macOS 14, o primeiro com `CADisplayLink`, e o empacotador recusa um binário que peça versão mais nova que a aceita. Falta abrir num macOS 14, 15 ou 26.
- **CI.** A base e o Counter vêm do rascunho de release citado em [base.txt](../tools/release/base.txt), visível só para quem tem escrita no repositório. Não há segredos a cadastrar. A execução manual cria o rascunho da release quando pedida.
- 1253 testes aprovados, 0 falhas e 20 ignorados (`run-20261223-154916.5ePICabb`).

- **Etapas.** `package.metadata.aether.stage` no Cargo.toml diz até onde a versão foi provada. Mudar a etapa também gera uma release nova. Só `release` sai sem a marca de pré-lançamento do GitHub.

  | Etapa | Tag | Título |
  |---|---|---|
  | `alpha` | `v0.15.0-alpha+119` | Aether 0.15.0 Alpha |
  | `beta` | `v0.15.0-beta+119` | Aether 0.15.0 Beta |
  | `pre-release` | `v0.15.0-rc+119` | Aether 0.15.0 Pre-release |
  | `release` | `v0.15.0+119` | Aether 0.15.0 |

- **Pacote local.** Gerado do commit `d2df9793`. Counter, Calculator e Notes instalaram, abriram e reabriram com HOME descartável, sem falha fatal. O PKG foi extraído, sem passar pelo Instalador do macOS. Está num rascunho de release. As etapas entraram depois e não mudam o programa.

**O que falta.** Provar em outro Mac e pelo CI. A decisão de embutir a base está no [ADR 103](../docs/decisions/decisoes.md#adr-103--base-de-execução-embutida-no-instalador), proposta.

**Beta publicado, 23/12/2026.** O mantenedor publicou o `v0.15.0-beta+119` como pré-lançamento, com o pacote feito no Mac dele. O CI ainda não provou o pacote: as execuções 51411850311 e 51415272177 terminaram sem uma máquina macOS arm64 disponível. Falta também outro Mac.
