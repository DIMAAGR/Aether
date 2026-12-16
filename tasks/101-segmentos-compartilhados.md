# AET-101 — Compartilhar segmentos imutáveis e reduzir cópias do loader

**Estado** — Condicional. Ativada se a memória residente atribuída às cópias do loader for relevante para um orçamento medido.  
**Dependências** — [AET-097](097-throughput-art.md).

Tarefa técnica de desempenho de prioridade posterior. Nenhuma tarefa funcional depende dela. [Regras da trilha](../docs/engineering/validacao.md#trilha-de-desempenho-do-runner-e-do-art)

## Entrega

Medir quanto da memória residente do convidado vem de cópias de segmentos que não mudam. Avaliar mapeá-los a partir do arquivo ou compartilhá-los, preservando as adaptações e o isolamento.

## Fatos medidos

Na fixture de memória da AET-023:

- **RssAnon antes da alocação:** cerca de 24 MiB no Aether, contra 5–6 MiB no Android.
- **Private_Dirty:** 24,6 MiB no Aether e 23,8 MiB no `android-ss`, que reloca as bibliotecas em `/data`. O `android-cmc` usa as bibliotecas já residentes da APEX e tem 6,2 MiB.
- **Origem:** o loader copia cada `PT_LOAD` para memória anônima, e por isso esse código aparece como interno na contabilidade Mach.

[Evidência](evidencias/023-apex-0004.txt)

## Questões abertas

- Que fração das páginas fica intacta após relocação e adaptação de TLS, x18 e `svc`?
- O macOS permite mapear código a partir do arquivo nesse perfil de assinatura e W^X? A política é a da [AET-037](037-perfil-runner-macos.md).
- O compartilhamento entre sessões é compatível com o isolamento da [AET-039](039-identidade-e-isolamento-ipc.md)?

## Restrições

As páginas adaptadas continuam privadas. As demais seguem W^X e publicação única em RX. A política do runner não ganha entitlements sem decisão própria.

## Critérios de conclusão

- [ ] Medir por ELF as páginas intactas e as adaptadas.
- [ ] Prototipar e medir RSS, footprint e tempo de carga, ou registrar o impedimento do host.
- [ ] Registrar a decisão. Se adotada, comprovar isolamento e falhas de escrita em páginas compartilhadas e verificar a baseline do M00.

## Extensão pós-M06 condicional · provar duplicação física

A [auditoria do Counter](../docs/research/auditoria-workers.md) encontrou 58 pares caminho/hash comuns ao managed, shell e APK. A duplicação física segue sem prova. AET-097 e AET-043 devem delimitar as regiões e marcos antes de ativar qualquer mudança.

- [ ] Cruzar manifestos com identidade de arquivos abertos e regiões VM por geração em `src/subsystems/execution/process/mod.rs:37,61–135` (art_file_relro e load). Separar segmentos originais de código adaptado, relocação, TLS, heap e regiões sujas. Usar os marcos e classes de memória da auditoria. Não compartilhar estado mutável ou somar RSS.
- [ ] Se a memória privada atribuída for relevante, comparar implementação atual com mapeamento imutável validado por versão, ABI, alinhamento, assinatura, digest e proteção. Medir footprint, memória privada, faltas e latência por pares intercalados de Counter em repouso e após encerramento. Invalidar mudanças de versão ou cache entre variantes.
- [ ] Testar hash incorreto, troca de arquivo, alinhamento e geração obsoleta, escrita recusada e revogação de um entre dois consumidores. Comparar loader, ART e lifecycle com fixtures Android. Exigir W^X e isolamento intactos, nenhuma retenção indevida e redução física acima da dispersão. Em divergência, manter mapa privado por processo. Nenhum ganho atribuído até aqui.
