# AET-077 — Associar .apk e .aet ao Aether no macOS e confirmar instalações

**Estado** — Planejada.  
**Dependências** — [AET-072](072-especificacao-aet.md), [AET-073](073-assinatura-apk.md), [AET-074](074-instalacao-aet.md).  
**Marco** — [M09 · Application Management](../docs/roadmap/roadmap.md#provas-incrementais)

## Objetivo

Registrar o Aether.app como handler de `.apk` e `.aet`, apresentar o `.aet` como pacote no Finder e abrir a confirmação de instalação por duplo clique em um APK.

## Contexto

O macOS precisa saber que o Aether abre `.apk` e `.aet`; o `.aet` não é um `.app`. As chaves (`UTExportedTypeDeclarations`, `UTImportedTypeDeclarations`, `CFBundleDocumentTypes`) e os eventos de abertura (`kAEOpenDocuments`, `application:openURLs:`) estão em [Aplicativos §5](../docs/architecture/aplicativos.md#5-integração-com-o-macos).

## Escopo

- **Ponto de entrada GUI:** o bundle Aether.app.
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
- [ ] `open -a Aether app.apk` abre a confirmação com os dados da fixture.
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
