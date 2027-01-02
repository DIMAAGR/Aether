# AET-249 · Autoridade de atividades

## AET-241 · Texto opcional em a8323191

Em c46f6427 havia sete seleções locais entre texto String16 e a palavra -1. A árvore a8323191 delega as sete ao Writer de Binder. O GitNexus registrou as sete chamadas em seis métodos. A busca por entradas em write omitiu dispatches que a leitura das fontes confirmou. As contagens indicam locais no código. A frequência em execução permanece sem medição.

| Método atual | Consumidor e limite da delegação | Controle negativo |
| --- | --- | --- |
| transaction/encode.rs:44 Item.write | delivery.schedule percorre os itens. Result preserva who antes de request, code e data. NewIntent preserva referrer depois do Intent. Ambos mantêm caller nulo sem offset. NoResults não escreve esse caller. | 3QVODkQW e F1rJyG1r detectaram nulo trocado por vazio separadamente. |
| transaction/encode.rs:159 LaunchActivity.write | Item.Launch delega o corpo. O referrer segue device_id, precede voiceInteractor nulo e proc_state e não muda a posição relativa do assist_token. A seleção do pacote permanece no lançamento. | JAa6PvA1 detectou a mesma troca no lançamento. |
| media/cursor.rs:90 Media.serve | answer chama serve. GET_TYPE ainda usa kind sobre a URI da consulta. O Writer não resolve tipos nem gerencia cursores. | toZ2Vq0U detectou retorno sempre nulo. |
| connectivity/projection.rs:208 Capabilities.write | callbacks.register escreve wanted após a admissão. O SSID segue a lista de UIDs permitidos e precede UID, pacote e assinaturas de rede. A condição de rede satisfeita continua em satisfied. | E3yAYRPK detectou perda do SSID e da ordem esperada dos bytes. |
| authority/requests.rs:55 dispatch | transport.answer_with_file chama dispatch. task_member e finish precedem a consulta ao chamador. GET_CALLING_PACKAGE admite texto nulo. GET_CALLING_ACTIVITY exige pacote e classe para um componente presente. | dWzfqfLY detectou pacote forçado a nulo. A ausência de classe continua produzindo componente ausente. |
| authority/pages.rs:64 web_update | web_call chama web_update. GET_CURRENT_PACKAGE_NAME consulta web_package uma vez e propaga erro antes de emitir o nome. O ramo do objeto completo permanece separado. | wtRMaIC5 não aplicou a mutação, pois PAGES já estava carregado. GwpJ69io alterou PAGES em memória e detectou ausência indevida do nome. |

Os leitores de transação em mod.rs são exclusivos de teste. A propriedade do formato é de Binder, a seleção e a ordem dos campos continuam nos respectivos serviços Android. Não se introduz serviço no Core, estado global ou política de autorização. Para reverter, restaurar individualmente a seleção anterior do campo em c46f6427 e conservar os vetores de bytes e offsets.

Em cEegqrHO e XJw5Ip1E os vetores passaram antes das falhas de delegação. MuMYHmva exercitou Result com e sem dados. 1AxkNNHV passou sete testes, ZjQV065H outros quatro. AndroidEdges usa dublês de Intent, ActivityInfo e Configuration e compara o quadro de schedule com textos nulo, vazio, ASCII e par substituto, incluindo offsets até o nó 74. NullableText executa os braços reais de resposta para mídia e pacote chamador e o escritor de capacidades, sem executar a admissão do pedido. ActivitySession simula o provedor e confere disponibilidade, ausência e respostas malformadas. Estes pilotos não exercitam o transporte entre processos.

Plano anterior a qualquer execução. Revisão d2642f2a, [fontes, métodos e fluxos](authority_fila_d264.md). O objetivo é transferir as responsabilidades para filhos coesos sem alterar a elegibilidade de cada operação, bytes confiados ao transporte, sequência de efeitos, duração de referências ou profundidade dos testes. package_installer.rs local fica fora do corte. transaction mantém o bloco completo de decodificação somente de teste em mod.rs. supervision_text.py:88 pertence a outro agente e precisará apenas localizar CHANGED por activity/authority/mod.rs após o corte, sem alterar o delimitador ou o critério.

Cada uma das quinze origens terá controle de caminhos, métodos e blocos de teste. Cinco pilotos adicionais de comportamento exercitam a leitura de serviços comuns, sequência de attach e falha do segundo watch, drenagem, offsets de entrega e descarte do staging em falha. Usar dublês locais para isolar os efeitos e conferir falhas na operação certa. Sem dados pessoais, boot, GUI, variante concorrente de aplicação ou aparelho. Recibos por seletor exato e revisão após os ajustes. As montagens preexistentes e os respectivos consumidores estão vinculados na nota anterior. Reversão por unidade, incluindo a localização dos métodos e apenas a montagem afetada.
## Execução em e8b1e115

