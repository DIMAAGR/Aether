# AET-077 — Associar .apk e .aet ao Aether no macOS e confirmar instalações

**Estado** — Em andamento. Recorte APK antecipado por solicitação do mantenedor. A associação de .aet segue no M09.

O Aether Installer.app independente recebe documentos, seleção ou arraste. O núcleo inspeciona uma imagem limitada, verifica a assinatura e compara a identidade dos bytes na confirmação antes de publicar pela instalação normal. Sem catálogo, Studio ou execução automática. Uma confirmação por arquivo. Provar cancelamento, troca do APK, entrada inválida, abertura múltipla, registro e instalação em HOME isolado. Reversão por troca do app padrão de APK no Finder.
**Dependências** — [AET-072](072-especificacao-aet.md), [AET-073](073-assinatura-apk.md), [AET-074](074-instalacao-aet.md).  
**Marco** — [M09 · Arquivos e documentos](../docs/roadmap/roadmap.md#provas-incrementais)

## Objetivo

Registrar o Aether Installer.app para `.apk` e planejar o handler de `.aet`, apresentar o `.aet` como pacote no Finder e abrir a confirmação de instalação por duplo clique em um APK.

## Contexto

O macOS precisa saber que o Aether abre `.apk` e `.aet`; o `.aet` não é um `.app`. As chaves (`UTExportedTypeDeclarations`, `UTImportedTypeDeclarations`, `CFBundleDocumentTypes`) e os eventos de abertura (`kAEOpenDocuments`, `application:openURLs:`) estão em [Aplicativos §5](../docs/architecture/aplicativos.md#5-integração-com-o-macos).

## Escopo

- **Ponto de entrada GUI:** o bundle independente Aether Installer.app para APK.
- **Info.plist:** tipo exportado `.aet` conforme a `com.apple.package` e tipo importado `.apk`.
- **Eventos:** recebimento das aberturas na camada `platforms/macos`, encaminhadas a `core/app`.
- **Janela de confirmação:** identidade, versão, assinatura, ABIs, compatibilidade e situação da autorização. Ela chama a mesma instalação da [AET-074](074-instalacao-aet.md).
- **Abertura de `.aet` nesta tarefa:** valida e relata, e a execução fica com a [AET-078](078-abertura-aet.md).
- **Handler padrão:** oferecido pela API com consentimento do usuário.
- **Build reproduzível do bundle:** registrar o modo de assinatura.

## Fora de escopo

Executar apps, launchers e catálogo gráfico ([AET-059](059-launcher-flutter-desktop.md)).

## Critérios de aceitação

- [ ] `mdls -name kMDItemContentTypeTree` de um `.aet` inclui o tipo exportado e `com.apple.package`. O Finder mostra um item com "Mostrar Conteúdo do Pacote" (evidência registrada).
- [ ] `open -a "Aether Installer" app.apk` abre a confirmação com os dados da fixture.
- [ ] Cancelar não altera o disco. Instalar gera o mesmo container que `aether install`, exceto datas e `instance_id`.
- [ ] Nenhum código do APK executa e nenhuma instalação ocorre sem confirmação, inclusive com vários arquivos abertos de uma vez.
- [ ] Um APK inválido mostra o diagnóstico do inventário, sem instalar.

## Estratégia de testes

A lógica da instalação é testada em `core/app`. A integração usa `open -a` com raiz temporária. A interface tem roteiro manual com evidência, porque automação de UI fica fora do recorte.

## Riscos

Ponte Rust com AppKit. Gatekeeper e notarização na distribuição. Comportamento do Launch Services entre versões do macOS.

## Limitações

O identificador UTI e o MIME do APK ainda não têm fonte oficial (QA6).

## Referências

[Aplicativos e modos de uso](../docs/architecture/aplicativos.md) · [ADR 009](../docs/decisions/decisoes.md#adr-009--container-de-aplicativo-aet-e-integração-com-o-host)

## Build 106 · APK no macOS

O duplo clique abriu a revisão assinada do Notes pelo handler padrão. Abertura direta mostra a área pontilhada, botão de seleção e ⌘O. Cada documento recebe uma janela e confirmação própria. A assinatura descreve integridade, sem afirmar autoria ou compatibilidade. O destaque de permissões é informativo e parcial. O APK não executa na inspeção. A confirmação compara o SHA-256 com o arquivo lido para instalar, antes da publicação normal. O instalador local depende da CLI release no caminho gravado e do verificador Android da AET-073.

Para reproduzir a partir da raiz com um destino novo, compile a CLI com `cargo build --release --bin aether --features keystore` e rode `python3 tools/installer/bundle.py "$HOME/Applications/Aether Installer.app"`. Assinatura ad hoc local. Apenas por escolha explícita, use `xcrun swift tools/installer/associate.swift --set-default "$HOME/Applications/Aether Installer.app"` ou troque o padrão em Obter Informações no Finder.

- [Prova nativa](evidencias/077/check.swift) com `bundle.py --check-ui` e dois APKs. Abertura dupla, ícones, expansão e cancelamento verificados.
- [Confirmação](evidencias/077/confirm.py) com CLI, Calculator e Notes. ZIP truncado e substituição recusados. Apenas a confirmação correta criou pasta e launcher em HOME temporário.
- [Abertura padrão](evidencias/077/open.swift) com o APK do Notes. Janela 560 × 530 observada e encerrada sem instalar.
- Pendentes gesto físico de arraste, interação manual de ponta a ponta, associação .aet do M09 e aceite do marco.
