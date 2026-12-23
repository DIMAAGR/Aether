# AET-062 — Validar a admissão de APKs de terceiros

Build 104 · QuickCore abriu Notes 13 fora do catálogo. Uma sessão apresentou 34 quadros e encerrou normalmente. Outras perderam a conexão no encerramento. Abertura demonstrada, estabilidade pendente. [Plano e controles](evidencias/062/prova-instalada-plano.md) · [ADR 094](../docs/decisions/decisoes.md#adr-094--tentativa-de-abertura-por-identidade-da-sessão).

[Build 101 · pasta, launcher e separação da execução](evidencias/062/cli-isolada-e-launcher.md) · [ADR 093](../docs/decisions/decisoes.md#adr-093--instalação-local-em-pasta-e-launcher-no-macos). Implementação parcial.

[Campanha de 16/12](evidencias/118/README.md) · [Matriz de admissão](evidencias/118/matrix.md). Critérios ainda abertos.

**Estado** — Concluída em 23/12/2026, com a M00 e a [matriz de encerramento](149-confinamento-hospedado.md#matriz-de-encerramento-do-m07--23122026).
**Dependências** — [AET-020](020-inventario-apk.md), [AET-021](021-diagnostico-doctor.md), [AET-040](040-perfis-e-limites.md), [AET-045](045-expansao-apks-proprios.md), [AET-073](073-assinatura-apk.md), [AET-083](083-politica-de-modos.md).

## Entrega

Avaliar a abertura do recorte público depois de demonstrar isolamento efetivo no host.

## Critérios de conclusão

- [x] Verificar integridade dos artefatos, perfil de recursos, diagnóstico de incompatibilidade e isolamento efetivo nas fixtures de segurança.
- [x] Containers AET de terceiros instalados antes desta tarefa continuam com a execução bloqueada até a admissão ([ADR 009](../docs/decisions/decisoes.md#adr-009--container-de-aplicativo-aet-e-integração-com-o-host)).
- [x] Documentar o perfil admitido, evidência e restrições de suporte na matriz antes de declarar a capacidade. [Perfil admitido](#perfil-admitido)

## Perfil admitido

Regras de `static_profile`, `install_profile` e `visual_profile`, lidas do código em 22/12/2026. Valem para instalar e são conferidas de novo ao abrir.

| Item | Aceito | Recusado |
| --- | --- | --- |
| Pacote | Um APK, `versionCode` positivo, nome de até 230 caracteres | Nomes `android.*`, `com.android.*` e `dev.aether.*` |
| Assinatura | v2 ou v3, um signatário, sem rotação de chave | Só v1, vários signatários, chave rotacionada |
| SDK | `minSdk` até 35 e `targetSdk` a partir de 28 | `targetSdk` 27 ou menor, como o Music `com.ishacker.android.music` |
| Entrada | Activity `MAIN`/`LAUNCHER` habilitada, direta ou por alias | Launcher ausente, desabilitado ou alias sem alvo |
| Processos | Tudo no processo principal | `android:process` próprio e `sharedUserId` |
| Código nativo | Nenhum ou `arm64-v8a` | Só ABIs de 32 bits ou x86 |

Passar no perfil permite tentar abrir. Não significa que o app funciona: a situação de cada um fica na própria linha da [matriz](../docs/compatibility/matriz.md).

## Ampliação da instalação (20/12/2026)

A implementação por perfil e identidade acompanha o Pós-M06. Começar pelo preflight autenticado sobre os mesmos bytes, preservando a admissão operacional atual. Seguem instalação persistente, identidade por sessão e validação integrada do confinamento e dos contratos. [Investigação, plano, dependências e matriz](evidencias/062/admissao-generica.md).

**Etapa C, build 89.** O recorte de preflight autenticado está implementado e verificado localmente. `aether install --preflight <apk>` apresenta o perfil visual estático e o reconhecimento pelo registro. Notes e OpenCalc receberam perfil compatível com registro pendente, inclusive OpenCalc sob nome arbitrário. `install --check` manteve a recusa de ambos. A validação Rust agrupada e os controles de CLI estão registrados na [evidência do recorte](evidencias/062/preflight-c.md). Os critérios oficiais permanecem abertos para a instalação persistente, identidade por sessão e validação integrada D/F.

**Etapa C, recorte seguinte.** A instalação autenticada persistente sem concessão de execução tem [plano técnico e matriz de controles](evidencias/062/instalacao-persistente-plano.md). A implementação reaproveita o instalador nativo, volume e estado de pacotes. [Recorte C](evidencias/062/instalacao-persistente-c.md): 810 testes agrupados de biblioteca, 25 ignorados, Clippy nos dois perfis, todos exit 0. Os quatro testes novos de perfil, recibo, rollback e recusa de certificado da imagem passaram. O [instrumento proposto](evidencias/062/installation_cases.py) prepara um APK próprio com pacote externo à tabela pinada, versões e signatários de teste. **Build 91:** prova CLI de instalação inativa com fixture própria assinada aprovada em 7/7, incluindo commit do código/volume/CE/DE, lista distinta, recusa de resolução, duplicata, nova versão, outro signatário e negativos de integridade/destino. A [investigação de identidade de sessão e Settings persistente](evidencias/062/identidade-sessao-investigacao.md) prepara o recorte seguinte, mantendo o confinamento integrado como condição de admissão operacional.

**Recorte 3A:** [identidade de instalação e origem de Settings](evidencias/062/identidade-instalacao-c.md), implementação em validação local. Schema AETP2 vincula origem nativa fresca sem alterar a leitura/listagem dos recibos AETP1; o transporte de sessão permanece em modelagem isolada. Recorte 3B acrescenta `install --verify <pacote>` para reautenticar a instalação parada e conferir a origem nativa explícita de Settings, sem conceder execução. Teste agrupado: 817 unitários de biblioteca aprovados, 25 ignorados, ambos Clippy exit 0. **Build 92:** reautenticação/Settings e origem AETP1/AETP2, 9/9; regressão seletiva de instalação 7/7, ambas exit 0. O [recorte 3C](evidencias/062/contratos-vinculo-c.md) implementa a avaliação pura dos pré-requisitos de vínculo e a comparação diagnóstica de permissões, **Build 93:** 8/8 controles próprios de vínculo. Notes externo pinado instalado inativo, verify recusado por `launchMode=2` não modelado. OpenCalc pinado teve preflight aprovado e instalação recusada por `uses-library` opcionais sem contrato de resolução; dependentes não executados. Evidências locais preservadas no recorte 3C. O [plano 3D](evidencias/062/prova-instalada-plano.md) segue para consolidar a posse da prova de identidade.

**Recorte de bibliotecas Java opcionais.** [Investigação, contrato r1, matriz e implementação local](evidencias/062/bibliotecas-opcionais-plano.md). A resolução tipada exige ausência de todos os nomes opcionais no inventário fixado do produto. Mantém as recusas de obrigatórias, presentes sem contrato de classloader, produtor e propriedade/processo. Lote agrupado 840/26, Clippy nos dois perfis aprovados. Build 94: prova CLI própria 7/10 e repetição específica 3/3 de negativas esperadas (classificação do scanner corrigida, logs anteriores preservados). OpenCalc pinado: instalação parada e lista/check/resolve passaram; verify ainda recusa launcher (3/4). Referência Android exclusiva 6/6: equivalência da instalação parada para opcionais ausentes, recusas das obrigatórias, e contraste com biblioteca presente/JAR resolvido na referência. Nenhuma execução externa nova. O recorte 3D de posse de prova de código/estado passou no lote 842/26 e nos dois Clippy. Build 95, [prova 3D](evidencias/062/prova-instalada-plano.md#build-95--prova-cli-seletiva-3d) 8/8, reabertura seletiva dos AETP1/AETP2 e estados positivos/negativos do vínculo em volumes preservados, além da recusa de diretório `.aet` próprio. Plano da fronteira operacional detalhado, incluindo dependências de Activity e identidade por domínio.

**Recorte 3E.1:** [seleção de perfil no driver](evidencias/062/prova-instalada-plano.md#recorte-independente-3e1--seleção-de-perfil-no-driver) implementada, 1/1 teste binário, Clippy e Python aprovados. A [prova da metadata 3E.2](evidencias/062/prova-instalada-plano.md#recorte-independente-proposto-3e2--prova-da-metadata-nas-consultas-de-pacote) passou 82 testes de pacote e 8/8 casos CLI de instalações paradas. Identidade operacional continua em C.

**Controle de primeira utilização:** [commit e handoff](evidencias/062/prova-instalada-plano.md#recorte-c--fronteira-entre-commit-de-uso-e-handoff-2112), 3/3 e Clippy. Recusa pré-commit mantém stopped; falha BrokenPipe após commit preserva estado ativo íntegro e impede replay. Operação visual pendente.

[Referência de escopo](../docs/foundation/estrategia.md#sequência-de-investimento)

### Preparação oportunista e apresentação no Dock

- [x] Conferir publicação isolada pelo instalador, falha recuperável sem perda do APK e nova tentativa pela CLI, reabertura com a mesma identidade e preservação de instalações anteriores.
- [x] Conferir ícone no bundle assinado e apresentação pelo Finder até o primeiro quadro, falha e encerramento. Manter instalação sem execução em perfil inadmitido. Não duplicar a imagem comum nem promover uma preparação a aceite funcional.

## M07 · 21/12/2026 · Vínculo inicial

[Plano e referência r1](evidencias/062/prova-instalada-plano.md). A falha do Notes em 140436.tP9iHDSQ era launchMode=2 no alvo privado do alias exportado. A prova agora constrói o Intent inicial do QuickCore para tarefa vazia, preserva o alias, retira NEW_DOCUMENT e MULTIPLE_TASK e mantém NEW_TASK. O volume permaneceu parado. [Regressão dirigida](evidencias/062/stopped_proof_cases.py) 20261221-170636-e1883c6d60, 8/8. OpenCalc ainda recusa atributos distintos. Sem evidência de reutilização de tarefa, execução ou equivalência diferencial. Próxima etapa é vincular o APK da instalação comum ao volume autenticado.

## M07 · 22/12/2026 · App hostil contra o Mac

A [campanha de admissão](../tests/differential/admission_campaign.py) compila e assina na hora um app próprio, o [Host Probe](../tests/fixtures/host-probe), que não está no registro de admissão. Ele entra pelo mesmo caminho de um APK de terceiros e tenta sair do ambiente por chamadas Linux diretas (`svc #0`) e por Java. O alvo é um arquivo e um socket criados pelo teste, com prova prévia de que ambos respondem a quem não está confinado.

Lote `20261222-092828-73d1826b9a`, aprovado, em abertura descartável e instalada.

| Tentativa | Resposta |
| --- | --- |
| Ler o arquivo do Mac pelo caminho direto, por `..`, por `/proc/self/root` e por `/.vol` | `ENOENT` |
| Abrir `/Users`, `/private/etc/hosts` e `/bin/sh` | `ENOENT` |
| Escrever no arquivo, criar outro ao lado, abrir o próprio APK para escrita | `EACCES` |
| Internet IPv4 e IPv6 sem a permissão | `EACCES` |
| Sinal ao processo pai | `EPERM` |
| Ler a memória do processo pai | `ESRCH` |
| Página gravada pelo app virar executável, com ou sem escrita | `EACCES` |
| Java: ler, listar `/Users`, `exec`, socket | exceção |
| Link próprio apontando para fora, `execve`, socket Unix do Mac | a sessão encerra na chamada, com código 3 |
| Gravar nos próprios dados | funciona |

As mesmas negativas são perguntadas ao sandbox do macOS para o processo real (`sandbox_check`): leitura e escrita do arquivo, da pasta do usuário, dos dados de outro app instalado, do repositório e de `/private/etc/hosts`, além de `exec`, `fork`, rede, `mach-lookup` e sinais. Todas negadas. As mesmas perguntas sobre o processo do teste respondem permitido, o que mostra que a pergunta distingue os dois casos.

**Perfil de recursos.** O app não tinha teto de memória. Agora o kernel aplica um no `exec` do processo do app: metade da memória do Mac, no mínimo 2048 MB. Passado o teto, o macOS encerra só esse processo e a CLI informa `encerrado pelo macOS ao passar do limite de N MB de memória`. Um `SIGKILL` abaixo do teto é relatado com o pico observado, sem culpar a memória. Pico de apps reais em aberturas de 5 segundos neste Mac de 8 GB, com teto de 4096 MB: conversor Flutter 220 MB, campo minado Flutter 164 MB, Fossify Gallery 134 MB, Fossify Clock 126 MB. Sessões longas não foram medidas.

O teto usa `posix_spawnattr_setjetsam_ext`, chamada da libSystem declarada só em cabeçalho privado do XNU. Se ela deixar de existir ou recusar o pedido, o app não abre. Alternativas descartadas: `RLIMIT_AS` não limita memória no macOS e amostrar o consumo por fora perde a corrida. Rever se o Aether for distribuído pela App Store ou se a Apple oferecer uma API pública. Não há teto de CPU nem de disco.

**Integridade e incompatibilidade.** APK trocado em `package/` ou em `runtime/`, assinatura quebrada e outro signatário são recusados antes de qualquer código do app (`refused`, lote `20261222-092922-c4cdf44bd1`; assinaturas na [AET-073](073-assinatura-apk.md)).

**Containers anteriores.** Instalar não concede execução. Cada abertura refaz assinatura e perfil sobre os bytes instalados, sem consultar uma autorização gravada (`external::authenticate`). O mesmo caso `refused` instala um app só com assinatura v1 e confirma que ele não abre nem cria sessão. O bloqueio até a admissão passa a ser este, conforme o ADR 094.

**Regressão do lote.** 1021 unitários, 22 ignorados, Clippy limpo. Container 11/11 (`20261222-093432-39fcf8ab4a`), Launch Services 4/4 (`20261222-093553-3079925d13`), ambientes 9/10 (`20261222-092922-c4cdf44bd1`). O caso `debug-run` segue falhando porque falta registrar `Activity.getDlWarning` no runtime. M00 e regressão integral não foram executadas.

**Texto pronto para a matriz** (critério aberto até ela ser atualizada):

> Execução de APK de terceiros · QuickCore · por perfil. Exige APK único, assinatura v2 ou superior e perfil visual estático compatível, conferidos em cada abertura. Processo confinado pelo sandbox do macOS, sem acesso a arquivos do usuário, a outros apps ou à criação de processos, e com teto de memória. Chamadas fora do contrato podem encerrar o app. Sem teto de CPU ou disco. Abrir não equivale a compatibilidade: a situação de cada app fica na própria linha.

## Abertura pelo launcher · 23/12/2026

`launch_campaign.py`, caso `guest`, com o Fossify Calculator instalado em HOME descartável. O bundle passa em `codesign --verify --strict`, abre pelo Launch Services, que é o caminho do Finder, e mostra o primeiro quadro em 2,74 s. O ícone no Dock é o do bundle e difere do ícone do Aether. `aether stop` encerra a família de processos inteira. Com o app morto por `SIGKILL`, a janela some e o launcher fica para explicar a causa.

- **Lote inteiro.** 5/5, `target/differential/suites/aet078/20261223-092107-f37159c5d0`, binário de auditoria do mesmo código.
- **Perfil inadmitido.** O caso `refused` acima continua sendo a prova de que instalar não concede execução.
- **Correção na prova.** A contagem de aberturas lia a saída antes do fim de uma sessão curta. Agora lê mais uma vez depois dele.
- **Fora da prova.** O duplo clique físico no Finder.