A matriz da revisão d264 é anterior às edições. O recorte de quinze origens limpas recebeu vinte seletores R249-AOW1 a R249-AOW20 da classe `tests.reconstrucao.activity_owners.ActivityOwners`, por ordem `test_bind, test_services_order, test_shared_files, test_transaction, test_companions, test_media, test_documents, test_grants, test_broadcasts, test_jobs, test_services, test_accounts, test_providers, test_neighbors, test_handoff, test_authority, test_attach, test_drain, test_delivery, test_shared_failure`. Um processo por vez, diretório de trabalho do projeto, via `evidence-run /bin/sh -c 'umask "$1"; shift; exec "$@"' sh "$(umask)" nice -n 15 python3 -B -m unittest tests.reconstrucao.activity_owners.ActivityOwners.test_bind`, substituindo apenas o método. Sem Cargo pelos pilotos. Prefixo dos recibos `run-20261229-`.

Red em ordem de ID, saída 1, ausência das unidades destinatárias antes dos cortes. O Red de localização para nos arquivos, antes de compilar os dublês. Não expressa falha funcional do runtime.

```
050317.NIFVnUrm 050346.Kvc3OAjf 050317.st4MPqth 050317.VDrZ5B5A 050317.61gFpCIY
050317.CWwYNOuS 050318.RB2gnlPM 050318.07UaYmwW 050318.jij759RU 050318.6lY2D04f
050318.VQb3j4b4 050318.85H3Uy64 050318.z0HDwL29 050318.63BmA9Ob 050318.ws3cJiNN
050318.6nRe3csY 050346.azhKwSH5 050346.futYhR4Z 050346.ousplifO 050346.Yx9bgHFw
```

Os controles de módulos e integridade deram saída 0 em ordem 1, 3–16.

```
051013.jbg9i8Ab 051013.OEo1viqc 051013.upxPUHp2 051013.amFT60uX 051013.fzP4xe6W
051013.R9Yw9geK 051013.K2LAaPit 051014.WMQm3CHf 051014.bo66CrJW 051014.A6pEroNY
051014.Cvxn9vkY 051014.VVdTg26R 051014.CuGnorDF 051014.yIJRTpro 051014.KEmhexca
```

AOW16–18 também deram 0 em 050715.UFyQR5bu, 050715.7uDTz4AU e 050718.exguVNy1. Foram preservados os blocos de teste no dono original, inclusive os 8.014 bytes do leitor de transações. AOW7 verifica em separado a identidade da operação do instalador. Em `authority/documents/picker.rs::install_apk` a mesma chamada de melhor esforço chega a `super::super::package_installer::write_source_metadata(folder.path(), &caller, 1)` depois da aquisição e antes de `read_only` e da abertura. O destino é irmão de `documents` em `authority/mod.rs`, com declaração `pub(super)` tanto no índice inicial de package_installer.rs (692) como na variante local (754). Nenhuma edição ao instalador, execução desse fluxo, alteração de autorização ou reinterpretação do erro ignorado.

A retomada das montagens de contas e serviços em paralelo ao Core ocorreu após ACC5 050550.KFtR0Ku0 e AUTH1 050552.SGTDEiVC. Três erros de montagem vieram antes do controle correto. SRV1 050553.sSvW5KVX incluía uma abertura extra de impl, JBR1 050553.g0L2lY8C carecia dos dois auxiliares do módulo, JBR3 050553.x8GkCqKe procurava método com a visibilidade anterior. Os respectivos retestes 050601.RiNCKAA0, 050605.qw0FmHsd e 050605.D2c1VTvn saíram 0. A montagem JBR passou em seguida a apontar aos destinos requests e transport, onde há respectivamente recusa e ordem do atendimento. A prova após esta mudança ficou com o Core.
## Refatoração e controles de fronteira

As 15 fachadas mantêm a identidade de módulo e são acompanhadas por 44 folhas novas. Visibilidades antes restritas ao pai passam a apontar àquele mesmo ancestral no caminho mais longo. Limitei ao módulo os detalhes sem consumidor irmão. `neighbors::catalog::Others` aponta aos tipos de alteração e espaço do mesmo pacote. `neighbors::links` refere-se explicitamente a `authority::accounts::CANCELED`, evitando a colisão com a nova folha homônima de vizinhos. `ActivityAuthority` continua sendo o proprietário da sessão e os cortes são implementações inerentes sobre o mesmo objeto. Sem mapa de registro, ponte dinâmica, nova sincronização, duplicação de serialização ou nova ativação no produto. A primeira passagem de rustfmt apontou E0584 em providers/dispatch, um comentário de documentação de leave_provider. Ele acompanhou o método para acquisition, a segunda passou. A formatação das fachadas não substituiu texto congelado. O leitor de teste ficou na fachada de transaction. Em supervision_text.py só a localização de CHANGED mudou, depois da liberação de seu editor.

