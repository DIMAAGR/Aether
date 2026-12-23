# AET-193 — Provedor de mídia

**Marco:** M07 · **Estado:** Em andamento · **Depende de:** AET-188 · **Destrava:** AET-154 (Fossify Gallery)

## Problema

O Fossify Gallery pergunta ao `MediaStore` quais pastas têm fotos. Sem provedor `media`, a tela inicial ficava vazia, mesmo com o acesso a todos os arquivos.

## Comportamento de referência

`MediaProvider` do Android 15 r1, lido no código-fonte e consultado no Android de referência com `content query` sobre as mesmas fotos.

| Contrato | No Aether |
| --- | --- |
| `files`, `images`, `video`, `audio`, `downloads` nos volumes `external` e `external_primary` | A pasta compartilhada, lida a cada pedido. Não há banco para ficar desatualizado |
| `query` com `selection`, `sortOrder`, `LIMIT` e argumentos | Executado pelo SQLite do macOS sobre uma tabela em memória, só leitura ([ADR 098](../docs/decisions/decisoes.md#adr-098--consultas-de-apps-no-sqlite-do-macos)) |
| `openFile`, `delete`, `getType`, `scan_file` | Atendidos. Apagar remove o arquivo |
| `update` | Só `_data` é aceito. Outra coluna é recusada |
| Permissão | Tudo com o acesso a todos os arquivos. Sem ele, só o que `READ_MEDIA_IMAGES`, `READ_MEDIA_VIDEO` ou `READ_MEDIA_AUDIO` libera |
| `.nomedia` e nomes ocultos | Aparecem em `files` com `media_type` 0 |

Links simbólicos nunca são seguidos, e `Android/data` e `Android/obb` ficam de fora.

## Limites

- `width`, `height`, `duration`, `datetaken` e `orientation` voltam nulos.
- Observadores são aceitos, mas nada os avisa.
- Sem `insert`, lixeira, nem mudança de nome pelo provedor. Um app com acesso a todos os arquivos faz isso pelo caminho.
- Sem miniatura de vídeo, que depende de decodificação (M08).

## Controles negativos

Instrução que não é consulta, `ATTACH`, consulta sem fim, resposta grande demais, link simbólico, caminho fora da pasta e app sem permissão.

## Critérios de conclusão

- [x] Consulta com autorizador, limite de passos e de resposta, com testes dos controles negativos.
- [x] Tela inicial do Gallery igual à do Android de referência com as mesmas fotos (activity-1bedca0c).
- [x] Pasta de 10 mil fotos consultada em menos de 50 ms (cerca de 37 ms).
- [ ] Storage Probe com uma seção de mídia, comparada com o Android de referência.
- [ ] Aviso aos observadores quando a pasta muda.
- [x] Bateria do Gallery completa na [AET-154](154-catalogo-de-compatibilidade.md#perfect-com-um-limite-de-outro-marco).
- [ ] M00 no encerramento do marco.
