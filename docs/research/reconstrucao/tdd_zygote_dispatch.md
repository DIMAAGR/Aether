# AET-245 e AET-249 · Comando e seleção do Zygote

Base 4dcc1f15, fase 3. [Triagem](triagem_logs_ea1c.md). A autorização de conexão fica no domínio Binder e a operação externa continua restrita ao worker ARM64. O perfil completo e a posição do argumento de compatibilidade são obrigatórios. Não alterar os arquivos de referência nem a decisão de habilitar um aplicativo externo. Nenhuma opção de Settings.

* R245-ZR1. `command` entrega o vetor próprio a `serve`. Em recusa com argumentos privados, não copiar para `args.join`. Responder -1 big endian e wrapper zero, aceitar a próxima consulta de ABI e preservar o canal de controle sem frame, mesmo com stderr fechado. Falhas do parser devem divulgar só a categoria. Usar o par de sockets local, sem abrir o lançador.
* R249-ZR2. `without_disabled_changes` copia o vetor inteiro mesmo sem lista ou concatena dois segmentos com novas strings após a validação. Reutilizar a posse do vetor no worker. Preservar a chamada emprestada das provas existentes sem editar o legado. Medir ponteiros e alocações na normalização com 0, 1 e 512 IDs. Continuar recusando sintaxe, posição, ordem e limites incorretos. Atenção aos caminhos curtos e à posição da classe.
* R249-ZR3. Em `probe`, a iteração de AdmittedApp::all compara o prefixo e formata o target e seinfo para cada linha. Validar a tupla uma vez, com dígitos canônicos, cruzar os três campos de pacote, seinfo e mapa e resolver pelo predicado do registro compilado. Conferir o par pacote/SDK, seleção da primeira linha correspondente e a permanência do veto a sessões externas, sem permitir flags ou classes alternativas. HOME e PROBE estáticos preservam a prioridade original. A ABI opcional vale apenas para a linha visual. Medir quantas vezes o registro é consultado na seleção da última linha real e na consulta de nome ausente. Reusar montagem de admissão, não avaliar APKs ou credenciais reais.

Reversão conjunta do perfil e clientes se os bytes, a seleção ou os controles de sessão divergirem. Conservar a recusa sem dados de usuário mesmo nessa hipótese. Não inferir melhoria de partida sem medição da sessão.

### Fechamento do socket

Falhou também com diagnóstico disponível em 065600.zAyLdPdh após ambas as linhas esperadas. O cliente sinaliza fim de escrita antes de esperar a resposta. Em Darwin a cópia cancel continua aberta até Drop e o cliente não recebe EOF (erro 35 ao ler até o final). Verificar o mesmo tratamento já empregado em exchange para o fim de escrita e o fim de leitura separados. O consumidor deve poder drenar e encerrar mesmo mantendo o slot vivo, sem relaxar o timeout.

* R249-ZR4. SystemUI valida a sequência positiva com parse seguido de formatação. Usar o mesmo validador de sequência de probe, com o intervalo de i64 e o texto decimal sem zeros iniciais. Medir alocações no caminho de SystemUI e verificar valores extremos e primeira posição inválida. Preservar os três inodes do sistema, cuja gramática é independente. Reverter a extração se houver divergência.
### Resultados locais

Em 29/12/2026 com macOS 27.0 ARM64, rustc 1.100.1 e Python 3.11.6. Recibos individuais com prefixo `run-20261229-`.

| Controle | Red | Green | Após refatoração |
|---|---|---|---|
| ZR1 | 065145.7vfuxoo6, código 101 no filho. Após retirar o Debug ainda falhou em 065529.PV6bvmlh. A prova adicional de leitura acima localizou o bloqueio. | 065619.XxMwG3a5 | 065810.0Mmbnr3r |
| ZR2 | 065149.BhGY6pxy, quatro alocações na entrada simples | 065534.gE0RDDTT | 065811.qM0Rj6G7, zero alocações ou realocações com 0, 1 e 512 IDs e mesmos ponteiros do vetor e classe |
| ZR3 | 065150.r4EpfTlM, 13 consultas para a última de sete linhas | 065535.svpjEYdK | 065812.7flwiq3Y, uma consulta tanto na última como na ausente. Um percurso linear ainda pode comparar sete pares pacote/SDK. |
| ZR4 | 065722.p2PjL2ke, uma alocação em seq=1 | 065743.zaVcZUnJ | 065813.vufUZvYT, zero em 1 e i64::MAX |

Em `serve`, o vetor entra por posse. O caminho por empréstimo de `without_disabled_changes` permanece para leitores que preservam o original. A contagem para na primeira entrada que excederia 512. O mapa, a sequência e a forma são verificados antes da pesquisa. Não registrar os argumentos mesmo com saída funcional. `retire` aplica a mesma ordem de encerramento em falha parcial de `exchange` e no fim do worker, separada da interrupção pelo dono. Em ZR1 o cliente sinalizou fim de escrita e consumiu os 18 bytes e EOF antes do descarte do slot. Controle vazio e só as duas linhas previstas, inclusive sob repetição com descritor sem escrita e pipe sem leitor, nos quais se exige o sucesso do protocolo.

Rechecagens pontuais IOW1/4 065813.v5rT7D8e e 065814.bB8t7RzY, AIN6/7 065814.jTJFxWQ8 e 065814.S9TzjEFr e ADM2/3 065815.25oH2TLM e 065815.Ecq2KzqZ passaram. Os dublês de admissão desses pilotos novos conhecem o predicado restrito. AIN6 passou a exigir zero alocações em ambas as consultas. Perfil e registro reais se encontram em ZR3. O legado permanece intacto.

A [semântica das direções de shutdown](https://developer.apple.com/library/archive/documentation/System/Conceptual/ManPages_iPhoneOS/man2/shutdown.2.html) e o [compartilhamento do socket por try_clone](https://doc.rust-lang.org/std/os/unix/net/struct.UnixStream.html#method.try_clone) fundamentam a escolha. O comportamento da combinação após o fechamento parcial é observação local. Nenhum boot, instalação, alteração de privilégio ou teste diferencial Android neste recorte.
