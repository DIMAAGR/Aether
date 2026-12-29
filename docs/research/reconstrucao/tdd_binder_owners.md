# AET-249 · Responsabilidades do Binder

Plano prévio e métodos em [binder_fila_2da6](binder_fila_2da6.md), revisão d2642f2a. Confirmados os mesmos seis resumos das origens. Manter host_service e as fachadas fora do corte. Controles de destino, visibilidade efetiva, integridade dos testes em cada fachada e comportamento com dublês locais. Reversão por origem e montagens correspondentes, incluindo a montagem compartilhada com o próximo corte se houver dependência. Nenhuma emissão real de credencial, chamada externa, boot ou alteração de política prevista.

## Pilotos

macOS 27.0, rustc 1.100.1, edição 2024. Seletores R249-BOW1 a BOW12 em tests/reconstrucao/binder_owners.py. Antes de cada processo, livre acima de 25% pelo memory_pressure -Q e espaço acima de 2 GiB. Replay individual a partir da raiz, com NOME conforme a coluna de método.

```sh
evidence-run /bin/sh -c 'umask "$1";shift;exec "$@"' sh "$(umask)" nice -n 15 python3 -B -m unittest "tests.reconstrucao.binder_owners.BinderOwners.$NOME"
```

Prefixo de recibos run-20261229-. Os Reds são a ausência do novo dono na árvore anterior. Não atribuem ao produto anterior falha funcional. Os pares de comportamento complementam a prova da separação física, sem pretender cobrir um broker completo.

|ID|Método|Red, saída 1|Green, saída 0|
|---|---|---|---|
|BOW1|test_policy|044424.uDk0zU0g|044456.37TOT9oX|
|BOW2|test_principals|044424.frIpwIEY|044456.i4yF2ZpD|
|BOW3|test_bridge|044424.Zmkcf2n4|044500.0zdxalGx|
|BOW4|test_closing|044424.gFSAPvPY|044500.H223mdvk|
|BOW5|test_bundle|044600.LtmWdgKA|044648.okYlvoLk|
|BOW6|test_images|044600.2QC9lEt8|044648.S1B26t2T|
|BOW7|test_parcel|044600.1kYQRH1j|044732.FbhtE2WG|
|BOW8|test_rights|044601.u5EsPrue|044732.4vpQoT22|
|BOW9|test_domain|044816.S1Pd2rsg|044842.6GQ16umN|
|BOW10|test_dispatch|044817.BhLm1G0B|044842.9EfXWxIH|
|BOW11|test_transport|044817.MdkUI8W2|045027.zRHy9c6y|
|BOW12|test_ticket|044817.l10rt8X4|045027.FLNL5Tpn|

Após reunir imports das fachadas e documentar a localização de take, repetição dos doze seletores acima na mesma ordem, saída 0. 045116.2QQTkeuv, 045116.ZKqR0kHx, 045118.zJOMEO1T, 045118.8Km6d6Or, 045118.YzFRBOVM, 045118.izaCyYik, 045119.jMqyt9kK, 045119.HDuOlpiW, 045120.rxBFdetn, 045120.Y3TD9sxg, 045121.cRMmsY6B, 045121.uq6Tq7pD.

## Decisões e cobertura

A referência de linhas e chamadas por método é o [levantamento](binder_fila_2da6.md). Os arquivos com testes no interior da lógica exigem atenção especial aos auxiliares. BOW cobre 51 funções anotadas com test nas seis origens, com hashes dos corpos completos desde o atributo, além do arquivo externo tests.rs em bridge e context_transport. A inspeção por Context Mode comparou os multiconjuntos de 26, 27, 38, 78, 91 e 72 corpos de função reconhecidos desde fn, em ordem de corte. A comparação ignora a visibilidade inicial e normaliza a profundidade de três caminhos de produção. Não equivale à validação de todos os atributos, dependências ou assinaturas pelo compilador.

