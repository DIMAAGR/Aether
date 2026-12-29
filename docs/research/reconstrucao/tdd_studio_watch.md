# AET-241 · Monitoramento do Studio em Darwin

[Análise e fronteiras](revisao_ingestao.md). Escopo de produto reservado em `interfaces/admin/src/watch.rs` e `interfaces/studio/src/studio.rs`. Primeiro investigar e preparar pilotos. Só alterar produto após falha focal confirmada. A decisão de quais sessões acompanhar continua em Collector, sem ampliação nesta unidade.

## Plano de aceitação

- W1 · `test_install_failure`. Extrair o trecho real do pump que decide instalar uma fila e avisa a aquisição. A criação simulada falha cinco vezes consecutivas, depois volta a funcionar. Exigir nenhuma compensação por instalação rejeitada, exatamente uma na recuperação, nenhuma em cobertura estável e nenhuma em falha de troca. Na indisponibilidade aguardar o prazo de recuperação e realizar depois a coleta completa. Distinguir o aviso de um evento externo.
- W2 · `test_partial`. Em filho descartável, limitar apenas a tabela de FDs própria e reservar espaço para parte dos alvos. Uma abertura incompleta não pode ser publicada como cobertura total. Exigir erro, fechamento dos handles provisórios, recuperação e nenhuma alteração do ambiente global.
- W3 · `test_missing_root`. Sem alvos existentes não armar apenas um evento STOP como se observasse o sistema. Depois criar a raiz privada, admitir ausência do opcional e exigir nova inscrição quando o arquivo surgir. O caso misto de outra raiz administrativa já existente exige plano de caminhos da próxima etapa.
- W4 · `test_lifetime`. Caminho repetido e ordem alterada, append local real, substituição por rename e encerramento durante rajada. Distinguir identidade de caminho e handle, contar inscrições e esperar a liberação eventual antes de comparar a tabela própria de FDs. Sem join síncrono na UI e sem assumir que 150 ms são prazo rígido de saída.
- W5 · `test_wait_failure`. Simular o término fatal da espera do kernel substituindo apenas a função privada wait no arquivo temporário. Exigir notificação para sair da espera do Studio e invalidação da cobertura antes dessa notificação. Distinguir STOP voluntário em W4.

Apenas os pilotos novos. W1 usa rustc edição 2024. W2–W5 compilam o módulo de produção em workspace temporário privado com a versão de libc presente em Cargo.lock, offline, um job e sem informação de depuração. Cada processo possui sua própria fixture. Os testes não leem sessões reais, não mudam limites do processo Studio nem abrem registros de uma instalação. O monitor apenas observa os caminhos que recebe. O período saudável sem sessão viva continua sem timer. Nenhum instrumento ou ativação do runtime é necessário.

## Alterações por chamada

Base de implementação 8e9f9066. `interfaces/admin/src/watch.rs` e `interfaces/studio/src/studio.rs` apenas no produto. A seleção de novos alvos e os efeitos de anexos tardios em sessões encerradas pertencem à próxima unidade. `interfaces/studio/src/pages/settings.rs` consome a mesma contagem de inscrições. Não há opção nova de runtime ou comando a expor.

- `distinct`, linha 87, substitui `identities`. Ordena referências e deduplica caminhos, sem clonar PathBuf em covers. Custa O(P log P) para P entradas. A comparação é por caminho. Nomes diferentes que apontem para o mesmo arquivo preservam a necessidade de conferir a troca de cada nome. Não inferir equivalência por apenas inode.
- `Watch::new`, linha 127, cria kqueue e abre uma vez cada caminho elegível com O_EVTONLY, CLOEXEC e NOFOLLOW no componente final. Somente NotFound é opcional. Erros de acesso, falhas de metadata do handle e esgotamento derrubam a tentativa antes de publicar cobertura. Sem nenhum alvo não há garantia de receber aviso de criação. Devolver NotFound, permitindo recuperação pelo timer. A identidade armazenada é (caminho, dispositivo, inode) do handle efetivamente usado. Na troca antes de terminar a instalação, a releitura posterior compara o nome atual com esse handle.
- `Watch::covers`, linha 102, compara os mesmos caminhos em ordem determinística com symlink_metadata e termina na primeira divergência. Ignorar NotFound em alvos opcionais continua permitindo detectar a criação futura quando o diretório correspondente está coberto. A inclusão do diretório é do Collector. `Watch::files`, linha 122, conta arquivos e diretórios inscritos, excluindo a fila e STOP. Uma thread que reportou falha tem zero inscrições ativas. A contagem não mede todos os FDs do processo.
- `change`, `submit` e `wait` preservados. A thread recebe um sinal atômico de falha compartilhado somente com seu Watch. O término por erro grava a falha antes da notificação, para que o pump deixe de confiar naquela cobertura. Um evento de usuário de parada sai sem comunicar falha. O tratamento anterior de EINTR e o espaçamento de 150 ms entre rajadas permanecem. A falha provocada em W5 é retorno None da espera, não panic de um callback arbitrário.
- `Watch::drop`, linha 202, ignora STOP se a espera já falhou. Na saída normal, preserva envio de STOP e descarte não bloqueante de JoinHandle. Os donos dos arquivos continuam na thread. O saldo deve ser medido depois de ela encerrar. Não há garantia de fechamento simultâneo ao retorno de Drop. A falha do syscall de STOP permanece um limite não injetado.
- `Studio::pump`, linhas 1258–1298, não agenda uma compensação para uma tentativa rejeitada. Só uma instalação bem-sucedida pede a segunda leitura que cobre o intervalo entre leitura inicial e inscrição. Cobertura falha é retirada. Sem Watch, inclusive depois de erro fatal da espera, usa exclusivamente o timer do período corrente ou cinco segundos, define beat falso e inicia nova passagem completa. Assim, um sinal pendente de uma inscrição aposentada não vence o temporizador de recuperação. Com cobertura ativa e período vazio, resta a espera por evento, sem timer periódico. O canal segue limitado a um sinal pendente.
- No refino, as listas de handles e identidades reservam espaço pelo número de caminhos distintos. A lista de mudanças reserva também a inscrição STOP antes de inserir o primeiro evento. Drop evita uma notificação de parada sem consumidor em caso de espera fatal. A reserva não define teto de descritores. Sob pressão a tentativa pode falhar e deve liberar os FDs provisórios.