AOW2, 17, 18, 19, 20, primeira passagem dos cinco dublês em conjunto, um comando por caso, saída 0. Recibos 051210.4yC2oIVL, 051211.NzbUWIpb, 051212.hwxYc10j, 051212.QpYGsnVw e 051213.yREqVNl4. Após formatação e revisão das montagens, vinte repetições finais com saída 0 em ordem de ID.

```
051252.ITVF46Db 051252.YSd48khf 051253.Qw8Xrveu 051253.HZqJ4g09 051253.A8lbkbsZ
051253.IGllNPOd 051253.GU64hP17 051253.CFeK79eN 051254.ryW0H3l4 051254.wu0H34bZ
051254.yOmGkKfe 051254.oAG7kg5Q 051254.cyV6re5T 051254.pu8yApkg 051254.xmjIX0PS
051254.kStqIPn1 051254.Gry7L056 051255.DiGgSqNL 051255.Z2koTldn 051255.OnHzOWio
```

Controles indiretos executados individualmente, saída 0. Os seletores já pertenciam à reconstrução. Os dublês juntam as fatias dos novos donos e recompõem a visibilidade da montagem isolada. Os critérios dos casos anteriores não mudaram.

| Controle | Recibos em ordem de ID informada |
|---|---|
| R248-VIEW4 | 051238.MMdJWolf |
| KPT1–3 | 051225.8llYcfqs 051239.5PfaDQyw 051239.9Su7574N |
| HOF1–4 | 051226.9GdKBv1p 051240.xndWZtNW 051241.GKy8fCJZ 051241.9Bti7FCi |
| DGR1–4 e 6 | 051226.E1WjWAdA 051242.1lnpAbqZ 051243.Kh5xUJz3 051227.ipnjEdWF 051243.96U70pIK |
| AMED1–6 | 051227.yAJDx7FK 051244.yDZzzQLQ 051244.kdvv27IY 051245.1pT7qf3s 051228.y8DuWbrT 051245.ufPdsGuG |
| NBR1–7 | 051229.pG01Bta2 051246.ZY0Fhs5p 051229.GhdUyW3o 051230.MClu1Qku 051247.vCG81X1n 051230.5oIsiGw0 051247.QPGJxObK |
| ASE1, 2, 4 e 6 | 051231.zLNCK60i 051248.tUIopwst 051231.R3FidRKr 051232.MrAesenr |
| AEX3 e 4 | 051232.Xh3kC5yI 051233.m6DAamSJ |
| ACC5, AUTH1–3, SRV1 | 051256.qObpIDN5 051256.LldgjqAg 051257.hnseeiLR 051257.zZ2Z06gv 051258.TdUlXLT5 |

As consultas de origem passaram pela ponte stdio local e conferência direta dos limites para edição precisa. O inventário e as causas de falha das montagens foram recortados com Context Mode. Resumos de revisão e estado via daily/RTK, comandos de foco via evidence-run com saída bruta. O trabalho local não substitui a verificação integrada pelo responsável do lote nem executa o legado. É uma mudança de propriedade física. Sem alteração de capacidade Android demonstrada, interface de Settings nova ou afirmação diferencial.
## Verificação de nomes após integração

A compilação integrada 051333.s6ORxv0V revelou três limites dos pilotos sintéticos de Activity. O consumidor congelado em `transaction/tests.rs:11` passa `Item::class` por referência, `media/tests.rs:352` usa o nome `cursor` que a nova folha ocultou e `AppLanguages` precisa de `SaveLanguage` na própria fachada. Os outros dois erros da compilação se referiam a constantes da fachada de contas. AOW4, AOW6 e AOW16 receberam verificações diretas dessas três fronteiras. Red Python 051426.r2fBrXmS, 051426.oUSHU9yf e 051426.PTH53wDB. Green Python 051433.I4dRzHTD, 051433.Ys2T2Hkf e 051433.qDmHjYt1. Agora a visibilidade de class é restrita ao pai, o identificador do cursor continua vindo da única declaração de authority/cursor.rs por reexportação exclusiva de teste e o alias voltou ao consumidor. A prova da resolução pelo compilador continua distinta do controle de origem.