- **AND-577**. Os tipos de identidade vivem junto dos seus métodos em principal e a conexão com o avaliador em access. A fachada conserva visual_tests, a condição keystore e os imports para a conexão local do teste. BOW2 usa o módulo real com tipo de aplicativo sintético e duas pontas Unix. SystemUi e SystemServer têm UID 1000 e contextos diferentes. A recusa do primeiro não emite consulta. Para o segundo, uma até três consultas em ordem, sem mensagem adicional após a primeira negativa.
- **AND-558**. Frame, Table e Bridge continuam compartilhados na raiz. present e offer permanecem ali para apontar ao Binder original. wire fornece o protocolo privado, lifecycle coordena os pares e as referências e outgoing conserva tradução, retorno e callback. BOW4 verifica EOF em quatro pares e no canal de parada após erro e segunda chamada. BB4 cobre a partida parcial com trabalhador real e injetado. Nenhum destes pilotos simula os dois brokers completos.
- **AND-560**. validation conserva a codificação e limites, images remove apenas o intervalo reconhecido, objects mantém uma tabela por corpo. O primeiro Green falhou com códigos de tipos compartilhados privados em validation (044629.LVVKVDQD, E0408 e E0425, dependentes 044630.fSNeNaGm, 044631.eNM5ScGC, 044631.lipe04T1, 044631.U5NX1czP, 044631.GzonXgdy, 044631.XNF0Kcj3, 044632.kLmeDHh4, 044632.j3fNlXsM, 044632.jVZDIG4a). A raiz agora declara essas constantes uma só vez. BOW6 confere Bitmap antes do escalar com sufixo preservado, entrada sem Bitmap e tipo desconhecido. Em operação separada confere o offset do FD ao escrever IntArray após outro campo. A reconstrução de posições de Binder fica com BND1 e WIRE4–5. As montagens instrumentadas incorporam o texto dos filhos reais em seus módulos, preservando o acesso aos contadores da raiz de teste.
- **AND-576**. O dono do buffer em lifetime compartilha wipe com codec. inbox preserva a soltura fora da trava. rights mantém a decisão anterior à tradução. Auxiliares take, write_payload e write_parcel continuam na raiz sob cfg(test). BOW8 extrai transfer e conta pedidos de autorização em offsets sintéticos. FD no último offset recusado gera uma consulta de FD e zero traduções. Em operação separada, duas consultas de Binder com a primeira tradução aceita e a segunda recusada deixam a coleção temporária vazia. O dublê não mede retenção de nó ou ACK real. Não se espera reversão dos bytes já traduzidos.
- **AND-563**. context mantém lease e readiness, connection expõe a sessão, authorization agrupa predicados antes misturados aos testes e request conserva send_call e send_reply. BOW10 verifica pares direcionais, separação de janela hospedada e serviço geral, e ordenação textual do caminho de transferência, testemunha, post e publicação. Os focais DOM e OBS controlam visitas, decisões e observação, sem substituir o teste integrado de morte do endpoint.
- **AND-561**. admission já existia e ficou intacto, inclusive os dois controles próprios. A supervisão, ManagerChannel, SessionControl e estados comuns ficaram na fachada junto da composição. client compartilha send_parcel_files com delivery. endpoint mantém o laço e a limpeza, incluindo em EOF. delivery recebe late_pickup e o limiar de produção antes intercalados em testes. verify_display_channels, reentrant_peer e testing conservam o escopo. BOW12 contrasta a mesma ponta com ticket trocado, outra ponta com o mesmo ticket, reentrada abaixo e no teto e morte com ticket correto. Fila cheia com morte sob concorrência de processos continua pendente em integração.

## Amostra de dependentes

Todas as repetições abaixo saíram 0. O primeiro BB5 044504.K73cOXyW falhou na montagem, com delimitador aberto por inserir cfg(test) antes do impl. Restaurada a ordem da montagem, sem alterar a asserção ou o método real.

