# AET-249 e AET-253 · Responsabilidades de Binder e fachadas

Base e8b1e115. macOS 27.0 arm64, rustc 1.100.1, Python 3.11.6. O [plano por método](fila_host_facades.md) identifica proprietários, consumidores, chamadas indiretas e o que deve permanecer fora do corte. Oito origens passam a 29 fontes. Cada mod.rs conserva o caminho lógico, os tipos compartilhados com estado privado e as regiões originais de teste. Métodos antes pub(super) nas folhas ganharam um nível de caminho para alcançar o mesmo ancestral. O pai reexporta os contratos necessários aos irmãos. As únicas novas fronteiras são internas.

## Instrumentação e resultados

Executado um seletor de cada vez com umask 077 restaurada, pasta temporária privada, mais de 25% de memória livre e 2 GiB de disco. Nos casos comportamentais, selecao.pilot compila fragmentos Rust de produção com dublês locais, edição 2024. Sem Binder real, segredos, rede, dispositivo, boot ou intervenção em Settings. Não houve alteração de comportamento configurável nem lançamento da bateria ou dos testes históricos. Evidência local com prefixo run-20261229- e stdout, stderr e código de saída preservados.

```sh
~/.local/share/aether-context-tools/bin/evidence-run nice -n 15 python3 -m unittest tests.reconstrucao.facade_owners.FacadeOwners.test_callback
```

Substituir o sufixo após test_ pela segunda coluna. A série HFA é da campanha de fachadas, com HFA4 e HFA12 correspondendo ao destino AET-253. Cada Red teve uma falha esperada, cada Green e Refactor um teste aprovado.

| Caso | Sufixo | Red | Green | Refactor |
|---|---|---|---|---|
| HFA1 | binder | 050512.qEvbi4CZ | 050707.h5NJBZjj | 051136.NmNUmap2 |
| HFA2 | facades | 050513.5J4IdbxJ | 050708.0KtAjzEH | 051136.6eNk0gMp |
| HFA3 | accounts | 050513.5mxcVs18 | 050708.9jIos4AH | 051136.QWpl8EeP |
| HFA4 | vault | 050513.HqDIx66w | 050708.T9eEZnOi | 051136.EqPwLBuj |
| HFA5 | audio | 050513.AzTIJjuD | 050708.ZN6Kkocu | 051137.rWzcWEOC |
| HFA6 | channels | 050513.2fcDlnzm | 050708.5Rer69fu | 051137.KfqnZeEh |
| HFA7 | connectivity | 050513.fKVIhnqb | 050708.M1sJKSjD | 051137.WNE1NAmn |
| HFA8 | media_session | 050513.sA9VaRly | 050708.ZjAs2qka | 051137.Ml9SFqzm |
| HFA9 | callback | 050841.26m4njgz | 050932.PsPJObOe | 051141.qB14oCAP |
| HFA10 | oneway | 050844.PAwtPwHt | 050934.WXDGPdGA | 051142.li9FssR4 |
| HFA11 | visibility | 050844.scjbECDG | 050935.i0mibmRZ | 051143.8Kyj5e2p |
| HFA12 | refresh | 050845.ptpxKkE5 | 050936.Z1EcyVQ9 | 051143.ZaYsKO0h |
| HFA13 | focus | 050845.UxyfZoh7 | 050936.GZd84BOh | 051144.qD4wAMCo |
| HFA14 | cancel | 050846.5vIwZGaa | 050937.tQEWvmjc | 051145.RIn40Qsf |
| HFA15 | death | 050846.2XHozfpd | 050937.udlOyT9q | 051145.pCuSDwgO |
| HFA16 | creation | 050857.sWo2zBf7 | 050938.sI9RiqjS | 051146.tfqBYudm |

- HFA1–8 exigem retirada da origem plana, uma declaração por folha e amostra de símbolos no destino. Comparam hashes dos corpos inline de Binder, rede e auxiliares cfg(test), e a declaração externa dos demais módulos de testes. Não substituem o inventário completo nem a comparação de libtest.
- HFA9 verifica slot retido, campos de identidade, resposta positiva e negativa, morte, rejeição oneway, free antes de submit e nome da projeção comum nos dois fluxos. O Red veio da projeção duplicada. Call::borrowed não estende a vida dos bytes do remetente.
- HFA10 compara o ramo real de voz com perfil simulado. Node ou code alheio deixou de consultar supports (1 → 0). Para o par válido, consulta uma vez e só lê a interface se permitido. Não altera o registro de chamada sem resposta.
- HFA11 compara as condições de SET_ACCOUNT_VISIBILITY e set_shown com mapas contados. Abaixo do teto passa de uma consulta a zero, no teto e acima continuam admitidas apenas chaves presentes. HFA12 mede directory no Vault (2 → 1 por change), inclusive edição vazia sem publicação, replay após mudança e erro de revalidação exclusiva. read_in compartilha só o Path, sem eliminar observação do índice ou lock.
- HFA13 reduz de 13 para 6 visitas em died com três ocorrências, cookie fora da faixa e repetição vazia. O cursor avança sem reordenar remoções. A busca por LOSS e a revisão de todos os handles em drop_unused foram preservadas, com efeitos diferentes. HFA14 verifica finish anterior, uma busca por cancelamento válido em vez de duas, serviço protegido e ausência. A entrada ocupada é retirada antes da chamada de apresentação.
- HFA15 observa morte compartilhada, cookie largo, ausência e falha de forget. As visitas aos quatro registros caem de seis para quatro. O handle sai uma vez mesmo com falha do envio. Em miss representável ainda há uma travessia, agora por retain. Não há evidência de menor latência nesse caso.
- HFA16 compara recusa em 100 sessões, falha em watch, sucesso, remoção da mais antiga apenas acima de 32 encerradas e ausência de duplicação de passagem (71 → 34 visitas para uma viva e 33 encerradas). Mantida a ordem original da cópia de info e dos efeitos. O recibo 050847.EDm3AapH falhou por empréstimo opaco do iterador sintético. O tipo concreto sem Drop corrigiu o dublê antes do Red válido.