## Resultados focais

macOS arm64, Python unittest, Rust edição 2024. W2–W5 usam libc fixada pela versão única do Cargo.lock do produto, workspace efêmero com `cargo run --offline -j1 --quiet --target-dir target`, profile.dev.debug = 0. Apenas código da prova e Watch nesse workspace. Uma execução por seletor. Nenhum comando de build do Studio ou teste legado foi iniciado por esta unidade. Prefixo local `run-20261228-`.

| Caso e método | Red, saída 1 | Green, saída 0 | Refactor, saída 0 |
| --- | --- | --- | --- |
| W1 · test_install_failure | 211056.ZEAuvZTy | 211131.4plB1ky6 | 211158.pqA70LNy |
| W2 · test_partial | 211056.h26LSqeN | 211133.N0XXFm3p | 211159.jUOzAeQx |
| W3 · test_missing_root | 211058.Azz5Lp7o | 211135.h4cK3g08 | 211200.oQE85tZY |
| W4 · test_lifetime | 211100.k722fUg8 | 211137.P7kqheNd | 211202.Fww9VGZ0 |
| W5 · test_wait_failure | 211101.28DeGyk0 | 211138.amykKPc0 | 211204.KWLddWB6 |

```sh
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -c 'umask "$1"; shift; exec "$@"' sh "$(umask)" nice -n 12 python3 -B -m unittest -v tests.reconstrucao.studio_watch.StudioWatch.test_install_failure
```

1. W1 acumulou [1,2,3,4,5,6,6,7,8] chamadas de compensação em nove decisões antes do corte. Depois [0,0,0,0,0,1,1,1,2], além da retirada de uma inscrição marcada como falha sem novo aviso. A prova executa o ramo real de decisão com criador e remetente simulados e confere estruturalmente a espera antes de voltar ao loop. Não mede latência, uso de CPU ou quantidade de despertares físicos do processo GPUI.
2. W2 limitou o filho a 128 descritores e deixou quatro vagas para uma tentativa com oito caminhos distintos. Antes, não se obteve o EMFILE esperado. Depois, errno 24, saldo integral dos descritores observados antes da tentativa e recuperação dos oito caminhos após retirar a pressão. A limitação morre com o processo.
3. W3 rejeitou a instalação sem qualquer alvo, que antes era aceita. Com diretório existente e journal ausente houve uma inscrição. A criação real do arquivo gerou notificação e invalidou cobertura. A ausência isolada de uma raiz entre alvos válidos de outras páginas não é coberta por esta prova.
4. W4 antes contava três caminhos para dois nomes distintos. Agora são duas inscrições e três FDs adicionais na tabela observada incluindo a fila. Uma permutação conservou cobertura, um append real acordou a thread e rename invalidou a lista. Durante rajada e posterior Drop verificou-se desconexão do remetente e retorno à tabela inicial. A observação por F_GETFD abrange os números 0 a 127 do processo de prova, sem adquirir ou fechar um handle alheio.
5. W5 antes desconectava o canal sem emitir sinal. A injeção de retorno fatal de wait agora envia aviso antes do encerramento, covers é falso e files zero. O restante do módulo é o real, inclusive abertura, inscrição, propriedade dos handles e liberação. Não provoca falha real do kernel.

As execuções focais confirmam a decisão e o comportamento do monitor nos cenários acima. A cobertura de sessões retidas, a latência de recuperação pela UI e os picos durante alternância de páginas continuam dependentes de prova própria. Reverter em conjunto a comunicação de falha do monitor e a decisão do pump, evitando publicar uma cobertura falsa ou reintroduzir o sinal de compensação antes do armamento.
