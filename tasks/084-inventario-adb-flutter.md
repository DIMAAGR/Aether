# AET-084 — Inventariar o protocolo ADB e os comandos usados pelo flutter run

**Estado** — Planejada.  
**Dependências** — [AET-004](004-referencia-android-16k.md).  
**Marco** — [M10 · Developer Workflow](../docs/roadmap/roadmap.md#provas-incrementais)

## Objetivo

Registrar, numa versão fixada do Android SDK e do Flutter, todas as operações que `adb devices`, `adb install`, `adb shell`, `adb logcat`, `adb forward`, `flutter devices`, `flutter run`, `flutter attach` e hot reload fazem contra um dispositivo de referência.

## Contexto

O subconjunto que o Aether precisa atender depende desse inventário, que define o escopo das tarefas AET-047, AET-085, AET-048, AET-049 e AET-051. A tarefa não depende do runtime do Aether. Hipóteses de reaproveitamento de upstream estão em [Ferramentas Android](../docs/research/ferramentas-android.md#reaproveitamento-do-adb-upstream).

## Escopo

- Captura do tráfego entre o servidor `adb` e o `adbd` no Android de referência.
- Serviços do protocolo usados (`shell`, `exec`, `abb_exec`, `sync`, `forward`, `logcat`).
- Comandos de shell e propriedades consultadas.
- Sinais de prontidão (linha do Dart VM Service no log).
- Arquivos temporários do Flutter Tools no dispositivo.
- Modo de descoberta usado: portas locais, `adb connect` ou mDNS.
- Modelo de autorização por chave.

## Fora de escopo

Implementar qualquer parte do protocolo.

## Critérios de aceitação

- [ ] O inventário lista operação, ordem, argumentos, resposta esperada e efeito de falha para `flutter run` e hot reload de um app de exemplo, com versões registradas.
- [ ] Cada operação é classificada:
  - atendida por `adbd` ou ferramenta upstream;
  - depende de serviço do framework (`pm`, `am`, `cmd`);
  - pode ser restrita.
- [ ] A questão QA10 de [Aplicativos](../docs/architecture/aplicativos.md#9-questões-abertas) recebe uma proposta com evidência.

## Estratégia de testes

Captura reproduzível com script versionado, e repetição numa segunda versão do Flutter para medir a estabilidade do inventário.

## Riscos

O inventário muda entre versões do Flutter e do SDK.

## Limitações

Vale para as versões registradas.

## Referências

[Ferramentas Android](../docs/research/ferramentas-android.md) · [AET-004](004-referencia-android-16k.md)