## Repetições de montagem

As dez montagens ajustam caminhos, profundidade e visibilidade apenas no dublê. mounted expande as folhas sob o mesmo módulo, inclusive a substituição de home_dir antes da compilação em contas. network_source reúne os fragmentos sem observar uma interface real. Os primeiros recibos 051009.cC4jMcYw e 051013.mQ7uYZPs indicaram pub(super) de requests na raiz sintética, resolvido na projeção. 051011.PG76eRli revelou um nível extra no caminho de FIRST_SENDER_NODE em mídia, corrigido em protocol e playback. Conferidos os 58 seletores abaixo, uma execução aprovada por recibo, com o mesmo prefixo Python tests.reconstrucao e test_ antes de cada nome.

- network_payload.NetworkPayload — payload 051030.MeMVBaVb, addresses 051046.lIpQjfvI.
- audio_alarm.AudioAlarm — focus 051010.V849aijR, queue 051032.ZvyaHUZe, handles 051047.9bfjxAOi, replace 051047.1miVyVJs, remove 051048.xEywAca8, metadata 051048.EsRf5APD, rest 051049.Gng3A1AT, ended 051050.h6BD6uZf.
- facades.Facades — dispatch 051011.NIVecY5W, quota 051050.bVz4txEV, batch 051051.rCqMVdEk, clipboard 051051.kEepaETJ, callbacks 051052.9cD1vgpa, keys 051053.wBjhJlba, modes 051053.Wcs7scJk, notify_context 051054.q0Ss3Hy3.
- notifications.Notifications — groups 051012.pgvtN12N, text 051056.Wo0As1eR, actions 051056.eyQAUcVJ, reply 051057.wmVDVl5T, toast 051057.u7x8UQ53, trailing 051058.82pKTDLp.
- facade_accounts.FacadeAccounts — refresh 051012.iiNiGaeB, news 051059.ZDpagard, visibility 051100.KdxL8EuF, reply 051101.dgCkTZZI, index 051101.RSJCcVzi, put 051102.ZCfeVgD4.
- jobs_broadcasts.JobsBroadcasts — network 051033.EzJMljXR, pending 051105.5U6fsINk, callback 051106.aHmZYXzS, shared 051106.uggVqqQa, retry 051107.y4It9iPY, backoff 051108.DCuU9PxI, register 051109.p33wkIk7, confirmed 051109.yaxoRMSC, timeout 051110.Bw8hbtRT.
- account_choice.AccountChoice — retry 051014.sNUONEtR, add_snapshot 051041.ANVbZou4, snapshot_diagnostic 051042.a6aMYGKk, offers 051043.w3Wn8rQT, consent_wire 051044.qWqKXGp2, screen_decode 051045.iPxOLni5, missing_snapshot 051045.pUOWiltK.
- authority_services.AuthorityServices — schedule 051014.ymycW6Ns, publish 051111.nPfGJWeK, refusal 051111.B29xEbL6, passive 051112.LNpHwOfZ, restart 051113.bHB7zkro.
- facades.FacadesExtras — absent 051055.WcdnqzIC, discovery 051055.ANoiEAOe.
- presentation_queue.PresentationQueue — stats 051059.zBUZzDOH.
- display_authority.DisplayAuthority — size 051103.3sv0YCqQ, focus 051103.HPjsEZb9, sweep 051104.DcwoGWWl, sessions 051104.aRi1A8IB.

Após a formatação das folhas e simplificação do recorte HFA16 foram repetidos também jobs_broadcasts network (051146.sk6a6L0v), facade_accounts news (051147.Bhf8YofV) e audio_alarm metadata (051148.Z7tmUnwh). Esses resultados medem visitas instrumentadas e compatibilidade local das montagens. Catálogo integrado e compilação completa ficam a cargo da coordenação.

## Complemento de compilação dos testes de contas

O Red integrado 051333.s6ORxv0V apontou E0425 nos usos de VAL_STRING e VAL_INTEGER por accounts/tests.rs 307 e 309. A montagem sintética anterior não continha essa fixture. HFA3 reforçado confirmou a lacuna em 051432.C13fQ3Ra e passou em 051437.LEZHDwwi após expor os dois tags ao módulo pai e importá-los apenas sob cfg(test). VAL_PARCELABLE continua privado e os arquivos de testes históricos ficaram intocados. Este controle estático não substitui a nova compilação integrada.