|Controles na ordem da execução|Recibos|
|---|---|
|COST4, BA1, BB1–5|044459.HtvumBHA, 044500.JZlNjUbM, 044501.22BTwJwA, 044502.vnt5pdoN, 044502.ZUF3XM4m, 044503.W2us21z1, 044525.kzO01BEm|
|WIRE4–5, BND1–5, ACC1, AIN1, INS4|044650.bI7uB2rq, 044650.jlHVfhAU, 044651.2VefdCdL, 044651.CuQ8qEkJ, 044652.mddscJXl, 044652.s7scrOeS, 044653.ThnXjJiX, 044654.rnZjsekI, 044654.VNAmiTu7, 044655.Y587OaIJ|
|BUF1, PLAN1, QUEUE1, COST1, BA2, BB1, DF1, SUB1|044733.pkYKLVm3, 044733.4sDGE8Ox, 044734.fgxOkbg6, 044734.usn0ySeu, 044735.HmRqMq4V, 044736.xL49KoFr, 044736.N3c8jT90, 044737.irM46ZaB|
|DOM1–3, OBS1–3|044844.cNabwWVE, 044844.vPYY7MJt, 044845.qeG8QUC8, 044845.V01qIdqs, 044846.gipRjGKc, 044847.ZzsRjqYt|
|BUF1–4, PLAN2–3, BRK1–3, COST4, DF1, DF5|045028.Lku2AM1d, 045029.q84pRZ3s, 045029.uNJqXln3, 045030.coNh9NTI, 045031.BCpESEFW, 045031.ova6Oa8p, 045032.LLCLpFuM, 045032.lwPcTpdj, 045033.kdUWoimb, 045033.K5fmVduB, 045034.G4o70AUP, 045035.Pnx7ddVn|
|QUEUE2–4, WIRE4–5, AUTH1, SRV1, HOF1, JBR1, NTF3, AAM1|045045.vii57pIm, 045046.m8Hcl0sc, 045047.n5PMkQi8, 045047.BwVqE2Of, 045048.cjvakqkU, 045048.4PmUx9L0, 045049.gCTr8X1C, 045049.niioc7rY, 045050.uS6AONRf, 045051.FREanFhX, 045051.ZexuMg8A|
|PIF5, STB3, PKS6, AMED1, INS1, DF4, SUB2–3|045052.U8gtWORR, 045053.8F0bMtSe, 045053.weViKG6q, 045054.FsoiI8zz, 045054.howw4CF7, 045055.5RXs4EPb, 045055.cJGcTLhH, 045056.xhSV4nXZ|

Sem alteração no comportamento Android pretendido, API administrativa ou inclusão de configurações. Sem Cargo, GUI, execução de legado ou bateria nesta janela. Integração e sincronização a cargo da coordenação. Revisão e estado por daily/RTK. Context Mode local por ctx_resume, busca com rótulo da árvore e processamento de diferenças, trechos e causas de erros com ctx_execute. Sem indexação manual de dados de sessão ou estimativa de ganho de tempo.

## Correção sob o Red de integração

Depois dos focais, o build central 045550.swSszzqz mostrou E0433 em domain/authorization.rs:322. Na condição de hosted_storage_call, super passou a designar domain e não encontrava o módulo irmão host_service. O caminho correto na nova profundidade é super::super::host_service::NODE. Preservados nó exigido, flags e ordem dos testes. Os 332 corpos comparados anteriormente não detectaram esse erro porque o texto idêntico dependia da raiz antiga. A comparação passa a requerer normalização desse quarto caminho. A resolução real pertence à compilação integrada pela coordenação.

Uma segunda busca pelas consultas sem extensão localizou android_edges.py AEX3. Ajustada exclusivamente a montagem de java_hash para binder/bundle/validation. R249-AEX3 test_services, 045652.ATwx0ZwR, saída 0. Os oráculos de identidade e ordem permaneceram intactos.

Confirmação da coordenação após a correção de NODE. A compilação integrada 045712.ppZPGgJd terminou com saída 0. Esse resultado não inclui execução da bateria.
