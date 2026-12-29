# AET-249 · QuickCore, observadores e leitura por contrato

Plano sobre 82643d44. Testes novos em tests.reconstrucao.facades.Facades. Para cada caso, executar sozinho com evidence-run e rustc de edição 2024 no diretório temporário da fixture. Sem servidor de produção, AVD ou credenciais. Usar os métodos reais, incluindo Reader e Writer, com App, identidade e entradas sintéticas. Separar contagens do alocador das contagens de tokens e consultas. O piloto de despacho recorta o prefixo real e dois braços, com proxy de contas que observa a contagem forte via Weak. O restante da atividade continua sujeito ao controle de integração. O teclado usa só HAS_KEYS e não abre mapas do host.

| Caso | Prova inicial e critério após o corte |
|---|---|
| R249-FAC1 test_quota | 1024 inscrições mutáveis do mesmo handle exigem um watch. O excesso com handle novo não deve instalar vínculo, nem impedir inscrição imutável independente. Falha inicial de watch permite nova tentativa. UNREGISTER remove todas as ocorrências e esquece uma vez. |
| R249-FAC2 test_batch | Duas inscrições, 259 URIs, ordenação por lote e observador, formato completo do callback, origem, descendentes, vizinho de prefixo e flag de exclusão. Zero alocação sem destinatário. Uma alocação inicial por Parcel enviado com registro pré-alocado. |
| R249-FAC3 test_clipboard | Contexto visual inválido não deve receber cópia proprietária dos bytes. Preservar precedência de icon não aceito, timestamp no offset correto e cauda opaca na escrita válida. |
| R249-FAC4 test_callbacks | Sem ouvintes não produzir token. Com três ouvintes produzir um token e três mensagens autônomas na ordem, mesmo se a segunda entrega falhar. Morte e liberação sem dupla soltura. |
| R249-FAC5 test_keys | Vetor máximo de 1024 teclas, nenhum temporário com resposta pré-reservada, máscara sem fonte, id desconhecido, zero teclas, tamanho excedido, truncamento, cauda e contagem de saída incompatível. Sem resposta parcial em erro. |
| R249-FAC6 test_modes | Todos os 149 modos contra a tabela já fixada, preservando código alternativo, permissões especiais, UID, pacote, faixa e precedência. Uma consulta de código quando o próprio op é o switch. |
| R249-FAC7 test_dispatch | Evitar uma referência forte transitória por despacho de conta e a segunda leitura de token em NOTIFY. Manter leitura independente para named, rejeição de interface falsa e recusa de autoridade não admitida. |
| R249-FAC8 test_notify_context | Diagnóstico isolado de outro usuário ou pacote em NOTIFY. Controles fechados para caso visual válido e contexto externo. Sem alterar a decisão sobre pacotes ou usuários nesta unidade. |

Reversão por operação. Reverter em conjunto o passe de cursor no despacho e a entrada correspondente do aviso. Não introduzir estado global, mudança de política configurável, nova dependência ou persistência.

FAC9 e FAC10 separados em tests.reconstrucao.facades.FacadesExtras. R249-FAC9 test_absent conta resoluções do mesmo serviço dentro de answer, buscando uma única resolução por chamada. Verificar a tabela inteira, descritores, limites e colisão de códigos, ambos os estados de WAKE_LOCK e recusas de rollback. R249-FAC10 test_discovery registra se um node numérico antigo chega ao novo callback após morte e reconexão. Somente diagnóstico de roteamento local, sem modificar Discovery.

## Execução focal de 29/12/2026

macOS 27.0, rustc 1.100.1 (20ddd0171 2026-11-25), Python 3.11, revisão corrente 7beafa17. O roteiro usa um seletor completo por chamada. Para os dois casos adicionais, usar a classe FacadesExtras.

```sh
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -c 'umask "$1"; shift; exec "$@"' sh "$(umask)" nice -n 15 python3 -B -m unittest tests.reconstrucao.facades.Facades.test_quota
```

| Caso | Red | Green | Refactor | Resultado focal |
|---|---|---|---|---|
| FAC1 | 001110.1iNS5grS | 001216.t0jVCjMi | 001248.NINFfbog | O watch de 8 e a retenção no conjunto desaparecem. 9, imutável, permanece. |
| FAC2 | 001112.Le7MJ155 | 001224.qyVTLHhv | 001249.hdbpZ7g4 | 6 → 3 alocações iniciais nos três envios. Os bytes seguem iguais. |
| FAC3 | 001113.CRs5NHz6 | 001225.CazijBH7 | 001250.hxboKs8w | SET recusado (4,2) → (3,2), sem copiar o bloco de 32 KiB para retenção. O SET aceito mantém a cópia própria. |
| FAC4 | 001130.gwXwdKL2 | 001226.rhtieZ8p | 001250.oio8GXGE | 3 → 1 serializações de interface para 3 Parcels autônomos. |
| FAC5 | 001114.FZuMXg2X | 001226.4MVH52pg | 001251.BZMQ3Hgr | (2,8) → (0,0) com a resposta pré-alocada. |
| FAC6 | 001115.AC4xjxPM | 001227.4nfxDus9 | 001251.7EV9hPur | 298 → 160 entradas em find para consultar os 149 modos. |
| FAC7 | 001115.It5fNELG | 001227.wuDQ2HJS | 001252.5zTKNYIG | 2 → 1 referências fortes durante o despacho de contas e 2 → 1 leituras do token de NOTIFY. |
| FAC9 | 001121.xK1ytKUp | 001228.CVCKkPaJ | 001252.5rVltm8u | 1 a 4 → 1 resoluções por answer, em toda a tabela de 18 serviços. |

Red com saída 1 por asserção. Green e Refactor com saída 0. O Red inicial de FAC4 (001113.xIPjlkMw) encontrou três serializações e quatro alocações incluindo o caminho de erro do envio. A segunda passagem isolou a medição no caminho entregue e repetiu a verificação separada dos mesmos destinatários com falha intermediária. O logger e a construção do erro ficam fora da medição. Pares representam chamadas de alocação e realocação no processo sintético. FAC3 mede igualdade com o custo do caso admitido porque a exceção de recusa precisa de uma string própria. Nenhum resultado infere latência do sistema ou economia de memória residente.

### Diagnósticos isolados

- FAC8, 001116.6lgphv8J. No original, uma autoridade já conhecida com identidade visual enviou um callback por cenário, inclusive para usuário 1 e pacote divergente. Identidade externa foi recusada sem envio. A prova fixa apenas a admissão do caso normal e a recusa externa. O resultado nos demais casos é observação local. Não demonstra concessão entre usuários pelo broker real.
- FAC10, 001123.4W8TtX9d. No original, mesmo nó após a morte do callback 7, com entrega da operação antiga ao novo callback 8. A prova verificou autorização, recusa do nó vago, retorno do cliente atual e saldo de forget. A observação da entrega antiga usa um node local, sem comprovar se o broker conserva um handle remoto utilizável.

Ambos têm saída 0 nos controles e registram comportamentos que requerem decisão futura. Foi usado o serializador real dos nós de descoberta e uma estabilidade simulada. Não há execução de suite de legado, diferencial ou integração. O único ajuste de admissão recusa antes do watch o excesso de observadores mutáveis, preservando a capacidade local. Essa cota é interna. Não há correspondente direto para observar o contador de vínculos no AVD por API Android pública.
