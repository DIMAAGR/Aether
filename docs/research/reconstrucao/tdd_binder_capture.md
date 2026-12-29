# AET-249 · Limite e serialização da captura de referência

Revisão em da17dcaa. binder/domain.rs:282–286 cria ReferenceCapture::enabled somente na via de diagnóstico. A integração de sessão não pede a variável de teste. reference_capture.rs:26–63 seleciona descritores de plataforma válidos, intervalos de códigos e no máximo 16 interfaces distintas. Preservar a última definição em caso de repetição. O custo do parse é de inicialização. Uma captura contém bytes do Parcel e não pertence ao diário de Gates nem ao perfil compartilhável. Todos os pilotos usam dados artificiais, sem emitir o conteúdo da captura no log de prova.

request em 65–92 ocorre em send_call:1274 antes da transferência. Mesmo após o limite de 512 requisições decodifica interface, busca no mapa e incrementa next em cada nova correspondência. Não há desbloqueio desse orçamento. Testar rejeição antes de decodificar e reserva atômica limitada inclusive com concorrência. Manter o filtro de papel antes da leitura do corpo. Preservar resposta pendente de uma chamada já aceita. send_reply:1459 usa o ID selecionado, sem nova admissão. Não intervir no resultado de chamada, seleção de políticas ou observação de primeira utilização.

list materializa um String por offset e um vetor para juntá-los. Escrever direto no destino mantendo ordem, repetição e hífen para ausência. hex já reserva dois caracteres por byte, mas usa um formatador por byte. Verificar tabela hexadecimal sem formatação individual com todos os 256 valores. Sem contador permanente nesta via opcional e sem captura de entrada de terceiros.

CAP1, limite e corrida por IDs, com 512 resultados únicos e sem decodificação depois do teto. CAP2, equivalência de linhas integrais e alocações da lista longa. CAP3, filtragem por código, descritor, atividade, bytes inválidos e resposta aceita após o limite. Sem gravação de dados privados. Reversão por módulo sem efeito na ABI.

## Evidência em 28/12

Prefixo run-20261228-. Pilotos em tests/reconstrucao/binder_capture.py. O emissor de stderr foi substituído apenas no executável privado por armazenamento em memória para inspecionar a gramática. Sem novos campos nem alteração de canal do produto.

| Caso | Red ou controle | Green | Refactor |
| --- | --- | --- | --- |
| CAP1 | 224850.Ms4gEp8O | 224924.yiIvy5c2 | 224950.w4TdfyN7 |
| CAP2 | 224851.M0YDWRoh | 224925.S7NHt89N | 224950.mGDO9OAd |
| CAP3 | 224852.BiPk3LZ5 | 224925.5asV3kk8 | 224951.zBcDwWIv |

Quatro threads concorrentes executaram 640 chamadas selecionadas e obtiveram exatamente os IDs 1 a 512 em cada rodada. Em seguida 64 chamadas adicionais passaram de 64 decodificações a zero. A versão intermediária usou fetch_update, com aviso de depreciação local. O refactor usa compare_exchange_weak, disponível no piso da crate e reutilizando a leitura inicial. Relaxed basta para identidade, sem garantia de ordem de escrita. A observação do limite antes da decodificação não promete impedir o trabalho de uma thread que já leu o contador antes do último ID.

Uma lista de 512 posições passou de 514 alocações a uma. A prova aceita até uma expansão e valida dígitos extremos, hífen e todos os bytes em hexadecimal. Preservados descritores, códigos, papel, última definição e resposta após esgotamento. Não houve medição de E/S. A operação continua opcional e não participa de autorização.
