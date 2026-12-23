# AET-195 — Gravar nas pastas públicas sem o acesso a todos os arquivos

**Marco:** M09 · **Estado:** Planejada · **Depende de:** AET-193

## Problema

No Android, um app sem permissão alguma pode criar arquivos em `Download`, `Pictures`, `DCIM` e nas outras pastas públicas, pelo caminho ou por `MediaStore.insert`, e continua dono deles. No Aether isso só funciona com o acesso a todos os arquivos. Um app que salva uma imagem na galeria falha.

## Evidência

[Storage Probe](evidencias/188/storage-probe-android-without.txt) sem o acesso: 27 linhas diferentes do Android de referência. Quase todas vêm daqui.

## Critérios de conclusão

- [ ] Ler `MediaProvider` e `FuseDaemon` do r1 e registrar o dono de cada arquivo criado, sem banco que fique desatualizado quando o Mac mexe na pasta.
- [ ] `insert` com `is_pending`, `RELATIVE_PATH` e `openOutputStream`.
- [ ] Criar pelo caminho só nas pastas públicas e com o tipo que o r1 aceita em cada uma.
- [ ] Controles negativos: arquivo de outro app, pasta raiz, tipo errado para a pasta e `..` no caminho.
- [ ] Storage Probe sem o acesso igual ao Android de referência nessas linhas.
