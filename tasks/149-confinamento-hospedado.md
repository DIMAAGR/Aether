# AET-149 · Confinamento do worker hospedado

Planejada em 17/12/2026 no Pós-M06, por decisão do mantenedor: isolar primeiro, de forma genérica para aplicativos Android, antes de admitir o primeiro APK de terceiros. [Levantamento](../docs/research/isolamento-hospedado.md) · [AET-062](062-admissao-apks-terceiros.md) · Reaproveita [AET-037](037-perfil-runner-macos.md), [AET-038](038-isolamento-arquivos-e-rede.md) e [AET-039](039-identidade-e-isolamento-ipc.md). ADRs 009, 066, 073, 075, 076 e 077.

**Estado** — Planejada. Dependências: AET-148 (sessão em Rust) para o ponto de criação do worker no Core.

## Comportamento atual

app_worker.rs::Worker::start cria `aether __hosted linux-launch dex-high-heap … activity-thread` sem confinamento do host. O mesmo processo executa linker, ART, framework, DEX e bibliotecas nativas do APK. A ponte da Bionic media as chamadas da libc original. Uma `svc` em biblioteca de terceiro alcança o kernel Darwin com as credenciais do usuário. O perfil App Sandbox provado no M05 vive só em tools/android_session e tests/differential/host/hosted_profile.py, na prova headless.

## Comportamento esperado

O Core compõe, por sessão e aplicativo, um perfil que nega por padrão. O worker o aplica em si mesmo antes de carregar o linker, e uma falha na aplicação encerra o worker antes do código convidado. Sem bundle, contêiner, broker ou processo residente. O Core entrega recursos como descritores abertos ou como subcaminhos de leitura dos artefatos verificados. A escrita fica restrita aos dados privados do app. Rede, `fork`, `exec`, serviços Mach e IOKit ficam negados, salvo concessão nomeada e medida. Revogar continua sendo encerrar o worker e retirar os descritores. Os modos Developer e Automation não desligam o perfil.

## Proprietários

| Peça | Dono |
|---|---|
| Composição do perfil e aplicação em processo | `platforms/macos` (novo módulo de confinamento) |
| Decisão das concessões por sessão | `core/app/activity` (QuickCore, ADR 077) |
| Entrada do worker antes do linker | `hosted.rs` → `m03::child` |
| Controles negativos do convidado | fixture nativa própria do Aether Probe |

## Builds

Cada build roda a matriz da série AET-148 com as auditorias e mede a abertura (launch_cost) e o custo de `sandbox_init`. A bateria de APKs externos acompanha a cada 3 a 5 builds.

### Build 36 · perfil do worker visual

- [ ] Inventário das concessões pelo errno da camada Linux, sem aplicar o perfil, em Counter, Hello, Input e Layout.
- [ ] Módulo de plataforma: SBPL com escapes, a partir de concessões tipadas (leitura por subcaminho, escrita por subcaminho, descritores). Testes de escape e de recusa de caminhos relativos ou com `..`.
- [ ] Core decide as concessões. O worker aplica antes do linker e falha fechado.
- [ ] Testes locais: leitura permitida, externa e por link negadas, rede e `fork` negados, descritor herdado utilizável.
- [ ] Matriz, auditorias e custo de abertura com e sem o perfil no mesmo build.

### Build 37 · controles do convidado

- [ ] Biblioteca nativa de prova no APK de teste próprio: `open` externo, symlink, `connect`, `fork` e `svc` direto negados, dados privados permitidos.
- [ ] Repetir com dois aplicativos e duas sessões, com o mesmo appId em ambientes distintos (AET-039).

### Build 38 · artd e dex2oat

- [ ] Mesmo mecanismo: leitura do DEX e escrita somente do artefato de saída.

### Build 39 · admissão genérica

- [ ] Registro de admissão por digest e assinante no lugar da lista fixa de VisualFixture, com resolução de launcher pelo PackageManager, inclusive alias.
- [ ] Critérios da AET-062 e matriz de compatibilidade.

### Build 40 · calculadora

- [ ] Admitir Fossify Calculator 1.4.0 (7c5443c2…, assinante affdb124…f292).
- [ ] Bateria funcional: abertura, quadro, entrada, cálculo, persistência, fechamento e reabertura.

## Riscos e reversão

`sandbox_init` é API pública deprecada, e o SBPL não tem contrato estável. Cada versão do macOS precisa dos controles positivos e negativos na matriz. Uma concessão ampla (leitura global, rede ou Mach genérico) reprova o recorte. Reverter o módulo e a chamada juntos para o build anterior. O App Sandbox da AET-037 permanece como referência.

## Critérios de conclusão

- [ ] Worker visual hospedado confinado em produção, com falha fechada.
- [ ] Controles negativos originados no código nativo do convidado, inclusive `svc` direto.
- [ ] Custo de abertura dentro da dispersão sem perfil, ou custo publicado e aceito.
- [ ] Matrizes da série AET-148 aprovadas em cada build.
