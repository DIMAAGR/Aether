# Isolamento do worker hospedado

Levantamento de 17/12/2026 para a frente de confinamento ([AET-149](../../tasks/149-confinamento-hospedado.md), ADR 079) que antecede a admissão de APKs de terceiros ([AET-062](../../tasks/062-admissao-apks-terceiros.md)). Decisão do mantenedor no mesmo dia: isolar primeiro, de forma genérica para aplicativos Android e não para um APK específico. Reaproveitar as AET-037, 038 e 039. Preservar QuickCore e QGK, com concessão sob demanda, isolamento por aplicativo e revogação. Entregar em builds incrementais com as matrizes de regressão e a medição do custo. Não trocar segurança por desempenho, e não introduzir camadas de abstração nem processos residentes desnecessários. A calculadora Fossify entra depois da prova de isolamento efetivo, como primeiro caso da bateria funcional.

## Fatos com fonte

| Fato | Fonte |
|---|---|
| O worker visual hospedado é o próprio executável, `aether __hosted linux-launch dex-high-heap … activity-thread`, criado pelo Core sem confinamento do host. | [app_worker.rs](../../src/core/app/activity/app_worker.rs) `Worker::start` · [hosted.rs](../../src/hosted.rs) `run` |
| No mesmo processo rodam o linker, o ART, o framework e o DEX e as bibliotecas nativas do APK. O código nativo executa diretamente no ARM64 do host. | [m03.rs](../../tests/differential/m03.rs) `launch` · [ADR 001 a 003](../decisions/decisoes.md) |
| A Bionic original chega às chamadas de sistema pela ponte mediada. Correção de 18/12/2026: antes de publicar RX, o host reescreve todo `svc #0` de um ELF admitido para a mediação e recusa a imagem inteira se encontrar `svc` com outro imediato. Assim, um `svc #0x80` em biblioteca de terceiro não executa. O caminho que sobra até o kernel Darwin é o reuso de código do host por desvio de fluxo, coberto pelo perfil `sandbox_init`. | [AET-018](../../tasks/018-dependencias-de-syscall.md) · [AET-019](../../tasks/019-syscall-direta.md) · [library.rs](../../src/platforms/macos/thread_pointer/library.rs) · [add_svc](../../src/platforms/macos/thread_pointer/mod.rs) |
| O README registra que a separação de processos não é um sandbox completo. | [README](../../README.md#security) |
| O perfil App Sandbox da AET-037 roda o Native Probe a partir dos recursos de um bundle ad hoc e nega a cópia externa com EPERM. A CLI avulsa com App Sandbox falha em `_libsecinit_appsandbox`. Hardened Runtime nega a primeira instrução do ELF copiado. | [AET-037](../../tasks/037-perfil-runner-macos.md) |
| No lote 87b53f31 do M05, o worker ART real leu o recurso do bundle, recebeu EPERM para caminho externo direto, symlink e rede local, e EBADF no descritor excluído. O perfil exigiu clonar linker, Bionic, framework, mapper, Binder gerenciado, conectividade, EGL, fontes, perfil do WindowManager e snapshot para dentro do bundle a cada abertura. Darwin negou `fgetxattr` em diretórios externos herdados, e os caches vazios foram projetados por clone e descritor. | [hosted_profile.py](../../tests/differential/host/hosted_profile.py) · [lote integrado](../../tasks/evidencias/030-lote.md) |
| Esse perfil existe só no adaptador Python, sob `AETHER_TEST_SANDBOX_APP=1`, e só na prova headless. O caminho visual o recusa. | [session.py](../../tools/android_session/session.py) `sandbox_launch` |
| As verificações negativas do worker estão em `check_hosted_profile`, antes de o snapshot abrir arquivos. | [m03.rs](../../tests/differential/m03.rs) `check_hosted_profile` |

## Medição de viabilidade

Em 17/12/2026, macOS 27 Apple Silicon, host com load average de 26 (StorageManagement, VS Code e compilação). Fixture C avulsa no scratchpad, sem alteração do runtime. Aplicou `sandbox_init` com um perfil SBPL `(deny default)` que só concede leitura sob um diretório.

| Operação depois do perfil | Resultado |
|---|---|
| Ler arquivo sob o diretório concedido | permitido |
| Ler arquivo externo e o mesmo arquivo por symlink dentro do diretório concedido | EPERM em ambos |
| Ler descritor aberto antes do perfil | permitido |
| `socket` + `connect` para 127.0.0.1 | EPERM |
| `fork` | EPERM |
| Custo de `sandbox_init` (compilação e aplicação) | 13,6 a 32,9 ms em sete execuções |

As negações não apareceram no log unificado deste host, nem com `(with report)`. O inventário de acessos negados precisa vir do próprio runtime, pelo errno que a camada Linux recebe do host.

## Lacunas

1. O caminho hospedado de produção não tem confinamento do host. O perfil provado é um gancho de teste do adaptador.
2. O perfil provado depende de bundle assinado, ID fixo, contêiner residual em `~/Library/Containers` e clonagem de recursos a cada abertura. Ele não usa as autoridades do Core.
3. O worker recebe caminhos do host por ambiente: raiz do repositório, `target/differential`, snapshot da sessão, boot-id, APEX de papéis, perfil do WindowManager e diretórios de dados do volume. Um perfil que negue por padrão precisa dessas concessões nomeadas, de preferência como descritores abertos pelo Core.
4. As negativas atuais são verificadas pelo código Rust do worker, não por código convidado. Falta um controle originado no código nativo do APK, inclusive com `svc` direto.
5. Outros processos tratam conteúdo não confiável do APK sem confinamento: artd e dex2oat (DEX), PackageInstaller no SystemServer (manifesto) e installd (arquivos). O worker do app é o único que executa o código do APK.
6. A admissão aceita apenas os quatro digests de `VisualFixture`, com casos especiais em 23 arquivos.
7. Não há medição do custo do confinamento em sessões reais.

## Alternativas

| Mecanismo | A favor | Contra |
|---|---|---|
| `sandbox_init` com SBPL gerado pelo Core e aplicado pelo próprio worker antes de carregar o convidado | Sem bundle, assinatura, contêiner ou processo adicional. Perfil por sessão e por aplicativo. Descritores concedidos antes continuam válidos, como no QGK. Negar por padrão, inclusive rede e `fork`. | API pública deprecada. O SBPL não é documentado como contrato estável. Reavaliar a cada versão do macOS, com controles positivos e negativos na matriz. |
| App Sandbox por entitlements (AET-037 e 038) | Mecanismo suportado para distribuição. | Exige bundle e assinatura por worker, cria contêiner residual e conflita com Hardened Runtime no ELF copiado. A clonagem por abertura adiciona custo e arquivos. |
| Processo broker residente que intermedeia arquivos | Controle fino. | Processo residente e nova camada, contra a decisão do mantenedor e o ADR 076. |
| Máquina virtual (Virtualization.framework) | Isolamento forte. | Muda a arquitetura de execução nativa e o custo de memória, fora do escopo. |

Proposta, dependente de prova: `sandbox_init` com perfil gerado no Core por concessão. O App Sandbox permanece como referência da AET-037 e caminho de distribuição a reavaliar com notarização.

## Plano incremental

Cada build roda a matriz da série AET-148, as auditorias e o custo de abertura. A bateria de APKs externos acompanha a cada 3 a 5 builds.

1. **Confinamento do worker visual.** Módulo de plataforma que compõe e aplica o perfil SBPL. O Core decide as concessões por sessão, e o worker as aplica antes de carregar o linker. Leitura somente dos artefatos verificados, escrita somente nos dados privados do app, sem rede, `fork`, `exec` ou serviços Mach não concedidos. Recusa sem perfil. Medir `sandbox_init` e a abertura.
2. **Controles negativos do convidado.** Biblioteca nativa de prova no APK de teste com `open`, symlink, `connect` e `svc` direto contra recursos fora da concessão, e acesso permitido aos dados privados. Repetir com dois aplicativos e duas sessões (AET-039). Feito no [build 38](../../tasks/149-confinamento-hospedado.md#resultado-do-build-38): a sonda roda o próprio `.so` e recebe as respostas do Android de referência. O `svc #0x80` é recusado no carregamento, e cada app tem um volume restrito aos próprios diretórios CE e DE.
3. **artd e dex2oat confinados.** Mesmo perfil, com leitura do DEX e escrita somente do artefato de saída.
4. **Admissão genérica.** Trocar a lista fixa de fixtures por um registro de admissão por digest e assinante, com resolução de launcher pelo PackageManager, inclusive aliases. Critérios da AET-062.
5. **Calculadora.** Admissão do digest 7c5443c2… e bateria funcional: abertura, quadro, entrada, cálculo, persistência, fechamento e reabertura.

## Condições de revisão

Rever a escolha se o macOS retirar `sandbox_init`, se um controle negativo passar, se o custo de abertura subir acima da dispersão medida sem confinamento, ou se o confinamento exigir concessão ampla (`file-read*` global, rede ou serviços Mach genéricos).
